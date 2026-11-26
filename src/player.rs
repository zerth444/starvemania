use bevy::prelude::*;
use std::f32::consts::PI;

use crate::hud::{cursor_over_hotbar, DragState, Notice};
use crate::inventory::Inventory;
use crate::visuals::Shared;
use crate::world::{Collider, Feedback, Resource, ResourceKind, WORLD_HALF};

pub(crate) const PLAYER_R: f32 = 26.0;
const PLAYER_SPEED: f32 = 230.0;

const HAND_R: f32 = 6.5;
const HAND_X: f32 = 4.0;
const HAND_SIDE_DIST: f32 = 35.0;
const SWING_TIME: f32 = 0.32; // удар медленнее
const ATTACK_COOLDOWN: f32 = 0.55; // пауза между ударами больше
const HIT_MOMENT: f32 = 0.5;
const REACH: f32 = 14.0;

const WOOD_PER_HIT: u32 = 1;

const AIM_CONE: f32 = 0.6; // полу-угол конуса удара (рад, ~34°)

#[derive(Component)]
pub(crate) struct Player;
#[derive(Component)]
pub(crate) struct PlayerShadow;

#[derive(Clone, Copy)]
struct Swing {
    t: f32,
    hit_done: bool,
    hand: f32,
}

#[derive(Component)]
pub(crate) struct AttackState {
    cooldown: f32,
    swing: Option<Swing>,
    next_hand: f32,
}

#[derive(Component)]
pub(crate) struct Hand {
    side: f32,
}

pub(crate) fn setup_player(mut commands: Commands, sh: Res<Shared>) {
    commands
        .spawn((
            Player,
            Collider { radius: PLAYER_R },
            AttackState {
                cooldown: 0.0,
                swing: None,
                next_hand: -1.0,
            },
            Transform::from_xyz(0.0, 0.0, 10.0),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh2d(sh.body_outline_mesh.clone()),
                MeshMaterial2d(sh.body_outline.clone()),
                Transform::default(),
            ));
            p.spawn((
                Mesh2d(sh.body_rect.clone()),
                MeshMaterial2d(sh.body.clone()),
                Transform::from_xyz(0.0, 0.0, 0.002),
            ));
            for side in [1.0f32, -1.0] {
                p.spawn((
                    Mesh2d(sh.circle.clone()),
                    MeshMaterial2d(sh.eye.clone()),
                    Transform {
                        translation: Vec3::new(5.0, 8.5 * side, 0.004),
                        scale: Vec3::splat(5.5),
                        ..default()
                    },
                ));
                p.spawn((
                    Mesh2d(sh.circle.clone()),
                    MeshMaterial2d(sh.eye_light.clone()),
                    Transform {
                        translation: Vec3::new(3.2, 8.5 * side - 1.8, 0.006),
                        scale: Vec3::splat(1.8),
                        ..default()
                    },
                ));
            }
            for side in [1.0f32, -1.0] {
                p.spawn((
                    Hand { side },
                    Transform {
                        translation: Vec3::new(HAND_X, side * HAND_SIDE_DIST, 0.008),
                        ..default()
                    },
                    Visibility::default(),
                ))
                .with_children(|h| {
                    h.spawn((
                        Mesh2d(sh.circle.clone()),
                        MeshMaterial2d(sh.hand_outline.clone()),
                        Transform::from_scale(Vec3::splat(HAND_R + 1.5)),
                    ));
                    h.spawn((
                        Mesh2d(sh.circle.clone()),
                        MeshMaterial2d(sh.hand.clone()),
                        Transform {
                            translation: Vec3::new(0.0, 0.0, 0.002),
                            scale: Vec3::splat(HAND_R),
                            ..default()
                        },
                    ));
                });
            }
        });

    commands.spawn((
        PlayerShadow,
        Mesh2d(sh.circle.clone()),
        MeshMaterial2d(sh.shadow.clone()),
        Transform {
            translation: Vec3::new(0.0, -14.0, 0.5),
            scale: Vec3::new(28.0, 12.0, 1.0),
            ..default()
        },
    ));
}

pub(crate) fn aim_player(
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut player: Single<&mut Transform, With<Player>>,
) {
    let (cam, cam_tf) = *camera;
    if let Some(cursor) = window.cursor_position() {
        if let Ok(world) = cam.viewport_to_world_2d(cam_tf, cursor) {
            let d = world - player.translation.truncate();
            if d.length_squared() > 1.0 {
                player.rotation = Quat::from_rotation_z(d.to_angle());
            }
        }
    }
}

pub(crate) fn move_player(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut player: Single<&mut Transform, With<Player>>,
    colliders: Query<(&Transform, &Collider), Without<Player>>,
) {
    let mut dir = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        dir.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        dir.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        dir.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        dir.x += 1.0;
    }

    let mut pos =
        player.translation.truncate() + dir.normalize_or_zero() * PLAYER_SPEED * time.delta_secs();
    let lim = WORLD_HALF - PLAYER_R - 8.0;
    pos = pos.clamp(Vec2::splat(-lim), Vec2::splat(lim));

    for _ in 0..2 {
        for (tf, col) in &colliders {
            let c = tf.translation.truncate();
            let delta = pos - c;
            let d = delta.length();
            let min_d = PLAYER_R + col.radius;
            if d < min_d {
                let n = if d > 0.0001 { delta / d } else { Vec2::X };
                pos = c + n * min_d;
            }
        }
    }
    player.translation = pos.extend(player.translation.z);
}

pub(crate) fn attack_input(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    drag: Res<DragState>,
    window: Single<&Window>,
    mut atk: Single<&mut AttackState, With<Player>>,
) {
    atk.cooldown = (atk.cooldown - time.delta_secs()).max(0.0);
    let blocked = drag.from.is_some() || cursor_over_hotbar(&window);
    if !blocked && mouse.pressed(MouseButton::Left) && atk.cooldown <= 0.0 && atk.swing.is_none() {
        let hand = atk.next_hand;
        atk.next_hand = -atk.next_hand;
        atk.swing = Some(Swing {
            t: 0.0,
            hit_done: false,
            hand,
        });
        atk.cooldown = ATTACK_COOLDOWN;
    }
}

pub(crate) fn advance_swing(
    time: Res<Time>,
    mut inv: ResMut<Inventory>,
    mut notice: ResMut<Notice>,
    player: Single<(&Transform, &mut AttackState), With<Player>>,
    mut resources: Query<
        (Entity, &Transform, &Resource, &mut Feedback, &Collider),
        Without<Player>,
    >,
) {
    let (p_tf, mut atk) = player.into_inner();
    let Some(mut swing) = atk.swing else {
        return;
    };
    let prev = swing.t;
    swing.t = (swing.t + time.delta_secs() / SWING_TIME).min(1.0);

    if !swing.hit_done && prev < HIT_MOMENT && swing.t >= HIT_MOMENT {
        swing.hit_done = true;
        let p_pos = p_tf.translation.truncate();

        // Цель выбирается только в конусе перед игроком: берём ту, что ближе всего к направлению взгляда.
        let facing = (p_tf.rotation * Vec3::X).truncate().normalize_or_zero();
        let mut best: Option<(Entity, Vec2, f32)> = None;
        for (e, tf, _, _, col) in resources.iter() {
            let r_pos = tf.translation.truncate();
            let to = r_pos - p_pos;
            let d = to.length();
            if d > PLAYER_R + col.radius + REACH || d < 0.001 {
                continue;
            }
            let ang = facing.dot(to / d).clamp(-1.0, 1.0).acos();
            // чем крупнее объект и чем ближе он, тем шире допуск по углу
            let tol = AIM_CONE + (col.radius / d).clamp(0.0, 1.0).asin();
            if ang <= tol && best.map_or(true, |b| ang < b.2) {
                best = Some((e, r_pos, ang));
            }
        }

        if let Some((e, _, _)) = best {
            let (_, _, res, mut fb, _) = resources.get_mut(e).unwrap();
            let kind = res.kind;
            match kind {
                ResourceKind::Tree => {
                    fb.shake = 1.0;
                    fb.pulse = 1.0;
                }
                ResourceKind::Rock => {
                    fb.shake = 0.5;
                    fb.pulse = 0.4;
                }
            }
            match kind.hand_block_message() {
                Some(msg) => notice.show(msg),
                None => inv.add(kind, WOOD_PER_HIT),
            }
        }
    }
    atk.swing = if swing.t >= 1.0 { None } else { Some(swing) };
}

pub(crate) fn animate_hands(
    time: Res<Time>,
    atk: Single<&AttackState, With<Player>>,
    mut hands: Query<(&Hand, &mut Transform), Without<Player>>,
) {
    let bob = (time.elapsed_secs() * 3.0).sin() * 1.5;
    for (hand, mut tf) in &mut hands {
        let idle = Vec2::new(HAND_X, hand.side * (HAND_SIDE_DIST + bob));
        let (pos, scale) = if let Some(swing) = atk.swing {
            if (hand.side - swing.hand).abs() < 0.1 {
                let p = (PI * swing.t).sin();
                let tip = Vec2::new(46.0, hand.side * 9.0);
                (
                    Vec2::new(HAND_X, hand.side * HAND_SIDE_DIST).lerp(tip, p),
                    1.0 + 0.2 * p,
                )
            } else {
                (idle, 1.0)
            }
        } else {
            (idle, 1.0)
        };
        tf.translation = pos.extend(0.008);
        tf.scale = Vec3::splat(scale);
    }
}

pub(crate) fn player_shadow_follow(
    player: Single<&Transform, With<Player>>,
    mut shadow: Single<&mut Transform, (With<PlayerShadow>, Without<Player>)>,
) {
    shadow.translation = Vec3::new(player.translation.x, player.translation.y - 14.0, 0.5);
}
