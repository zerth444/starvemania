use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use std::f32::consts::PI;
use std::hash::{BuildHasher, RandomState};

use crate::berries::BerryBush;
use crate::crafting::Crafting;
use crate::hud::{cursor_over_hotbar, DragState, Notice, SelectedSlot};
use crate::inventory::{Inventory, ItemKind};
use crate::lakes::{Lakes, WATER_SPEED_MUL};
use crate::settings::Settings;
use crate::visuals::{Hud, Shared};
use crate::world::{Collider, Feedback, Resource, ResourceKind, Rng, WORLD_HALF};

pub(crate) const PLAYER_R: f32 = 26.0;
const PLAYER_LIMIT: f32 = WORLD_HALF - PLAYER_R - 8.0;
const PLAYER_SPEED: f32 = 230.0;

const HAND_R: f32 = 6.5;
const HAND_READY: Vec2 = Vec2::new(4.0, 35.0);
const HAND_SWING_ANGLE: f32 = 0.80;
const SWING_TIME: f32 = 0.32; // удар медленнее
const ATTACK_COOLDOWN: f32 = 0.55; // пауза между ударами больше
const HIT_MOMENT: f32 = 0.5;
const REACH: f32 = 14.0;

const WOOD_PER_HIT: u32 = 1;
const PICKAXE_HAND: f32 = -1.0;
const PICKAXE_GRIP_ANGLE: f32 = -0.05;
const PICKAXE_GRIP_PIXEL: Vec2 = Vec2::new(27.0, 76.0);

const AIM_CONE: f32 = 0.6; // полу-угол конуса удара (рад, ~34°)

#[derive(Component)]
pub(crate) struct Player;

#[derive(Clone, Copy)]
struct Swing {
    t: f32,
    hit_done: bool,
    hand: f32,
    pickaxe: Option<ItemKind>,
}

#[derive(Component)]
pub(crate) struct AttackState {
    cooldown: f32,
    swing: Option<Swing>,
    next_hand: f32,
}

impl Default for AttackState {
    fn default() -> Self {
        Self {
            cooldown: 0.0,
            swing: None,
            next_hand: -1.0,
        }
    }
}

#[derive(Component)]
pub(crate) struct Hand {
    side: f32,
}

#[derive(Component)]
pub(crate) struct HeldPickaxe;

#[derive(SystemParam)]
pub(crate) struct PlayerTerrain<'w, 's> {
    colliders: Query<
        'w,
        's,
        (
            &'static Transform,
            &'static Collider,
            Option<&'static Resource>,
        ),
        (Without<Player>, Without<Camera2d>),
    >,
}

impl PlayerTerrain<'_, '_> {
    pub(crate) fn spawn_point(&self, lakes: &Lakes) -> Vec2 {
        // Use a separate seed so spawn positions vary on the fixed world map.
        self.spawn_point_with_seed(lakes, RandomState::new().hash_one(0_u8).max(1))
    }

    fn spawn_point_with_seed(&self, lakes: &Lakes, seed: u64) -> Vec2 {
        let mut rng = Rng(seed);
        let limit = PLAYER_LIMIT - 80.0;
        (0..256)
            .map(|_| Vec2::new(rng.range(-limit, limit), rng.range(-limit, limit)))
            .find(|&pos| {
                !lakes.contains_with_margin(pos, PLAYER_R)
                    && self.colliders.iter().all(|(tf, collider, resource)| {
                        let radius = if resource.is_some_and(|res| res.kind == ResourceKind::Tree) {
                            // Leave extra room for the visible branches at spawn.
                            collider.radius * 2.5
                        } else {
                            collider.radius
                        };
                        pos.distance(tf.translation.truncate()) >= radius + PLAYER_R + 8.0
                    })
            })
            .unwrap_or(Vec2::ZERO) // World generation reserves clear ground at the origin.
    }
}

pub(crate) fn setup_player(
    mut commands: Commands,
    sh: Res<Shared>,
    hud: Res<Hud>,
    terrain: PlayerTerrain,
    lakes: Res<Lakes>,
    recording: Option<Res<crate::recording::DuskRecording>>,
) {
    let pos = if recording.is_some() {
        terrain.spawn_point_with_seed(&lakes, 0xD05C_2026)
    } else {
        terrain.spawn_point(&lakes)
    };
    commands
        .spawn((
            Player,
            Collider { radius: PLAYER_R },
            AttackState::default(),
            Transform::from_translation(pos.extend(10.0 - pos.y * 0.001)),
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
                        translation: Vec3::new(HAND_READY.x, side * HAND_READY.y, 0.008),
                        ..default()
                    },
                    Visibility::default(),
                ))
                .with_children(|h| {
                    if side == PICKAXE_HAND {
                        h.spawn((
                            HeldPickaxe,
                            Sprite {
                                image: hud.held_wooden_pickaxe.clone(),
                                custom_size: Some(Vec2::splat(58.0)),
                                flip_y: true,
                                ..default()
                            },
                            // Place the grip at the hand's origin and draw the hand over it.
                            Anchor(PICKAXE_GRIP_PIXEL / 96.0 - Vec2::splat(0.5)),
                            Transform::from_xyz(0.0, 0.0, -0.001)
                                .with_rotation(Quat::from_rotation_z(PICKAXE_GRIP_ANGLE)),
                            Visibility::Hidden,
                        ));
                    }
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
    lakes: Res<Lakes>,
    mut wade: Local<f32>,
) {
    // «глубина вхождения» в воду плавно растёт/спадает, чтобы скорость менялась мягко
    let in_water = lakes.contains(player.translation.truncate());
    let target = if in_water { 1.0 } else { 0.0 };
    *wade += (target - *wade) * (1.0 - (-10.0 * time.delta_secs()).exp());
    let speed = PLAYER_SPEED * (1.0 - (1.0 - WATER_SPEED_MUL) * *wade);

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

    let limit = Vec2::splat(PLAYER_LIMIT);
    let mut pos =
        player.translation.truncate() + dir.normalize_or_zero() * speed * time.delta_secs();
    pos = pos.clamp(-limit, limit);

    for _ in 0..2 {
        for (tf, collider) in &colliders {
            let center = tf.translation.truncate();
            let delta = pos - center;
            let distance = delta.length();
            let clearance = PLAYER_R + collider.radius;
            if distance < clearance {
                let normal = if distance > 0.0001 {
                    delta / distance
                } else {
                    Vec2::X
                };
                pos = center + normal * clearance;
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
    inventory: Res<Inventory>,
    selected: Res<SelectedSlot>,
    crafting: Res<Crafting>,
    settings: Res<Settings>,
    mut atk: Single<&mut AttackState, With<Player>>,
) {
    atk.cooldown = (atk.cooldown - time.delta_secs()).max(0.0);
    if crafting.is_active() {
        atk.swing = None;
        return;
    }
    let blocked = drag.from.is_some()
        || selected
            .item(&inventory)
            .is_some_and(ItemKind::is_placeable)
        || cursor_over_hotbar(&window)
        || crafting.blocks_attack(&window, &inventory, &settings);
    if !blocked && mouse.pressed(MouseButton::Left) && atk.cooldown <= 0.0 && atk.swing.is_none() {
        let pickaxe = selected.pickaxe(&inventory);
        let hand = if pickaxe.is_some() {
            PICKAXE_HAND
        } else {
            atk.next_hand
        };
        if pickaxe.is_none() {
            atk.next_hand = -atk.next_hand;
        }
        atk.swing = Some(Swing {
            t: 0.0,
            hit_done: false,
            hand,
            pickaxe,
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
        (
            &Transform,
            &Resource,
            &mut Feedback,
            &Collider,
            Option<&mut BerryBush>,
        ),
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

        // Один взмах задевает каждый ресурс в конусе перед игроком.
        let facing = (p_tf.rotation * Vec3::X).truncate().normalize_or_zero();
        let (wood, stone, gold) = match swing.pickaxe {
            Some(ItemKind::GoldenPickaxe) => (6, 3, 2),
            Some(ItemKind::StonePickaxe) => (4, 2, 1),
            Some(ItemKind::WoodenPickaxe) => (2, 1, 0),
            _ => (WOOD_PER_HIT, 0, 0),
        };
        for (tf, res, mut fb, col, bush) in &mut resources {
            let to = tf.translation.truncate() - p_pos;
            let d = to.length();
            if !(0.001..=PLAYER_R + col.radius + REACH).contains(&d) {
                continue;
            }
            let ang = facing.dot(to / d).clamp(-1.0, 1.0).acos();
            // чем крупнее объект и чем ближе он, тем шире допуск по углу
            let tol = AIM_CONE + (col.radius / d).clamp(0.0, 1.0).asin();
            if ang > tol {
                continue;
            }

            let (shake, pulse) = match res.kind {
                ResourceKind::Tree => {
                    inv.add(ResourceKind::Tree, wood);
                    (1.0, 1.0)
                }
                ResourceKind::Rock if stone > 0 => {
                    inv.add(ResourceKind::Rock, stone);
                    (0.8, 0.75)
                }
                ResourceKind::Gold if gold > 0 => {
                    inv.add(ResourceKind::Gold, gold);
                    (0.8, 0.75)
                }
                ResourceKind::Rock | ResourceKind::Gold => {
                    notice.show("You need a suitable tool to mine this");
                    (0.5, 0.4)
                }
                ResourceKind::Berry => {
                    let Some(mut bush) = bush else { continue };
                    bush.harvest(&mut inv);
                    (0.55, 0.65)
                }
            };
            fb.shake = shake;
            fb.pulse = pulse;
        }
    }
    atk.swing = if swing.t >= 1.0 { None } else { Some(swing) };
}

pub(crate) fn animate_hands(
    time: Res<Time>,
    atk: Single<&AttackState, With<Player>>,
    inv: Res<Inventory>,
    selected: Res<SelectedSlot>,
    held_pickaxe: Single<(&mut Visibility, &mut Sprite), With<HeldPickaxe>>,
    hud: Res<Hud>,
    mut hands: Query<(&Hand, &mut Transform), Without<Player>>,
) {
    let pickaxe = atk
        .swing
        .map_or_else(|| selected.pickaxe(&inv), |swing| swing.pickaxe);
    let (mut pickaxe_visibility, mut sprite) = held_pickaxe.into_inner();
    pickaxe_visibility.set_if_neq(if pickaxe.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some(pickaxe) = pickaxe {
        let image = match pickaxe {
            ItemKind::StonePickaxe => &hud.held_stone_pickaxe,
            ItemKind::GoldenPickaxe => &hud.held_golden_pickaxe,
            _ => &hud.held_wooden_pickaxe,
        };
        if sprite.image != *image {
            sprite.image = image.clone();
        }
    }

    let bob = (time.elapsed_secs() * 3.0).sin() * 1.5;
    for (hand, mut tf) in &mut hands {
        let ready = Vec2::new(HAND_READY.x, hand.side * HAND_READY.y);
        let idle = ready + Vec2::new(0.0, hand.side * bob);
        let swing = atk.swing.filter(|swing| swing.hand == hand.side);
        let progress = swing.map_or(0.0, |swing| (PI * swing.t).sin());
        let pos = if swing.is_some() {
            let tip = Vec2::new(34.0, hand.side * 23.0);
            ready.lerp(tip, progress)
        } else {
            idle
        };
        tf.translation = pos.extend(0.008);
        tf.rotation = Quat::from_rotation_z(-hand.side * HAND_SWING_ANGLE * progress);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn one_swing_hits_all_in_range_and_in_front_once() {
        for (second_kind, second_pos, second_radius, second_shake, wood, berries, pickaxe) in [
            (
                ResourceKind::Tree,
                Vec3::new(65.0, -46.0, 0.0),
                45.0,
                1.0,
                2,
                0,
                None,
            ),
            (
                ResourceKind::Rock,
                Vec3::new(54.0, -42.0, 0.0),
                32.0,
                0.5,
                1,
                0,
                None,
            ),
            (
                ResourceKind::Berry,
                Vec3::new(57.0, -43.0, 0.0),
                35.0,
                0.55,
                1,
                1,
                None,
            ),
            (
                ResourceKind::Rock,
                Vec3::new(54.0, -42.0, 0.0),
                32.0,
                0.8,
                2,
                0,
                Some(ItemKind::WoodenPickaxe),
            ),
            (
                ResourceKind::Rock,
                Vec3::new(54.0, -42.0, 0.0),
                32.0,
                0.8,
                4,
                0,
                Some(ItemKind::StonePickaxe),
            ),
            (
                ResourceKind::Gold,
                Vec3::new(54.0, -42.0, 0.0),
                32.0,
                0.8,
                4,
                0,
                Some(ItemKind::StonePickaxe),
            ),
            (
                ResourceKind::Rock,
                Vec3::new(54.0, -42.0, 0.0),
                32.0,
                0.8,
                6,
                0,
                Some(ItemKind::GoldenPickaxe),
            ),
            (
                ResourceKind::Gold,
                Vec3::new(54.0, -42.0, 0.0),
                32.0,
                0.8,
                6,
                0,
                Some(ItemKind::GoldenPickaxe),
            ),
        ] {
            let mut world = World::new();
            let mut time = Time::<()>::default();
            time.advance_by(Duration::from_millis(if pickaxe.is_some() {
                230
            } else {
                170
            }));
            world.insert_resource(time);
            world.init_resource::<Inventory>();
            world.init_resource::<Notice>();
            world.spawn((
                Player,
                Transform::default(),
                AttackState {
                    cooldown: ATTACK_COOLDOWN,
                    swing: Some(Swing {
                        t: 0.0,
                        hit_done: false,
                        hand: 1.0,
                        pickaxe,
                    }),
                    next_hand: -1.0,
                },
            ));
            let targets = [
                (ResourceKind::Tree, Vec3::new(65.0, 46.0, 0.0), 45.0, 1.0),
                (second_kind, second_pos, second_radius, second_shake),
                (ResourceKind::Tree, Vec3::new(160.0, 0.0, 0.0), 45.0, 0.0),
                (ResourceKind::Tree, Vec3::new(-75.0, 0.0, 0.0), 45.0, 0.0),
            ];
            let targets = targets.map(|(kind, pos, radius, expected_shake)| {
                let mut target = world.spawn((
                    Resource { kind },
                    Transform::from_translation(pos),
                    Collider { radius },
                    Feedback {
                        shake: 0.0,
                        pulse: 0.0,
                    },
                ));
                if kind == ResourceKind::Berry {
                    target.insert(BerryBush::default());
                }
                (target.id(), expected_shake)
            });

            world.run_system_cached(advance_swing).unwrap();
            for (id, expected_shake) in targets {
                assert_eq!(world.get::<Feedback>(id).unwrap().shake, expected_shake);
            }
            world.run_system_cached(advance_swing).unwrap();
            let amount = |kind: ResourceKind| {
                world
                    .resource::<Inventory>()
                    .slots
                    .iter()
                    .flatten()
                    .find(|stack| stack.kind == kind.into())
                    .map_or(0, |stack| stack.n)
            };
            assert_eq!(amount(ResourceKind::Tree), wood);
            assert_eq!(amount(ResourceKind::Berry), berries);
            let expected_rock = match (second_kind, pickaxe) {
                (ResourceKind::Rock, Some(ItemKind::GoldenPickaxe)) => 3,
                (ResourceKind::Rock, Some(ItemKind::StonePickaxe)) => 2,
                (ResourceKind::Rock, Some(ItemKind::WoodenPickaxe)) => 1,
                _ => 0,
            };
            assert_eq!(amount(ResourceKind::Rock), expected_rock);
            let expected_gold = match (second_kind, pickaxe) {
                (ResourceKind::Gold, Some(ItemKind::GoldenPickaxe)) => 2,
                (ResourceKind::Gold, Some(ItemKind::StonePickaxe)) => 1,
                _ => 0,
            };
            assert_eq!(amount(ResourceKind::Gold), expected_gold);
        }
    }
}
