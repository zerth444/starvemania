use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use std::f32::consts::PI;
use std::hash::{BuildHasher, RandomState};

use crate::berries::BerryBush;
use crate::crafting::Crafting;
use crate::creatures::{Creature, CREATURE_RADIUS};
use crate::hud::{cursor_over_hotbar, DragState, Notice, SelectedSlot};
use crate::inventory::{Inventory, ItemKind};
use crate::lakes::{Lakes, WATER_SPEED_MUL};
use crate::settings::Settings;
use crate::visuals::{Hud, Shared};
use crate::world::{Collider, Feedback, Resource, ResourceKind, Rng, WORLD_HALF};

pub(crate) const PLAYER_R: f32 = 26.0;
const PLAYER_LIMIT: f32 = WORLD_HALF - PLAYER_R - 8.0;
const PLAYER_SPEED: f32 = 210.0 * crate::MOVEMENT_SCALE;
const SWORD_SPEED: f32 = 180.0 * crate::MOVEMENT_SCALE;

const HAND_R: f32 = 6.5;
const HAND_READY: Vec2 = Vec2::new(4.0, 35.0);
const HAND_SWING_ANGLE: f32 = 0.80;
const SWING_TIME: f32 = 0.36; // удар медленнее
const ATTACK_COOLDOWN: f32 = 0.62; // пауза между ударами больше
const HIT_MOMENT: f32 = 0.5;
const REACH: f32 = 14.0;

const WOOD_PER_HIT: u32 = 1;
const TOOL_HAND: f32 = -1.0;
const PICKAXE_GRIP_ANGLE: f32 = -0.05;
const PICKAXE_GRIP_PIXEL: Vec2 = Vec2::new(27.0, 76.0);
// This is the v2 texture's original hilt, measured in top-left-origin image pixels.
const SWORD_HILT_PIXEL: Vec2 = Vec2::new(27.0, 76.0);
const SWORD_PAINTED_AXIS: Vec2 = Vec2::new(0.74, -0.67);
const SWORD_SPRITE_SIZE: f32 = 53.0;

// Convert the artwork's grip into a Bevy anchor (which has world +Y up) and
// remove the diagonal baked into the texture without resampling the artwork.
fn sword_mount() -> (Anchor, f32) {
    let grip = SWORD_HILT_PIXEL / 96.0 - Vec2::splat(0.5);
    // Angle the blade slightly outward at rest. The shared wrist rotation
    // brings the point onto the aim axis at the peak of the strike.
    let angle = SWORD_PAINTED_AXIS.to_angle() - 0.21;
    (Anchor(grip * Vec2::new(1.0, -1.0)), angle)
}

const AIM_CONE: f32 = 0.6; // полу-угол конуса удара (рад, ~34°)

#[derive(Component)]
#[require(crate::lakes::TrailState)]
pub(crate) struct Player;

#[derive(Clone, Copy)]
struct Swing {
    t: f32,
    hit_done: bool,
    hand: f32,
    tool: Option<ItemKind>,
}

#[derive(Component)]
pub(crate) struct AttackState {
    cooldown: f32,
    swing: Option<Swing>,
    next_hand: f32,
}

impl AttackState {
    fn held_tool(&self, selected: &SelectedSlot, inventory: &Inventory) -> Option<ItemKind> {
        self.swing
            .map_or_else(|| selected.tool(inventory), |swing| swing.tool)
    }

    fn speed(&self, tool: Option<ItemKind>) -> f32 {
        if !tool.is_some_and(ItemKind::weapon) {
            PLAYER_SPEED
        } else if self.cooldown > 0.0 {
            // Include recovery so repeated attacks never grant a burst of speed.
            crate::creatures::CHASE_SPEED
        } else {
            SWORD_SPEED
        }
    }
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
pub(crate) struct HeldTool;

#[derive(Component)]
pub(crate) struct WornBackpack;

#[derive(Component)]
pub(crate) struct Hat;
pub(crate) fn update_backpack(
    inv: Res<Inventory>,
    mut pack: Single<&mut Visibility, With<WornBackpack>>,
    mut hat: Single<&mut Visibility, (With<Hat>, Without<WornBackpack>)>,
) {
    hat.set_if_neq(if inv.hat {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    pack.set_if_neq(if inv.has_backpack() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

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
                Hat,
                Sprite {
                    image: hud.hat.clone(),
                    custom_size: Some(Vec2::splat(52.)),
                    ..default()
                },
                Transform::from_xyz(-17., 0., 0.007).with_rotation(Quat::from_rotation_z(PI * 0.5)),
                Visibility::Hidden,
            ));
            p.spawn((
                WornBackpack,
                Sprite {
                    image: hud.worn_backpack.clone(),
                    custom_size: Some(Vec2::splat(39.)),
                    ..default()
                },
                Transform::from_xyz(-22.5, 0., -0.002)
                    .with_rotation(Quat::from_rotation_z(PI * 0.5)),
                Visibility::Hidden,
            ));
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
                    if side == TOOL_HAND {
                        h.spawn((
                            HeldTool,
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
    colliders: Query<(&Transform, &Collider), (Without<Player>, Without<Creature>)>,
    lakes: Res<Lakes>,
    atk: Single<&AttackState, With<Player>>,
    selected: Res<SelectedSlot>,
    inventory: Res<Inventory>,
    mut wade: Local<f32>,
    webs: Query<(), With<crate::spiders::Web>>,
) {
    if !webs.is_empty() {
        return;
    }
    // «глубина вхождения» в воду плавно растёт/спадает, чтобы скорость менялась мягко
    let in_water = lakes.contains(player.translation.truncate());
    let target = if in_water { 1.0 } else { 0.0 };
    *wade += (target - *wade) * (1.0 - (-10.0 * time.delta_secs()).exp());
    let speed =
        atk.speed(atk.held_tool(&selected, &inventory)) * (1.0 - (1.0 - WATER_SPEED_MUL) * *wade);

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
    chests: Query<&crate::shelter::Building>,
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
    let blocked = chests.iter().any(|b| b.kind == ItemKind::Chest && b.open)
        || drag.from.is_some()
        || selected
            .item(&inventory)
            .is_some_and(ItemKind::is_placeable)
        || cursor_over_hotbar(&window, &inventory)
        || crafting.blocks_attack(&window, &inventory, &settings);
    if !blocked && mouse.pressed(MouseButton::Left) && atk.cooldown <= 0.0 && atk.swing.is_none() {
        let tool = selected.tool(&inventory);
        let hand = if tool.is_some() {
            TOOL_HAND
        } else {
            atk.next_hand
        };
        if tool.is_none() {
            atk.next_hand = -atk.next_hand;
        }
        atk.swing = Some(Swing {
            t: 0.0,
            hit_done: false,
            hand,
            tool,
        });
        atk.cooldown = ATTACK_COOLDOWN;
    }
}

pub(crate) fn advance_swing(
    mut reserves: ResMut<crate::reserves::Reserves>,
    mut commands: Commands,
    mut bags: Query<(Entity, &Transform, &mut crate::bags::Bag)>,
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
    mut creatures: Query<(&Transform, &mut Creature), Without<Player>>,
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
        let (damage, reach) = match swing.tool {
            Some(ItemKind::WoodenSpear) => (2, 60.),
            Some(ItemKind::StoneSpear) => (4, 65.),
            Some(ItemKind::GoldenSpear) => (6, 70.),
            Some(ItemKind::WoodenSword) => (3, 30.0),
            Some(ItemKind::StoneSword) => (5, 34.0),
            Some(ItemKind::GoldenSword) => (8, 38.0),
            // Mining tiers do not supersede swords as melee weapons.
            Some(ItemKind::StonePickaxe | ItemKind::GoldenPickaxe) => (2, REACH),
            _ => (1, REACH),
        };
        for (transform, mut creature) in &mut creatures {
            let to = transform.translation.truncate() - p_pos;
            let d = to.length();
            // The strike starts inside its target when the creature is on top of us.
            let in_arc = d <= CREATURE_RADIUS
                || facing.dot(to / d).clamp(-1.0, 1.0).acos()
                    <= AIM_CONE + (CREATURE_RADIUS / d).clamp(0.0, 1.0).asin();
            if d <= PLAYER_R + CREATURE_RADIUS + reach && in_arc {
                creature.hit(damage);
            }
        }

        // Aim at one bag at a time, even when several lie within the swing.
        let radius = crate::bags::RADIUS;
        let target = bags
            .iter_mut()
            .filter_map(|(id, tf, bag)| {
                let delta = tf.translation.truncate() - p_pos;
                let d = delta.length();
                let angle = facing.dot(delta.normalize_or_zero()).clamp(-1., 1.).acos();
                (d <= radius
                    || (d <= PLAYER_R + radius + reach && angle <= AIM_CONE + (radius / d).asin()))
                .then_some((id, bag, d + angle * 32.))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((id, mut bag, _)) = target {
            if bag.strike(&mut inv, &mut notice) {
                commands.entity(id).despawn();
            }
        }

        let mut full = false;
        let mut depleted = false;
        let (wood, stone, gold) = match swing.tool {
            Some(tool) if tool.weapon() => (0, 0, 0),
            Some(ItemKind::GoldenPickaxe) => (6, 3, 2),
            Some(ItemKind::StonePickaxe) => (4, 2, 1),
            Some(ItemKind::WoodenPickaxe) => (2, 1, 0),
            _ => (WOOD_PER_HIT, 0, 0),
        };
        for (tf, res, mut fb, col, bush) in &mut resources {
            let to = tf.translation.truncate() - p_pos;
            let d = to.length();
            if !(0.001..=PLAYER_R + col.radius + reach).contains(&d) {
                continue;
            }
            let ang = facing.dot(to / d).clamp(-1.0, 1.0).acos();
            // чем крупнее объект и чем ближе он, тем шире допуск по углу
            let tol = AIM_CONE + (col.radius / d).clamp(0.0, 1.0).asin();
            if ang > tol {
                continue;
            }

            let (amount, shake, pulse) = match res.kind {
                ResourceKind::Tree => (wood, 1.0, 1.0),
                ResourceKind::Rock => (stone, 0.8, 0.75),
                ResourceKind::Gold => (gold, 0.8, 0.75),
                ResourceKind::Berry => {
                    let Some(mut bush) = bush else { continue };
                    full |= bush.has_berries() && !bush.harvest(&mut inv);
                    depleted |= !bush.has_berries();
                    fb.shake = 0.55;
                    fb.pulse = 0.65;
                    continue;
                }
            };
            let (shake, pulse) = if amount == 0 {
                notice.show("You need a suitable tool to mine this");
                (0.5, 0.4)
            } else {
                match reserves.harvest(tf.translation.truncate(), res.kind, amount, &mut inv) {
                    Ok((taken, empty)) => {
                        depleted |= empty;
                        if taken == 0 {
                            (0.2, 0.)
                        } else {
                            (shake, pulse)
                        }
                    }
                    Err(()) => {
                        full = true;
                        (shake, pulse)
                    }
                }
            };
            fb.shake = shake;
            fb.pulse = pulse;
        }
        if full {
            notice.show(crate::bags::FULL);
        } else if depleted {
            notice.show("Resource depleted");
        }
    }
    atk.swing = if swing.t >= 1.0 { None } else { Some(swing) };
}

pub(crate) fn animate_hands(
    time: Res<Time>,
    atk: Single<&AttackState, With<Player>>,
    inv: Res<Inventory>,
    selected: Res<SelectedSlot>,
    held: Single<(&mut Visibility, &mut Sprite, &mut Anchor, &mut Transform), With<HeldTool>>,
    hud: Res<Hud>,
    mut hands: Query<(&Hand, &mut Transform), (Without<Player>, Without<HeldTool>)>,
) {
    let tool = atk.held_tool(&selected, &inv);
    let sword = tool.is_some_and(ItemKind::weapon);
    let (mut visibility, mut sprite, mut anchor, mut mount) = held.into_inner();
    visibility.set_if_neq(if tool.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some(tool) = tool {
        let (grip, correction) = if sword {
            sword_mount()
        } else {
            (
                Anchor(PICKAXE_GRIP_PIXEL / 96.0 - Vec2::splat(0.5)),
                PICKAXE_GRIP_ANGLE,
            )
        };
        anchor.set_if_neq(grip);
        sprite.flip_y = !sword;
        sprite.custom_size = Some(Vec2::splat(if tool.spear_rank().is_some() {
            94.
        } else if sword {
            SWORD_SPRITE_SIZE
        } else {
            58.0
        }));
        let tilt = if tool.spear_rank().is_some() {
            0.30
        } else {
            0.
        };
        mount.rotation = Quat::from_rotation_z(correction - tilt);
        let image = match tool {
            ItemKind::StonePickaxe => &hud.held_stone_pickaxe,
            ItemKind::GoldenPickaxe => &hud.held_golden_pickaxe,
            s if s.spear_rank().is_some() => &hud.shelter[s.spear_rank().unwrap()],
            sword if sword.sword_rank().is_some() => &hud.held_swords[sword.sword_rank().unwrap()],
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
    fn sword_grip_stays_centered_and_tip_reaches_the_aim_axis_at_impact() {
        let (anchor, correction) = sword_mount();
        let axis = SWORD_PAINTED_AXIS.normalize();
        let local = |pixel: Vec2| {
            Mat2::from_angle(correction)
                * (((pixel / 96.0 - Vec2::splat(0.5)) * Vec2::new(1., -1.) - anchor.0)
                    * SWORD_SPRITE_SIZE)
        };
        assert!(local(SWORD_HILT_PIXEL).length() < 0.001);
        let tip = local(SWORD_HILT_PIXEL + axis * 75.);
        assert!(tip.x > 35. && tip.y < 0.);
        let impact = Vec2::new(34., -23.) + Mat2::from_angle(HAND_SWING_ANGLE) * tip;
        assert!(impact.x > 65. && impact.y.abs() < 1.);
    }

    #[test]
    fn sword_weight_and_recovery_apply_to_every_tier() {
        let mut atk = AttackState::default();
        for sword in [
            ItemKind::WoodenSword,
            ItemKind::StoneSword,
            ItemKind::GoldenSword,
        ] {
            atk.cooldown = 0.;
            let walk = atk.speed(Some(sword));
            assert!(walk < atk.speed(None) && walk > crate::creatures::CHASE_SPEED);
            for remaining in [ATTACK_COOLDOWN, ATTACK_COOLDOWN - SWING_TIME, 0.001] {
                atk.cooldown = remaining;
                assert_eq!(atk.speed(Some(sword)), crate::creatures::CHASE_SPEED);
                assert_eq!(atk.speed(Some(ItemKind::WoodenPickaxe)), PLAYER_SPEED);
            }
        }
    }

    #[test]
    fn one_swing_hits_all_in_range_and_in_front_once() {
        for (second_kind, second_pos, second_radius, second_shake, wood, berries, tool) in [
            (
                ResourceKind::Berry,
                Vec3::new(78., 0., 0.),
                25.,
                0.55,
                0,
                1,
                Some(ItemKind::WoodenSword),
            ),
            (
                ResourceKind::Rock,
                Vec3::new(78., 0., 0.),
                25.,
                0.5,
                0,
                0,
                Some(ItemKind::StoneSword),
            ),
            (
                ResourceKind::Gold,
                Vec3::new(78., 0., 0.),
                25.,
                0.5,
                0,
                0,
                Some(ItemKind::GoldenSword),
            ),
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
            time.advance_by(Duration::from_secs_f32(SWING_TIME * 0.6));
            world.insert_resource(time);
            world.init_resource::<Inventory>();
            world.init_resource::<crate::reserves::Reserves>();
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
                        tool,
                    }),
                    next_hand: -1.0,
                },
            ));
            let tree_shake = if tool.and_then(ItemKind::sword_rank).is_some() {
                0.5
            } else {
                1.0
            };
            let targets = [
                (
                    ResourceKind::Tree,
                    Vec3::new(65.0, 46.0, 0.0),
                    45.0,
                    tree_shake,
                ),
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
            let expected_rock = match (second_kind, tool) {
                (ResourceKind::Rock, Some(ItemKind::GoldenPickaxe)) => 3,
                (ResourceKind::Rock, Some(ItemKind::StonePickaxe)) => 2,
                (ResourceKind::Rock, Some(ItemKind::WoodenPickaxe)) => 1,
                _ => 0,
            };
            assert_eq!(amount(ResourceKind::Rock), expected_rock);
            let expected_gold = match (second_kind, tool) {
                (ResourceKind::Gold, Some(ItemKind::GoldenPickaxe)) => 2,
                (ResourceKind::Gold, Some(ItemKind::StonePickaxe)) => 1,
                _ => 0,
            };
            assert_eq!(amount(ResourceKind::Gold), expected_gold);
        }
    }
}
