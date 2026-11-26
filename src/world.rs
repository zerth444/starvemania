use bevy::prelude::*;
use std::f32::consts::PI;

use crate::{player::Player, visuals::Shared};

pub(crate) const WORLD_HALF: f32 = 1600.0;

const TREE_COUNT: usize = 80;
const ROCK_COUNT: usize = 40;

const COL_GRASS: Color = Color::srgb(0.17, 0.32, 0.19);
const COL_GRASS_FRAME: Color = Color::srgb(0.12, 0.24, 0.14);

#[derive(Component)]
pub(crate) struct Collider {
    pub(crate) radius: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum ResourceKind {
    Tree,
    Rock,
}

#[derive(Component)]
pub(crate) struct Resource {
    pub(crate) kind: ResourceKind,
}
#[derive(Component)]
pub(crate) struct Feedback {
    pub(crate) shake: f32,
    pub(crate) pulse: f32,
}
#[derive(Component, Clone, Copy)]
pub(crate) struct ResourceVisual {
    base_pos: Vec3,
    base_scale: Vec3,
}

impl ResourceKind {
    /// Если ресурс нельзя добыть голыми руками — сообщение для игрока.
    /// Когда появятся инструменты, здесь будет проверка предмета в руке.
    pub(crate) fn hand_block_message(self) -> Option<&'static str> {
        match self {
            ResourceKind::Tree => None,
            ResourceKind::Rock => Some("You can’t mine this with your hands"),
        }
    }
}

#[derive(Resource)]
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / ((1u64 << 24) as f32)
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }
}

pub(crate) fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    sh: Res<Shared>,
    mut rng: ResMut<Rng>,
) {
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(
            WORLD_HALF * 2.0 + 70.0,
            WORLD_HALF * 2.0 + 70.0,
        ))),
        MeshMaterial2d(mats.add(COL_GRASS_FRAME)),
        Transform::from_xyz(0.0, 0.0, -11.0),
    ));
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(WORLD_HALF * 2.0, WORLD_HALF * 2.0))),
        MeshMaterial2d(mats.add(COL_GRASS)),
        Transform::from_xyz(0.0, 0.0, -10.0),
    ));

    let patch = mats.add(Color::srgba(0.12, 0.25, 0.15, 0.45));
    for _ in 0..40 {
        let p = Vec2::new(
            rng.range(-WORLD_HALF, WORLD_HALF),
            rng.range(-WORLD_HALF, WORLD_HALF),
        );
        let s = rng.range(60.0, 170.0);
        commands.spawn((
            Mesh2d(sh.round_sq.clone()),
            MeshMaterial2d(patch.clone()),
            Transform {
                translation: p.extend(-9.5),
                scale: Vec3::new(s, s * 0.85, 1.0),
                ..default()
            },
        ));
    }

    let tuft = mats.add(Color::srgba(0.13, 0.27, 0.16, 0.6));
    for _ in 0..150 {
        let p = Vec2::new(
            rng.range(-WORLD_HALF, WORLD_HALF),
            rng.range(-WORLD_HALF, WORLD_HALF),
        );
        let s = rng.range(5.0, 9.0);
        commands.spawn((
            Mesh2d(sh.round_sq.clone()),
            MeshMaterial2d(tuft.clone()),
            Transform {
                translation: p.extend(-9.0),
                scale: Vec3::new(s, s, 1.0),
                ..default()
            },
        ));
    }

    let petal = mats.add(Color::srgb(0.18, 0.62, 0.52));
    let core = mats.add(Color::srgb(0.90, 0.45, 0.62));
    for _ in 0..26 {
        let p = Vec2::new(
            rng.range(-WORLD_HALF, WORLD_HALF),
            rng.range(-WORLD_HALF, WORLD_HALF),
        );
        let s = rng.range(6.0, 9.0);
        let rot = Quat::from_rotation_z(rng.range(0.0, PI));
        commands.spawn((
            Mesh2d(sh.flower.clone()),
            MeshMaterial2d(petal.clone()),
            Transform {
                translation: p.extend(-9.0),
                rotation: rot,
                scale: Vec3::splat(s),
                ..default()
            },
        ));
        commands.spawn((
            Mesh2d(sh.circle.clone()),
            MeshMaterial2d(core.clone()),
            Transform {
                translation: p.extend(-8.9),
                scale: Vec3::splat(2.4),
                ..default()
            },
        ));
    }

    let mut placed: Vec<(Vec2, f32)> = vec![(Vec2::ZERO, 180.0)];
    for (kind, count) in [
        (ResourceKind::Tree, TREE_COUNT),
        (ResourceKind::Rock, ROCK_COUNT),
    ] {
        for _ in 0..count {
            for _attempt in 0..60 {
                let pos = Vec2::new(
                    rng.range(-WORLD_HALF + 130.0, WORLD_HALF - 130.0),
                    rng.range(-WORLD_HALF + 130.0, WORLD_HALF - 130.0),
                );
                let r = match kind {
                    ResourceKind::Tree => 52.0,
                    ResourceKind::Rock => 40.0,
                };
                if placed.iter().all(|(p, pr)| p.distance(pos) > pr + r + 26.0) {
                    placed.push((pos, r));
                    spawn_resource(&mut commands, &sh, &mut rng, kind, pos);
                    break;
                }
            }
        }
    }
}

fn spawn_resource(
    commands: &mut Commands,
    sh: &Shared,
    rng: &mut Rng,
    kind: ResourceKind,
    pos: Vec2,
) {
    let (vr, cr) = match kind {
        ResourceKind::Tree => {
            let side = rng.range(86.0, 116.0);
            (side, side * 0.45)
        }
        ResourceKind::Rock => {
            let r = rng.range(30.0, 40.0);
            (r, r * 0.95)
        }
    };
    let root_z = 10.0 - pos.y * 0.001;
    let rot = if kind == ResourceKind::Rock {
        Quat::from_rotation_z(rng.range(0.0, PI))
    } else {
        Quat::IDENTITY
    };

    commands
        .spawn((
            Resource { kind },
            Collider { radius: cr },
            Feedback {
                shake: 0.0,
                pulse: 0.0,
            },
            Transform::from_xyz(pos.x, pos.y, root_z),
            Visibility::default(),
        ))
        .with_children(|p| {
            let sp = Vec3::new(0.0, -vr * 0.28, 0.5 - root_z);
            let ss = Vec3::new(vr * 0.62, vr * 0.26, 1.0);
            p.spawn((
                ResourceVisual {
                    base_pos: sp,
                    base_scale: ss,
                },
                Mesh2d(sh.circle.clone()),
                MeshMaterial2d(sh.shadow.clone()),
                Transform {
                    translation: sp,
                    scale: ss,
                    ..default()
                },
            ));
            match kind {
                ResourceKind::Tree => {
                    let (op, os) = (Vec3::ZERO, Vec3::splat(vr * 1.07));
                    p.spawn((
                        ResourceVisual {
                            base_pos: op,
                            base_scale: os,
                        },
                        Mesh2d(sh.round_sq.clone()),
                        MeshMaterial2d(sh.tree_outline.clone()),
                        Transform {
                            translation: op,
                            scale: os,
                            ..default()
                        },
                    ));
                    let (bp, bs) = (Vec3::new(0.0, 0.0, 0.002), Vec3::splat(vr));
                    let mat = if rng.f32() < 0.3 {
                        sh.tree_b.clone()
                    } else {
                        sh.tree_a.clone()
                    };
                    p.spawn((
                        ResourceVisual {
                            base_pos: bp,
                            base_scale: bs,
                        },
                        Mesh2d(sh.round_sq.clone()),
                        MeshMaterial2d(mat),
                        Transform {
                            translation: bp,
                            scale: bs,
                            ..default()
                        },
                    ));
                }
                ResourceKind::Rock => {
                    let (op, os) = (Vec3::ZERO, Vec3::splat(vr * 1.10));
                    p.spawn((
                        ResourceVisual {
                            base_pos: op,
                            base_scale: os,
                        },
                        Mesh2d(sh.stone_poly.clone()),
                        MeshMaterial2d(sh.stone_outline.clone()),
                        Transform {
                            translation: op,
                            rotation: rot,
                            scale: os,
                            ..default()
                        },
                    ));
                    let (bp, bs) = (Vec3::new(0.0, 0.0, 0.002), Vec3::splat(vr));
                    p.spawn((
                        ResourceVisual {
                            base_pos: bp,
                            base_scale: bs,
                        },
                        Mesh2d(sh.stone_poly.clone()),
                        MeshMaterial2d(sh.stone.clone()),
                        Transform {
                            translation: bp,
                            rotation: rot,
                            scale: bs,
                            ..default()
                        },
                    ));
                    let (fp, fs) = (
                        Vec3::new(vr * 0.18, -vr * 0.18, 0.004),
                        Vec3::splat(vr * 0.55),
                    );
                    p.spawn((
                        ResourceVisual {
                            base_pos: fp,
                            base_scale: fs,
                        },
                        Mesh2d(sh.stone_poly.clone()),
                        MeshMaterial2d(sh.stone_facet.clone()),
                        Transform {
                            translation: fp,
                            rotation: rot,
                            scale: fs,
                            ..default()
                        },
                    ));
                }
            }
        });
}

/// Дрожь ресурсов — мягкая, еле заметная.
pub(crate) fn resource_feedback(
    time: Res<Time>,
    mut roots: Query<(&mut Feedback, &Transform, &Children), Without<ResourceVisual>>,
    mut visuals: Query<(&ResourceVisual, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut fb, root_tf, children) in &mut roots {
        fb.shake = (fb.shake - dt * 3.2).max(0.0);
        fb.pulse = (fb.pulse - dt * 7.0).max(0.0);
        let mul = 1.0 + 0.05 * fb.pulse;
        let phase = root_tf.translation.x * 0.7 + root_tf.translation.y;
        let off = Vec2::new(
            fb.shake * 2.0 * (t * 24.0 + phase).sin(),
            fb.shake * 1.5 * (t * 19.0 + phase).cos(),
        );
        for child in children.iter() {
            if let Ok((vis, mut tf)) = visuals.get_mut(child) {
                tf.translation = vis.base_pos + off.extend(0.0);
                tf.scale = vis.base_scale * mul;
            }
        }
    }
}

pub(crate) fn y_sort(mut q: Query<&mut Transform, Or<(With<Player>, With<Resource>)>>) {
    for mut tf in &mut q {
        tf.translation.z = 10.0 - tf.translation.y * 0.001;
    }
}
