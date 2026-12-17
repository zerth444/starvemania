use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::{
    hud::{
        health_flash_strength, icon_for, Notice, DAMAGE_FLASH_COLOR, HEALTH_FLASH_PEAK,
        HEALTH_FLASH_SECS,
    },
    inventory::{Inventory, ItemKind},
    lakes::Lakes,
    player::{Player, PLAYER_R},
    survival::{RunEnded, Stats},
    visuals::{rgb, sd_round_box, sd_triangle, sprite_polygon, Canvas, Hud},
    world::{Collider, Rng, WORLD_HALF},
    GameState,
};

pub(crate) const WOLF_RADIUS: f32 = 19.0;
const WOLF_HP: u8 = 60;
const BITE_DAMAGE: f32 = 9.0;
const BODY_CONTACT: f32 = PLAYER_R + WOLF_RADIUS;
const WOLF_SORT_BASE: f32 = 9.92;
// The player's frontmost child (the filled hand) is 0.010 above its root.
const POUNCE_LAYER_OFFSET: f32 = 0.020;
const BITE_INTERVAL: f32 = 2.0;
const NOTICE_RADIUS: f32 = 320.0;
const WANDER_RADIUS: f32 = 175.0;
const LOOT_REACH: f32 = 44.0;
const COUNT: usize = 11;
const FLASH_STEPS: usize = 16;
const WOLF_SPRITE_SIZE: f32 = 84.0;
const WOLF_LUNGE_LIFT: f32 = 7.0;

#[derive(Clone, Copy)]
enum Motion {
    Rest(f32),
    Burst {
        elapsed: f32,
        seconds: f32,
        distance: f32,
        aim: Vec2,
        hunts: bool,
        contacted: bool,
    },
}

#[derive(Component)]
pub(crate) struct Wolf {
    home: Vec2,
    motion: Motion,
    rng: Rng,
    hp: u8,
    hurt_elapsed: f32,
    bite_cooldown: f32,
    heading: Vec2,
}

impl Wolf {
    pub(crate) fn new(home: Vec2, seed: u64) -> Self {
        let mut rng = Rng(seed.max(1));
        Self {
            home,
            motion: Motion::Rest(rng.range(0.65, 1.65)),
            rng,
            hp: WOLF_HP,
            hurt_elapsed: HEALTH_FLASH_SECS,
            bite_cooldown: 0.0,
            heading: Vec2::X,
        }
    }

    pub(crate) fn hit(&mut self, damage: u8) {
        self.hp = self.hp.saturating_sub(damage);
        self.hurt_elapsed = 0.0;
    }

    pub(crate) fn health(&self) -> u8 {
        self.hp
    }

    fn next_burst(&mut self, here: Vec2, player: Vec2) -> Motion {
        let delta = player - here;
        let hunts = delta.length_squared() < NOTICE_RADIUS * NOTICE_RADIUS;
        let direction = if hunts {
            delta
        } else if here.distance_squared(self.home) > WANDER_RADIUS * WANDER_RADIUS {
            self.home - here
        } else {
            Vec2::from_angle(self.rng.range(0.0, std::f32::consts::TAU))
        };
        let duration = if hunts { 0.38 } else { 0.50 };
        let distance = if hunts {
            // Commit to the player's center as it was at takeoff, not a stand-off ring.
            delta.length().clamp(12.0, 94.0)
        } else {
            self.rng.range(36.0, 62.0)
        };
        Motion::Burst {
            elapsed: 0.0,
            seconds: duration,
            distance,
            aim: direction.try_normalize().unwrap_or(self.heading),
            hunts,
            contacted: false,
        }
    }

    fn advance(
        &mut self,
        dt: f32,
        mut pos: Vec2,
        player: Vec2,
        clear: impl Fn(Vec2) -> bool,
    ) -> (Vec2, Option<Vec2>, bool) {
        let mut remaining = dt;
        let mut facing = None;
        let mut bite = false;
        while remaining > 0.000001 {
            match self.motion {
                Motion::Rest(left) => {
                    let step = remaining.min(left);
                    remaining -= step;
                    self.bite_cooldown = (self.bite_cooldown - step).max(0.0);
                    self.motion = if step >= left {
                        self.next_burst(pos, player)
                    } else {
                        Motion::Rest(left - step)
                    };
                }
                Motion::Burst {
                    elapsed,
                    seconds,
                    distance,
                    aim,
                    hunts,
                    mut contacted,
                } => {
                    let step = remaining.min(seconds - elapsed);
                    remaining -= step;
                    self.bite_cooldown = (self.bite_cooldown - step).max(0.0);
                    let next = elapsed + step;
                    // Ease in and out of each burst; no drifting in the Rest state.
                    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
                    let travel = distance * (ease(next / seconds) - ease(elapsed / seconds));
                    let substeps = (travel / 8.0).ceil().max(1.0) as u32;
                    let stride = aim * (travel / substeps as f32);
                    for _ in 0..substeps {
                        for move_by in [
                            stride,
                            stride * Vec2::X,
                            stride * Vec2::Y,
                            aim.perp() * stride.length(),
                        ] {
                            if move_by.length_squared() <= 0.000001 {
                                continue;
                            }
                            let proposed = pos + move_by;
                            if !clear(proposed) {
                                continue;
                            }
                            // The player is only a hitbox here, not terrain. The wolf keeps
                            // moving to the aimed center and never displaces the player.
                            let contact = swept_contact(pos, move_by, player);
                            pos = proposed;
                            if hunts && contact && !contacted {
                                // Contact consumes this lunge even if a bite is still cooling down.
                                contacted = true;
                                if self.bite_cooldown <= 0.000001 {
                                    self.bite_cooldown = BITE_INTERVAL;
                                    bite = true;
                                }
                            }
                            break;
                        }
                    }
                    self.heading = aim;
                    facing = Some(aim);
                    self.motion = if next >= seconds {
                        Motion::Rest(if hunts {
                            0.43
                        } else {
                            self.rng.range(0.85, 1.40)
                        })
                    } else {
                        Motion::Burst {
                            elapsed: next,
                            seconds,
                            distance,
                            aim,
                            hunts,
                            contacted,
                        }
                    };
                }
            }
        }
        (pos, facing, bite)
    }
}

/// Contact anywhere on the accepted movement segment, including a lunge from
/// already on top of the player. Never clips or displaces either participant.
fn swept_contact(start: Vec2, motion: Vec2, player: Vec2) -> bool {
    let len = motion.length_squared();
    let t = if len > 0.0 {
        ((player - start).dot(motion) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (start + motion * t).distance_squared(player) <= BODY_CONTACT * BODY_CONTACT
}

#[derive(Resource)]
pub(crate) struct WolfPopulation {
    pub(crate) initialized: bool,
    replenish: f32,
    rng: Rng,
}

impl Default for WolfPopulation {
    fn default() -> Self {
        Self {
            initialized: false,
            replenish: 25.0,
            rng: Rng(0x7F39_EC44_3750_11B3),
        }
    }
}

#[derive(Resource)]
pub(crate) struct WolfArt {
    frames: [Handle<Image>; FLASH_STEPS + 1],
    shadow: Handle<Image>,
}

#[derive(Component)]
pub(crate) struct WolfDrop(pub(crate) ItemKind, pub(crate) u32, bool);

fn wolf_image(damage_strength: f32) -> Image {
    let mut art = Canvas::new(108);
    let at = Vec2::splat(54.0);
    // Tint the colored body layers just like the player's body, not the outlines or eyes.
    let fur = |base: u32| {
        let [r, g, b, _] = rgb(base, 1.0);
        let shade = Color::srgb(r, g, b)
            .mix(&DAMAGE_FLASH_COLOR, damage_strength)
            .to_srgba();
        [shade.red, shade.green, shade.blue, 1.0]
    };
    // Top-down, +X towards the nose: a short dark ruff, large pointed ears
    // and a broad face with two flank tufts. The small rear tail is secondary.
    const OUTLINE: &[(f32, f32)] = &[
        (-43., 0.),
        (-31., -7.),
        (-28., -16.),
        (-20., -23.),
        (-9., -23.),
        (-13., -33.),
        (-1., -30.),
        (4., -38.),
        (17., -32.),
        (20., -19.),
        (28., -23.),
        (25., -16.),
        (39., -6.),
        (44., 0.),
        (39., 6.),
        (25., 16.),
        (28., 23.),
        (20., 19.),
        (17., 32.),
        (4., 38.),
        (-1., 30.),
        (-13., 33.),
        (-9., 23.),
        (-20., 23.),
        (-28., 16.),
        (-31., 7.),
    ];
    let shell = |p| sprite_polygon(p - at, OUTLINE);
    art.paint(rgb(0x20262D, 1.0), |p| shell(p) - 2.8);
    art.paint(fur(0x46525E), shell);
    art.paint(fur(0x333C48), |p| {
        let q = p - at;
        shell(p).max(sprite_polygon(
            q,
            &[
                (-43., 0.),
                (-23., -19.),
                (3., -15.),
                (12., -3.),
                (3., 15.),
                (-23., 19.),
            ],
        ))
    });
    let mirror = |p: Vec2| {
        let q = p - at;
        Vec2::new(q.x, q.y.abs())
    };
    art.paint(fur(0x6B7885), |p| {
        shell(p).max(sprite_polygon(
            mirror(p),
            &[
                (-19., 19.),
                (-9., 22.),
                (4., 38.),
                (16., 33.),
                (21., 18.),
                (8., 20.),
                (0., 14.),
            ],
        ))
    });
    art.paint(fur(0x303743), |p| {
        sd_triangle(
            mirror(p),
            Vec2::new(4.5, 31.5),
            Vec2::new(14., 28.),
            Vec2::new(12., 19.),
        )
    });
    art.paint(fur(0x78838D), |p| {
        sprite_polygon(
            p - at,
            &[
                (-1., -15.),
                (9., -20.),
                (21., -13.),
                (35., -6.),
                (40., 0.),
                (35., 6.),
                (21., 13.),
                (9., 20.),
                (-1., 15.),
                (4., 0.),
            ],
        )
    });
    art.paint(fur(0xBCC5C8), |p| {
        sprite_polygon(
            mirror(p),
            &[
                (14., 6.),
                (24., 7.),
                (28., 2.5),
                (40., 1.),
                (37., 7.),
                (26., 14.),
                (26., 17.),
                (19., 15.),
                (12., 18.),
                (14., 12.),
            ],
        )
    });
    art.paint(fur(0x48515C), |p| {
        sprite_polygon(
            p - at,
            &[
                (23., -9.),
                (31., -7.),
                (37., -5.),
                (42., 0.),
                (37., 5.),
                (31., 7.),
                (23., 9.),
                (29., 0.),
            ],
        )
    });
    art.paint(rgb(0xEEE9DC, 1.0), |p| {
        sd_triangle(
            mirror(p),
            Vec2::new(27., 7.),
            Vec2::new(35., 5.8),
            Vec2::new(34., 12.4),
        )
    });
    art.paint(rgb(0x232833, 1.0), |p| {
        sd_round_box(p - at - Vec2::new(37.8, 0.), Vec2::new(5.5, 5.), 2.6)
    });
    art.paint(rgb(0x939EAC, 0.55), |p| {
        (p - at - Vec2::new(38.5, -1.3)).length() - 0.95
    });
    art.paint(rgb(0x242936, 1.0), |p| {
        let q = mirror(p);
        sprite_polygon(q, &[(9., 13.), (19., 9.), (18., 15.), (11., 17.)])
    });
    art.paint(rgb(0xECD8A0, 1.0), |p| {
        let q = mirror(p);
        sprite_polygon(q, &[(12., 13.5), (17., 11.8), (16., 14.4), (13., 15.)])
    });
    art.into_image()
}

pub(crate) fn setup_wolf_art(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let frames = std::array::from_fn(|index| {
        let strength = HEALTH_FLASH_PEAK * index as f32 / FLASH_STEPS as f32;
        images.add(wolf_image(strength))
    });
    let mut shadow = Canvas::new_sized(64, 52);
    for radii in [
        Vec2::new(31., 25.),
        Vec2::new(27., 21.),
        Vec2::new(22., 17.),
    ] {
        shadow.paint(rgb(0x101A1D, 0.085), |p| {
            (((p - Vec2::new(32., 26.)) / radii).length() - 1.0) * 4.0
        });
    }
    commands.insert_resource(WolfArt {
        frames,
        shadow: images.add(shadow.into_image()),
    });
}

fn wolf_lunge_lift(motion: Motion, moved: bool) -> f32 {
    if let Motion::Burst {
        elapsed,
        seconds,
        hunts,
        ..
    } = motion
    {
        let progress = elapsed / seconds;
        if moved && (0.0..1.0).contains(&progress) {
            let height = if hunts {
                WOLF_LUNGE_LIFT
            } else {
                WOLF_LUNGE_LIFT * 0.72
            };
            return height * (std::f32::consts::PI * progress).sin().powi(2);
        }
    }
    0.0
}

fn wolf_lift_anchor(rotation: Quat, lift: f32) -> Anchor {
    // Offset only the sprite quad in screen-up +Y; body size, ground position,
    // collision, and draw-depth remain owned by the unchanged ground transform.
    Anchor((rotation.inverse() * Vec3::Y).truncate() * (-lift / WOLF_SPRITE_SIZE))
}

fn wolf_ground_depth(pos: Vec2) -> f32 {
    WOLF_SORT_BASE - pos.y * 0.001
}

fn wolf_draw_depth(pos: Vec2, player: &Transform) -> f32 {
    let natural = wolf_ground_depth(pos);
    if pos.distance_squared(player.translation.truncate()) <= BODY_CONTACT * BODY_CONTACT {
        // Draw the pounce across the player, including the player's hands and held tool.
        natural.max(player.translation.z + POUNCE_LAYER_OFFSET)
    } else {
        natural
    }
}

pub(crate) fn spawn_wolf(commands: &mut Commands, art: &WolfArt, pos: Vec2, seed: u64) {
    commands
        .spawn((
            Wolf::new(pos, seed),
            Collider {
                radius: WOLF_RADIUS,
            },
            Sprite {
                image: art.frames[0].clone(),
                custom_size: Some(Vec2::splat(WOLF_SPRITE_SIZE)),
                ..default()
            },
            Transform::from_translation(pos.extend(wolf_ground_depth(pos))),
        ))
        .with_children(|wolf| {
            wolf.spawn((
                Sprite {
                    image: art.shadow.clone(),
                    custom_size: Some(Vec2::new(67.0, 54.0)),
                    ..default()
                },
                // The shadow stays on the ground and below both sprites during contact.
                Transform::from_xyz(0.0, 0.0, -0.16),
            ));
        });
}

pub(crate) fn populate_wolves(
    mut commands: Commands,
    mut population: ResMut<WolfPopulation>,
    time: Res<Time>,
    player: Single<&Transform, With<Player>>,
    wolves: Query<&Transform, With<Wolf>>,
    solids: Query<(&Transform, &Collider), (Without<Player>, Without<Wolf>)>,
    lakes: Res<Lakes>,
    art: Res<WolfArt>,
    recording: Option<Res<crate::recording::DuskRecording>>,
) {
    if recording.as_ref().is_some_and(|r| r.wolf_demo()) {
        return;
    }
    let player_pos = player.translation.truncate();
    let spawn_count = if !population.initialized {
        population.initialized = true;
        COUNT
    } else if wolves.iter().count() < COUNT {
        population.replenish -= time.delta_secs();
        if population.replenish <= 0.0 {
            population.replenish = 25.0;
            1
        } else {
            0
        }
    } else {
        0
    };
    let mut chosen = Vec::new();
    let limit = WORLD_HALF - 135.0;
    for _ in 0..spawn_count {
        let pos = (0..100)
            .map(|_| {
                Vec2::new(
                    population.rng.range(-limit, limit),
                    population.rng.range(-limit, limit),
                )
            })
            .find(|&p| {
                p.distance(player_pos) > NOTICE_RADIUS + 50.0
                    && !lakes.contains_with_margin(p, WOLF_RADIUS + 10.0)
                    && solids.iter().all(|(tf, collider)| {
                        p.distance(tf.translation.truncate()) > collider.radius + WOLF_RADIUS + 8.0
                    })
                    && wolves
                        .iter()
                        .all(|tf| p.distance(tf.translation.truncate()) > 205.0)
                    && chosen.iter().all(|&q| p.distance(q) > 205.0)
            });
        if let Some(pos) = pos {
            chosen.push(pos);
            spawn_wolf(&mut commands, &art, pos, population.rng.next_u64());
        }
    }
}

pub(crate) fn update_wolves(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<&Transform, With<Player>>,
    mut wolves: Query<
        (Entity, &mut Wolf, &mut Transform, &mut Sprite, &mut Anchor),
        Without<Player>,
    >,
    solids: Query<(&Transform, &Collider), (Without<Player>, Without<Wolf>)>,
    lakes: Res<Lakes>,
    hud: Res<Hud>,
    art: Res<WolfArt>,
    mut stats: ResMut<Stats>,
    mut next: ResMut<NextState<GameState>>,
) {
    let player = player.into_inner();
    let player_pos = player.translation.truncate();
    for (entity, mut wolf, mut tf, mut sprite, mut anchor) in &mut wolves {
        let pos = tf.translation.truncate();
        if wolf.hp == 0 {
            commands.entity(entity).despawn();
            spawn_drops(&mut commands, &hud, pos);
            continue;
        }
        let clear = |p: Vec2| {
            p.abs().max_element() <= WORLD_HALF - WOLF_RADIUS - 8.0
                && !lakes.contains(p)
                && solids.iter().all(|(tf, collider)| {
                    p.distance_squared(tf.translation.truncate())
                        >= (collider.radius + WOLF_RADIUS).powi(2)
                })
        };
        let (end, facing, bites) =
            wolf.advance(time.delta_secs().min(0.25), pos, player_pos, clear);
        let moved = end.distance_squared(pos) > 0.0000001;
        if let Some(facing) = facing {
            if moved {
                tf.rotation = Quat::from_rotation_z(facing.to_angle());
            }
        }
        tf.translation = end.extend(wolf_draw_depth(end, player));
        let lift = wolf_lunge_lift(wolf.motion, moved);
        anchor.set_if_neq(wolf_lift_anchor(tf.rotation, lift));
        wolf.hurt_elapsed = (wolf.hurt_elapsed + time.delta_secs()).min(HEALTH_FLASH_SECS);
        let strength = health_flash_strength(wolf.hurt_elapsed);
        let frame = (strength / HEALTH_FLASH_PEAK * FLASH_STEPS as f32).round() as usize;
        if sprite.image != art.frames[frame] {
            sprite.image = art.frames[frame].clone();
        }
        if bites {
            stats.health = (stats.health - BITE_DAMAGE).max(0.0);
            if stats.health <= 0.0 {
                commands.init_resource::<RunEnded>();
                next.set(GameState::MainMenu);
                break;
            }
        }
    }
}

fn spawn_drops(commands: &mut Commands, hud: &Hud, pos: Vec2) {
    for (kind, amount, x) in [(ItemKind::RawMeat, 2, -12.0), (ItemKind::WolfFur, 1, 12.0)] {
        let drop = pos + Vec2::X * x;
        commands.spawn((
            WolfDrop(kind, amount, false),
            Transform::from_translation(drop.extend(9.0 - drop.y * 0.001)),
            Sprite {
                image: icon_for(hud, kind),
                custom_size: Some(Vec2::splat(34.0)),
                ..default()
            },
        ));
    }
}

pub(crate) fn collect_wolf_loot(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    mut drops: Query<(Entity, &Transform, &mut WolfDrop)>,
    mut inventory: ResMut<Inventory>,
    mut notice: ResMut<Notice>,
) {
    let player = player.translation.truncate();
    for (entity, tf, mut loot) in &mut drops {
        if player.distance_squared(tf.translation.truncate()) > LOOT_REACH * LOOT_REACH {
            loot.2 = false;
            continue;
        }
        if inventory.add(loot.0, loot.1) {
            commands.entity(entity).despawn();
        } else if !loot.2 {
            notice.show("No space for wolf loot");
            loot.2 = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pouncing_wolf_draws_above_body_hands_and_tool_only_during_overlap() {
        let center = Vec2::new(72.0, -180.0);
        let player = Transform::from_translation(center.extend(10.0 - center.y * 0.001));
        let frontmost_hand = player.translation.z + 0.010;
        for direction in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            for gap in [0.0, BODY_CONTACT * 0.5, BODY_CONTACT - 0.01] {
                assert!(wolf_draw_depth(center + direction * gap, &player) > frontmost_hand);
            }
            for gap in [BODY_CONTACT + 0.01, 70.0, 130.0] {
                let ground = center + direction * gap;
                assert_eq!(wolf_draw_depth(ground, &player), wolf_ground_depth(ground));
            }
        }
        let behind = center + Vec2::Y * (BODY_CONTACT + 1.0);
        assert!(wolf_draw_depth(behind, &player) < player.translation.z);
    }

    #[test]
    fn lunge_visual_is_one_small_rigid_arc_with_a_fixed_ground_center() {
        let sample = |elapsed, moved| {
            wolf_lunge_lift(
                Motion::Burst {
                    elapsed,
                    seconds: 0.38,
                    distance: 94.0,
                    aim: Vec2::X,
                    hunts: true,
                    contacted: false,
                },
                moved,
            )
        };
        assert_eq!(wolf_lunge_lift(Motion::Rest(0.43), true), 0.0);
        assert_eq!(sample(0.0, true), 0.0);
        assert_eq!(sample(0.38, true), 0.0);
        assert_eq!(sample(0.19, false), 0.0);
        assert_eq!(sample(0.19, true), WOLF_LUNGE_LIFT);
        let arc = (0..=20)
            .map(|i| sample(0.38 * i as f32 / 20.0, true))
            .collect::<Vec<_>>();
        assert!(arc[..=10].windows(2).all(|p| p[0] < p[1]));
        assert!(arc[10..].windows(2).all(|p| p[0] > p[1]));
        assert!((arc[4] - arc[16]).abs() < 0.00001);

        for yaw in [-2.7, -1.5, 0.0, 2.25] {
            let rotation = Quat::from_rotation_z(yaw);
            let ground =
                Transform::from_translation(Vec3::new(25.0, -40.0, 10.1)).with_rotation(rotation);
            let lift = sample(0.19, true);
            let shift = -wolf_lift_anchor(rotation, lift).0 * WOLF_SPRITE_SIZE;
            // Each corner travels by the same world delta, with the exact same ground Z.
            for corner in [
                Vec2::splat(-42.0),
                Vec2::splat(42.0),
                Vec2::new(-42.0, 42.0),
            ] {
                let initial = ground.transform_point(corner.extend(0.0));
                let raised = ground.transform_point((corner + shift).extend(0.0));
                assert!((raised - initial).distance(Vec3::Y * lift) < 0.00002);
            }
            assert_eq!(ground.scale, Vec3::ONE);
        }
    }

    #[test]
    fn wolf_bursts_ease_and_come_to_a_complete_stop() {
        let mut wolf = Wolf::new(Vec2::ZERO, 4);
        wolf.motion = Motion::Rest(0.20);
        let target = Vec2::X * 230.0;
        let (p0, _, _) = wolf.advance(0.20, Vec2::ZERO, target, |_| true);
        let (p1, _, _) = wolf.advance(0.03, p0, target, |_| true);
        let (p2, _, _) = wolf.advance(0.14, p1, target, |_| true);
        let (p3, _, _) = wolf.advance(0.03, p2, target, |_| true);
        assert!(p1.x > 0.0 && p3.x - p2.x > p1.x);
        let (p4, _, _) = wolf.advance(0.18, p3, target, |_| true);
        let (p5, _, _) = wolf.advance(0.25, p4, target, |_| true);
        assert_eq!(p4, p5);
        assert!(p5.x > 90.0);
        let (p6, _, _) = wolf.advance(0.30, p5, target, |_| true);
        assert!(p6.x > p5.x);
    }

    #[test]
    fn each_sword_kills_a_fresh_wolf_in_the_requested_hit_count() {
        for (sword, damage, hits) in [
            (ItemKind::WoodenSword, 3, 20),
            (ItemKind::StoneSword, 5, 12),
            (ItemKind::GoldenSword, 8, 8),
        ] {
            check_fresh_wolf_with_sword(sword, damage, hits, Vec2::X * 55.0);
        }
    }

    #[test]
    fn sword_can_hit_a_wolf_overlapping_the_exact_player_center() {
        check_fresh_wolf_with_sword(ItemKind::GoldenSword, 8, 8, Vec2::ZERO);
    }

    fn check_fresh_wolf_with_sword(sword: ItemKind, damage: u8, hits: u8, loc: Vec2) {
        use crate::crafting::Crafting;
        use crate::hud::{DragState, SelectedSlot};
        use crate::player::{advance_swing, attack_input, AttackState};
        use crate::settings::Settings;
        use crate::visuals::setup_shared;
        use std::time::Duration;

        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        world.init_resource::<Assets<Font>>();
        world.run_system_cached(setup_shared).unwrap();
        world.run_system_cached(setup_wolf_art).unwrap();
        world.init_resource::<Lakes>();
        world.init_resource::<Time>();
        world.init_resource::<Stats>();
        world.init_resource::<Settings>();
        world.init_resource::<DragState>();
        world.init_resource::<SelectedSlot>();
        world.init_resource::<Crafting>();
        world.init_resource::<Notice>();
        world.init_resource::<NextState<GameState>>();
        let mut inv = Inventory::default();
        assert!(inv.add(sword, 1));
        world.insert_resource(inv);
        let mut mouse = ButtonInput::<MouseButton>::default();
        mouse.press(MouseButton::Left);
        world.insert_resource(mouse);
        world.spawn(Window::default());
        let player = world
            .spawn((Player, Transform::default(), AttackState::default()))
            .id();
        let wolf = world
            .spawn((
                Wolf::new(loc, 15),
                Transform::from_translation(loc.extend(0.0)),
                Sprite::default(),
            ))
            .id();
        world.spawn((
            crate::world::Resource {
                kind: crate::world::ResourceKind::Tree,
            },
            Transform::from_xyz(66.0, 0.0, 0.0),
            Collider { radius: 25.0 },
            crate::world::Feedback {
                shake: 0.0,
                pulse: 0.0,
            },
        ));
        for count in 1..=hits {
            let expected = WOLF_HP.saturating_sub(count * damage);
            assert_eq!(expected == 0, count == hits);
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(560));
            world.run_system_cached(attack_input).unwrap();
            world.run_system_cached(advance_swing).unwrap();
            assert_eq!(world.get::<Wolf>(wolf).unwrap().health(), expected);
        }
        world.run_system_cached(update_wolves).unwrap();
        assert!(world.get::<Wolf>(wolf).is_none());
        assert_eq!(world.query::<&WolfDrop>().iter(&world).count(), 2);
        world.get_mut::<Transform>(player).unwrap().translation = loc.extend(0.0);
        world.run_system_cached(collect_wolf_loot).unwrap();
        world.run_system_cached(collect_wolf_loot).unwrap();
        assert_eq!(world.resource::<Inventory>().count(ItemKind::RawMeat), 2);
        assert_eq!(
            world
                .resource::<Inventory>()
                .count(crate::world::ResourceKind::Tree.into()),
            0
        );
        assert_eq!(world.resource::<Inventory>().count(ItemKind::WolfFur), 1);
        assert_eq!(world.query::<&WolfDrop>().iter(&world).count(), 0);
    }

    #[test]
    fn sidestepping_the_committed_lunge_evades_a_bite() {
        let mut stood = Wolf::new(Vec2::ZERO, 12);
        let mut dodged = Wolf::new(Vec2::ZERO, 12);
        stood.motion = Motion::Rest(0.0);
        dodged.motion = Motion::Rest(0.0);
        let original = Vec2::X * 62.0;
        let (p0, _, _) = stood.advance(0.10, Vec2::ZERO, original, |_| true);
        let (p1, _, _) = dodged.advance(0.10, Vec2::ZERO, original, |_| true);
        assert!(stood.advance(0.28, p0, original, |_| true).2);
        assert!(
            !dodged
                .advance(0.28, p1, original + Vec2::Y * 55.0, |_| true)
                .2
        );
    }

    #[test]
    fn lunge_crosses_the_contact_ring_and_ends_on_player_center() {
        let target = Vec2::X * 68.0;
        let mut wolf = Wolf::new(Vec2::ZERO, 12);
        let Motion::Burst { distance, aim, .. } = wolf.next_burst(Vec2::ZERO, target) else {
            panic!("no burst")
        };
        assert_eq!(aim * distance, target);
        wolf.motion = Motion::Rest(0.0);
        let (first_contact, _, bitten) = wolf.advance(0.18, Vec2::ZERO, target, |_| true);
        assert!(bitten);
        assert!((15.0..BODY_CONTACT).contains(&first_contact.distance(target)));
        let (end, _, second_bite) = wolf.advance(0.20, first_contact, target, |_| true);
        assert!(!second_bite);
        assert!(end.distance(target) < 0.002, "{end:?} vs {target:?}");
        assert!(!swept_contact(Vec2::ZERO, Vec2::new(0.0, 2.0), target));
        assert!(swept_contact(Vec2::ZERO, Vec2::new(130.0, 0.0), target));
    }

    #[test]
    fn continuous_contact_produces_at_most_one_bite_every_two_seconds() {
        let mut wolf = Wolf::new(Vec2::ZERO, 5);
        wolf.motion = Motion::Rest(0.0);
        let player = Vec2::X * BODY_CONTACT;
        let mut here = Vec2::ZERO;
        let mut bites = Vec::new();
        for tick in 0..=600 {
            let (pos, _, bitten) = wolf.advance(0.01, here, player, |_| true);
            here = pos;
            assert!(here.distance(player) <= BODY_CONTACT + 12.01);
            if bitten {
                bites.push(tick);
            }
        }
        assert!(bites.len() >= 2 && bites.len() <= 4, "{bites:?}");
        assert!(
            bites.windows(2).all(|pair| pair[1] - pair[0] >= 200),
            "{bites:?}"
        );
    }

    #[test]
    fn same_player_damage_pulse_tints_wolf_red_then_returns_to_normal() {
        assert_eq!(health_flash_strength(0.0), 0.0);
        assert!(
            (health_flash_strength(HEALTH_FLASH_SECS * 0.5) - HEALTH_FLASH_PEAK).abs() < 0.00001
        );
        assert_eq!(health_flash_strength(HEALTH_FLASH_SECS), 0.0);
        let base = wolf_image(0.0);
        let red = wolf_image(HEALTH_FLASH_PEAK);
        let pixel = 4 * (59 * 108 + 72);
        let base = &base.data.as_ref().unwrap()[pixel..pixel + 4];
        let red = &red.data.as_ref().unwrap()[pixel..pixel + 4];
        assert!(red[0] > base[0] && red[1] < base[1] && red[2] < base[2]);
    }

    #[test]
    fn single_bite_per_burst_and_no_tunneling_through_obstacles() {
        let mut wolf = Wolf::new(Vec2::ZERO, 6);
        wolf.motion = Motion::Rest(0.0);
        let (at_wall, _, bite) = wolf.advance(0.38, Vec2::ZERO, Vec2::X * 110.0, |p| p.x < 14.0);
        assert!(at_wall.x < 14.0);
        assert!(!bite);
        wolf.motion = Motion::Rest(0.0);
        let player = Vec2::X * 49.0;
        let (pos, _, bitten) = wolf.advance(0.24, Vec2::ZERO, player, |_| true);
        assert!(bitten);
        let (_, _, repeat) = wolf.advance(0.14, pos, player, |_| true);
        assert!(!repeat);
    }
}
