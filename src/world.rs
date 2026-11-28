use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::collections::HashMap;
use std::f32::consts::PI;

use crate::berries::{BerryBush, BushBerry, MAX_BERRIES};
use crate::lakes::{Lake, Lakes};
use crate::{player::Player, visuals::Shared};

pub(crate) const WORLD_HALF: f32 = 1600.0;

const TREE_COUNT: usize = 80;
const ROCK_COUNT: usize = 40;
const GOLD_COUNT: usize = 12;
const BUSH_COUNT: usize = 12;

const COL_GRASS: Color = Color::srgb(0.17, 0.32, 0.19);
const FOREST_CHUNK: f32 = 640.0;
const TREES_PER_ROW: i32 = 8;
// Keep resources above players while preserving their relative depth order.
const RESOURCE_DRAW_OFFSET: f32 = 4.0;

#[derive(Component)]
pub(crate) struct Ground;

#[derive(Default)]
pub(crate) struct ForestChunks {
    view: Option<(IVec2, IVec2)>,
    entities: HashMap<IVec2, Entity>,
}

#[derive(Component)]
pub(crate) struct Collider {
    pub(crate) radius: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResourceKind {
    Tree,
    Rock,
    Gold,
    Berry,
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

#[derive(Resource)]
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub(crate) fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / ((1u64 << 24) as f32)
    }
    pub(crate) fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }
}

pub(crate) fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    sh: Res<Shared>,
    mut rng: ResMut<Rng>,
    lakes: Res<Lakes>,
) {
    commands.spawn((
        Ground,
        Mesh2d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial2d(mats.add(COL_GRASS)),
        Transform::from_xyz(0.0, 0.0, -10.0).with_scale(Vec3::new(
            WORLD_HALF * 2.0,
            WORLD_HALF * 2.0,
            1.0,
        )),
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

    for (resource, pos) in resource_placements(&mut rng, &lakes.0) {
        spawn_resource(&mut commands, &sh, resource, pos);
    }
}

#[derive(Clone, Copy)]
struct ResourceSpawn {
    kind: ResourceKind,
    size: f32,
    angle: f32,
    branch_reach: Option<f32>,
}

impl ResourceSpawn {
    fn sample(kind: ResourceKind, rng: &mut Rng) -> Self {
        match kind {
            ResourceKind::Tree => {
                let size = rng.range(86.0, 116.0);
                let angle = rng.range(0.0, 4.0).floor() * (PI / 2.0);
                let branch_reach = rng.range(0.79, 0.83);
                Self {
                    kind,
                    size,
                    angle,
                    branch_reach: (rng.f32() < 0.40).then_some(branch_reach),
                }
            }
            ResourceKind::Rock | ResourceKind::Gold => Self {
                kind,
                size: rng.range(30.0, 40.0),
                angle: rng.range(0.0, PI),
                branch_reach: None,
            },
            ResourceKind::Berry => Self {
                kind,
                size: rng.range(39.0, 49.0),
                angle: rng.range(0.0, 2.0 * PI),
                branch_reach: None,
            },
        }
    }

    fn collider_radius(self) -> f32 {
        self.size
            * match self.kind {
                ResourceKind::Tree => 0.45,
                ResourceKind::Rock | ResourceKind::Gold => 0.95,
                ResourceKind::Berry => 0.78,
            }
    }

    fn footprint(self) -> f32 {
        self.size
            * match self.kind {
                ResourceKind::Tree if self.branch_reach.is_some() => 1.10,
                ResourceKind::Tree => 0.66,
                ResourceKind::Rock | ResourceKind::Gold | ResourceKind::Berry => 1.10,
            }
    }
}

fn pair_distance(first: ResourceSpawn, second: ResourceSpawn) -> f32 {
    let collision_clearance = first.collider_radius() + second.collider_radius() + 12.0;
    let visual_clearance = (first.footprint() + second.footprint()) * 0.72;
    collision_clearance.max(visual_clearance)
}

fn resource_placements(rng: &mut Rng, lakes: &[Lake]) -> Vec<(ResourceSpawn, Vec2)> {
    const GROUP_GAP: f32 = 26.0;
    const SPAWN_CLEARANCE: f32 = 180.0;

    let mut kinds = Vec::with_capacity(TREE_COUNT + ROCK_COUNT + GOLD_COUNT + BUSH_COUNT);
    for (kind, count) in [
        (ResourceKind::Tree, TREE_COUNT),
        (ResourceKind::Rock, ROCK_COUNT),
        (ResourceKind::Gold, GOLD_COUNT),
        (ResourceKind::Berry, BUSH_COUNT),
    ] {
        kinds.extend(std::iter::repeat_n(kind, count));
    }
    // Смешиваем очередь заранее, чтобы в одну пару могли попасть разные ресурсы.
    for i in (1..kinds.len()).rev() {
        let j = (rng.f32() * (i + 1) as f32) as usize;
        kinds.swap(i, j);
    }

    let resource_count = kinds.len();
    let mut placed: Vec<(ResourceSpawn, Vec2)> = Vec::with_capacity(resource_count);

    // Ресурсы «у берега»: у части озёр (shore_slots > 0) ставим 1-2 ресурса прямо у кромки пляжа.
    // Они берутся из общей очереди, поэтому общее количество каждого вида не меняется.
    for lake in lakes {
        for _ in 0..lake.shore_slots {
            let Some(kind) = kinds.pop() else {
                break;
            };
            let spawn = ResourceSpawn::sample(kind, rng);
            let footprint = spawn.footprint();
            let mut done = false;
            for _ in 0..200 {
                let pos = lake.shore_spot(rng.range(0.0, 2.0 * PI), footprint * 0.8);
                if pos.abs().max_element() + footprint <= WORLD_HALF
                    && pos.length() >= SPAWN_CLEARANCE + footprint
                    // ресурс может касаться пляжа, но не стоит в воде и не залезает на другие озёра
                    && !lakes.iter().any(|l| l.touches_circle(pos, footprint * 0.45))
                    && placed.iter().all(|&(other, other_pos)| {
                        let min_distance = footprint + other.footprint() + GROUP_GAP;
                        pos.distance_squared(other_pos) >= min_distance * min_distance
                    })
                {
                    placed.push((spawn, pos));
                    done = true;
                    break;
                }
            }
            if !done {
                kinds.push(kind); // не вышло — вернём в общую очередь
            }
        }
    }

    let mut groups = Vec::new();
    while let Some(kind) = kinds.pop() {
        let first = ResourceSpawn::sample(kind, rng);
        let second = if rng.f32() < 0.42 {
            kinds.pop().map(|kind| ResourceSpawn::sample(kind, rng))
        } else {
            None
        };
        groups.push((first, second));
    }

    // Крупным группам нужно больше свободного места. Мелкие заполнят промежутки после них.
    let group_size = |(first, second): &(ResourceSpawn, Option<ResourceSpawn>)| {
        first.footprint() + second.map_or(0.0, ResourceSpawn::footprint)
    };
    groups.sort_by(|a, b| group_size(b).total_cmp(&group_size(a)));

    for (first, second) in groups {
        let half_distance = second.map_or(0.0, |second| pair_distance(first, second) * 0.5);
        for _ in 0..500 {
            let center = Vec2::new(
                rng.range(-WORLD_HALF, WORLD_HALF),
                rng.range(-WORLD_HALF, WORLD_HALF),
            );
            let offset = Vec2::from_angle(rng.range(0.0, 2.0 * PI)) * half_distance;
            let group = [
                Some((first, center - offset)),
                second.map(|second| (second, center + offset)),
            ];

            // Проверяем группу целиком и держим зазор между всеми соседними группами.
            if group.iter().flatten().all(|&(resource, pos)| {
                let footprint = resource.footprint();
                pos.abs().max_element() + footprint <= WORLD_HALF
                    && pos.length() >= SPAWN_CLEARANCE + footprint
                    && !lakes.iter().any(|l| l.touches_circle(pos, footprint))
                    && placed.iter().all(|&(other, other_pos)| {
                        let min_distance = footprint + other.footprint() + GROUP_GAP;
                        pos.distance_squared(other_pos) >= min_distance * min_distance
                    })
            }) {
                placed.extend(group.into_iter().flatten());
                break;
            }
        }
    }
    placed
}

fn spawn_resource(commands: &mut Commands, sh: &Shared, resource: ResourceSpawn, pos: Vec2) {
    let root_z = world_depth(pos.y, true);
    let mut root = commands.spawn((
        Resource {
            kind: resource.kind,
        },
        Collider {
            radius: resource.collider_radius(),
        },
        Feedback {
            shake: 0.0,
            pulse: 0.0,
        },
        Transform::from_xyz(pos.x, pos.y, root_z),
        Visibility::default(),
    ));
    if resource.kind == ResourceKind::Berry {
        root.insert(BerryBush::default());
    }
    root.with_children(|children| match resource.kind {
        ResourceKind::Tree => spawn_tree_visuals(children, sh, resource),
        ResourceKind::Rock | ResourceKind::Gold => {
            spawn_rock_visuals(children, sh, resource, root_z)
        }
        ResourceKind::Berry => spawn_bush_visuals(children, sh, resource),
    });
}

fn spawn_resource_visual<'a>(
    children: &'a mut ChildSpawnerCommands<'_>,
    mesh: &Handle<Mesh>,
    material: &Handle<ColorMaterial>,
    transform: Transform,
) -> EntityCommands<'a> {
    children.spawn((
        ResourceVisual {
            base_pos: transform.translation,
            base_scale: transform.scale,
        },
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        transform,
    ))
}

fn spawn_bush_visuals(children: &mut ChildSpawnerCommands<'_>, sh: &Shared, bush: ResourceSpawn) {
    let rotation = Quat::from_rotation_z(bush.angle);
    for (depth, size, material) in [
        (0.0, bush.size * 1.04, &sh.bush_outline),
        (0.001, bush.size, &sh.bush_green),
        (0.002, bush.size * 0.72, &sh.bush_highlight),
    ] {
        spawn_resource_visual(
            children,
            &sh.bush_canopy,
            material,
            Transform {
                translation: Vec3::new(0.0, 0.0, depth),
                rotation,
                scale: Vec3::new(size, size, 1.0),
            },
        );
    }

    let berry_positions: [Vec2; MAX_BERRIES] = [
        Vec2::new(-0.29, 0.21),
        Vec2::new(0.035, 0.255),
        Vec2::new(0.30, 0.025),
        Vec2::new(0.014, -0.087),
        Vec2::new(-0.275, -0.24),
    ];
    let direction = Vec2::from_angle(bush.angle);
    for (i, position) in berry_positions.into_iter().enumerate() {
        let center = direction.rotate(position) * bush.size;
        for (offset, depth, radius, material) in [
            (Vec2::ZERO, 0.007, 0.129, &sh.berry),
            (Vec2::new(-0.025, 0.035), 0.008, 0.035, &sh.berry_glint),
        ] {
            spawn_resource_visual(
                children,
                &sh.circle,
                material,
                Transform::from_translation((center + offset * bush.size).extend(depth))
                    .with_scale(Vec3::splat(radius * bush.size)),
            )
            .insert((BushBerry(i), Visibility::Inherited));
        }
    }
}

pub(crate) fn extend_forest(
    mut commands: Commands,
    camera: Single<(&Transform, &Projection), With<Camera2d>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut ground: Single<&mut Transform, (With<Ground>, Without<Camera2d>)>,
    sh: Res<Shared>,
    mut forest: Local<ForestChunks>,
) {
    let (camera_transform, projection) = *camera;
    let Projection::Orthographic(projection) = projection else {
        return;
    };
    let center = camera_transform.translation.truncate();
    let span = Vec2::new(window.width(), window.height()) * projection.scale;
    ground.translation = center.extend(-10.0);
    ground.scale = (span + Vec2::splat(4.0)).extend(1.0);

    // A margin keeps crowns visible while their trunks are just outside the viewport.
    let reach = span * 0.5 + Vec2::splat(160.0);
    let chunk_at = |pos: Vec2| {
        ((pos + Vec2::splat(WORLD_HALF)) / FOREST_CHUNK)
            .floor()
            .as_ivec2()
    };
    let min = chunk_at(center - reach);
    let max = chunk_at(center + reach);
    if forest.view == Some((min, max)) {
        return;
    }
    forest.view = Some((min, max));
    forest.entities.retain(|chunk, entity| {
        let visible = chunk.cmpge(min).all() && chunk.cmple(max).all();
        if !visible {
            commands.entity(*entity).despawn();
        }
        visible
    });
    for y in min.y..=max.y {
        for x in min.x..=max.x {
            let chunk = IVec2::new(x, y);
            let origin = chunk.as_vec2() * FOREST_CHUNK - Vec2::splat(WORLD_HALF);
            let opposite = origin + Vec2::splat(FOREST_CHUNK);
            if origin.min_element() >= -WORLD_HALF && opposite.max_element() <= WORLD_HALF {
                continue;
            }
            forest
                .entities
                .entry(chunk)
                .or_insert_with(|| spawn_forest_chunk(&mut commands, &sh, chunk, origin));
        }
    }
}

fn spawn_forest_chunk(commands: &mut Commands, sh: &Shared, chunk: IVec2, origin: Vec2) -> Entity {
    let seed = (u64::from(chunk.x as u32) << 32) | u64::from(chunk.y as u32);
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let spacing = FOREST_CHUNK / TREES_PER_ROW as f32;
    commands
        .spawn((Transform::default(), Visibility::Inherited))
        .with_children(|trees| {
            for y in 0..TREES_PER_ROW {
                for x in 0..TREES_PER_ROW {
                    let cell = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let pos = origin
                        + cell * spacing
                        + Vec2::new(rng.range(-15.0, 15.0), rng.range(-15.0, 15.0));
                    if pos.abs().max_element() < WORLD_HALF {
                        continue;
                    }
                    let canopy = if rng.f32() < 0.28 {
                        &sh.tree_b
                    } else {
                        &sh.tree_a
                    };
                    let size = rng.range(112.0, 145.0);
                    let mut tree = trees.spawn((
                        Transform::from_translation(pos.extend(world_depth(pos.y, true))),
                        Visibility::Inherited,
                    ));
                    // The row bordering playable ground can be harvested with the usual swing.
                    if pos.abs().max_element() < WORLD_HALF + spacing {
                        tree.insert((
                            Resource {
                                kind: ResourceKind::Tree,
                            },
                            Collider {
                                radius: size * 0.45,
                            },
                            Feedback {
                                shake: 0.0,
                                pulse: 0.0,
                            },
                        ));
                    }
                    tree.with_children(|crown| {
                        spawn_tree_crown(crown, sh, canopy, Vec2::ZERO, size, 0.0, 0.0);
                    });
                }
            }
        })
        .id()
}

fn spawn_tree_visuals(children: &mut ChildSpawnerCommands<'_>, sh: &Shared, tree: ResourceSpawn) {
    let mut material = &sh.tree_a;
    if let Some(reach) = tree.branch_reach {
        material = &sh.tree_b;
        let direction = Vec2::from_angle(tree.angle);
        for (offset, size, material) in
            [(-reach, 0.48, &sh.tree_a), (reach - 0.03, 0.39, &sh.tree_b)]
        {
            let end = direction * (offset * tree.size);
            spawn_resource_visual(
                children,
                &sh.round_sq,
                &sh.tree_wood,
                Transform {
                    translation: (end * 0.5).extend(-0.012),
                    rotation: Quat::from_rotation_z(tree.angle),
                    scale: Vec3::new(end.length() + tree.size * 0.13, tree.size * 0.14, 1.0),
                },
            );
            spawn_tree_crown(
                children,
                sh,
                material,
                end,
                size * tree.size,
                tree.angle,
                -0.006,
            );
        }
    }
    spawn_tree_crown(
        children,
        sh,
        material,
        Vec2::ZERO,
        tree.size,
        tree.angle,
        0.0,
    );
}

fn spawn_tree_crown(
    children: &mut ChildSpawnerCommands<'_>,
    sh: &Shared,
    canopy: &Handle<ColorMaterial>,
    center: Vec2,
    size: f32,
    angle: f32,
    depth: f32,
) {
    let rotation = Quat::from_rotation_z(angle);
    let direction = Vec2::from_angle(angle);
    for (layer, inset, width, material) in [
        (0.0, Vec2::ZERO, size * 1.07, &sh.tree_outline),
        (0.001, Vec2::ZERO, size, canopy),
        (
            0.002,
            Vec2::new(-0.08, 0.09) * size,
            size * 0.68,
            &sh.tree_highlight,
        ),
    ] {
        spawn_resource_visual(
            children,
            &sh.round_sq,
            material,
            Transform {
                translation: (center + direction.rotate(inset)).extend(depth + layer),
                rotation,
                scale: Vec3::new(width, width * 0.89, 1.0),
            },
        );
    }
}

fn spawn_rock_visuals(
    children: &mut ChildSpawnerCommands<'_>,
    sh: &Shared,
    rock: ResourceSpawn,
    root_z: f32,
) {
    let radius = rock.size;
    spawn_resource_visual(
        children,
        &sh.circle,
        &sh.shadow,
        Transform {
            translation: Vec3::new(0.0, -radius * 0.28, 0.5 - root_z),
            scale: Vec3::new(radius * 0.62, radius * 0.26, 1.0),
            ..default()
        },
    );
    let rotation = Quat::from_rotation_z(rock.angle);
    let (outline, body, facet, facet_mesh, facet_offset, facet_scale) =
        if rock.kind == ResourceKind::Gold {
            (
                &sh.gold_outline,
                &sh.gold_body,
                &sh.gold_facet,
                &sh.gold_facet_mesh,
                Vec2::ZERO,
                radius,
            )
        } else {
            (
                &sh.stone_outline,
                &sh.stone,
                &sh.stone_facet,
                &sh.stone_poly,
                Vec2::new(0.18, -0.18) * radius,
                radius * 0.55,
            )
        };
    for (mesh, pos, scale, material) in [
        (&sh.stone_poly, Vec3::ZERO, radius * 1.10, outline),
        (&sh.stone_poly, Vec3::new(0.0, 0.0, 0.002), radius, body),
        (facet_mesh, facet_offset.extend(0.004), facet_scale, facet),
    ] {
        spawn_resource_visual(
            children,
            mesh,
            material,
            Transform {
                translation: pos,
                rotation,
                scale: Vec3::splat(scale),
            },
        );
    }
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

fn world_depth(y: f32, is_resource: bool) -> f32 {
    let ground_depth = 10.0 - y * 0.001;
    if is_resource {
        ground_depth + RESOURCE_DRAW_OFFSET
    } else {
        ground_depth
    }
}

pub(crate) fn y_sort(
    mut q: Query<(&mut Transform, Option<&Resource>), Or<(With<Player>, With<Resource>)>>,
) {
    for (mut tf, resource) in &mut q {
        tf.translation.z = world_depth(tf.translation.y, resource.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_resource_draws_over_the_player_from_both_sides() {
        let mut world = World::new();
        for y in [-WORLD_HALF, WORLD_HALF] {
            let player = world
                .spawn((Player, Transform::from_xyz(0.0, -y, 0.0)))
                .id();
            let resources = [
                ResourceKind::Tree,
                ResourceKind::Rock,
                ResourceKind::Gold,
                ResourceKind::Berry,
            ]
            .map(|kind| {
                world
                    .spawn((Resource { kind }, Transform::from_xyz(0.0, y, 0.0)))
                    .id()
            });
            world.run_system_cached(y_sort).unwrap();
            let player_depth = world.get::<Transform>(player).unwrap().translation.z;
            for entity in resources {
                let resource_depth = world.get::<Transform>(entity).unwrap().translation.z;
                assert!(resource_depth - 0.012 > player_depth + 0.02);
            }
        }
    }

    #[test]
    fn forest_extends_past_both_edges_at_a_corner_and_unloads_offscreen() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<bevy::text::Font>>();
        world
            .run_system_cached(crate::visuals::setup_shared)
            .unwrap();
        world.spawn((Window::default(), PrimaryWindow));
        let ground = world.spawn((Ground, Transform::default())).id();
        let camera = world
            .spawn((
                Camera2d,
                Transform::from_xyz(-WORLD_HALF, WORLD_HALF, 0.0),
                Projection::Orthographic(OrthographicProjection {
                    scale: crate::camera::ZOOM_MAX,
                    ..OrthographicProjection::default_2d()
                }),
            ))
            .id();
        world.run_system_cached(extend_forest).unwrap();
        let mut crowns = world.query::<(&ResourceVisual, &ChildOf)>();
        let mut west = false;
        let mut north = false;
        for (_, parent) in crowns.iter(&world) {
            let pos = world.get::<Transform>(parent.parent()).unwrap().translation;
            west |= pos.x <= -WORLD_HALF;
            north |= pos.y >= WORLD_HALF;
            assert!(pos.truncate().abs().max_element() >= WORLD_HALF);
        }
        assert!(west && north);
        assert!(world.get::<Transform>(ground).unwrap().scale.x > 1900.0);
        let harvestable = world
            .query::<(&Resource, &Collider, &Feedback, &Transform)>()
            .iter(&world)
            .filter(|(resource, _, _, _)| resource.kind == ResourceKind::Tree)
            .map(|(_, _, _, transform)| transform.translation)
            .collect::<Vec<_>>();
        assert!(harvestable.iter().any(|pos| pos.x < -WORLD_HALF));
        assert!(harvestable.iter().any(|pos| pos.y > WORLD_HALF));

        world.get_mut::<Transform>(camera).unwrap().translation = Vec3::ZERO;
        world.run_system_cached(extend_forest).unwrap();
        assert_eq!(crowns.iter(&world).count(), 0);
    }

    #[test]
    fn startup_spawns_full_bushes_and_other_resources() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .init_asset::<bevy::text::Font>()
            .insert_resource(Rng(crate::WORLD_SEED))
            .init_resource::<Lakes>()
            .add_systems(Startup, (crate::visuals::setup_shared, setup_world).chain());
        app.update();
        let world = app.world_mut();
        let bush_canopy = world.resource::<Shared>().bush_canopy.id();
        let mut counts = [0; 4];
        for (resource, children) in world.query::<(&Resource, &Children)>().iter(world) {
            match resource.kind {
                ResourceKind::Tree => counts[0] += 1,
                ResourceKind::Rock => counts[1] += 1,
                ResourceKind::Gold => counts[3] += 1,
                ResourceKind::Berry => {
                    counts[2] += 1;
                    let mut canopy_layers = 0;
                    let mut visible_parts = [0; MAX_BERRIES];
                    for child in children.iter() {
                        if world
                            .get::<Mesh2d>(child)
                            .is_some_and(|mesh| mesh.0.id() == bush_canopy)
                        {
                            canopy_layers += 1;
                        }
                        if let Some(berry) = world.get::<BushBerry>(child) {
                            assert_eq!(
                                world.get::<Visibility>(child),
                                Some(&Visibility::Inherited)
                            );
                            visible_parts[berry.0] += 1;
                        }
                    }
                    assert_eq!(canopy_layers, 3);
                    assert_eq!(visible_parts, [2; MAX_BERRIES]);
                }
            }
        }
        assert_eq!(counts, [TREE_COUNT, ROCK_COUNT, BUSH_COUNT, GOLD_COUNT]);
    }

    #[test]
    fn some_lakes_have_shore_resources_and_some_do_not() {
        let lakes =
            crate::lakes::generate_lakes(&mut Rng(crate::WORLD_SEED ^ 0x1A4E_5EED_C0FF_EE01));
        assert!(lakes.len() >= 2, "озёр слишком мало: {}", lakes.len());
        for lake in &lakes {
            assert!(!lake.contains(Vec2::ZERO));
            assert!(lake.contains(lake.center));
        }
        let placements = resource_placements(&mut Rng(crate::WORLD_SEED), &lakes);
        assert_eq!(
            placements.len(),
            TREE_COUNT + ROCK_COUNT + BUSH_COUNT + GOLD_COUNT
        );
        for (resource, pos) in &placements {
            // никто не стоит в воде
            for lake in &lakes {
                assert!(!lake.contains(*pos));
                assert!(!lake.touches_circle(*pos, resource.footprint() * 0.40));
            }
        }
        // озёра, у кромки которых стоит ресурс, и озёра без соседей
        let with_neighbor = lakes
            .iter()
            .filter(|l| {
                placements
                    .iter()
                    .any(|(r, p)| l.touches_circle(*p, r.footprint() + 25.0))
            })
            .count();
        assert!(
            with_neighbor >= 1,
            "нет ни одного озера с ресурсом у берега"
        );
    }

    #[test]
    fn about_two_thirds_of_lakes_get_shore_resources() {
        let (mut with, mut total) = (0, 0);
        for seed in 1..=60u64 {
            let lakes = crate::lakes::generate_lakes(&mut Rng(seed * 7919));
            let placements = resource_placements(&mut Rng(seed), &lakes);
            for lake in &lakes {
                total += 1;
                if placements
                    .iter()
                    .any(|(r, p)| lake.touches_circle(*p, r.footprint() + 25.0))
                {
                    with += 1;
                }
            }
        }
        let share = with as f32 / total as f32;
        println!("озёр с ресурсами у берега: {with}/{total} = {share:.2}");
        assert!((0.5..=0.9).contains(&share), "доля {share}");
    }

    #[test]
    fn resources_form_singles_and_separate_pairs() {
        let mut pair_types = [false; 3];
        let mut has_bush_pair = false;
        for seed in 1..=32 {
            let placements = resource_placements(&mut Rng(seed), &[]);
            for (kind, expected) in [
                (ResourceKind::Tree, TREE_COUNT),
                (ResourceKind::Rock, ROCK_COUNT),
                (ResourceKind::Gold, GOLD_COUNT),
                (ResourceKind::Berry, BUSH_COUNT),
            ] {
                let count = placements
                    .iter()
                    .filter(|(resource, _)| resource.kind == kind)
                    .count();
                assert_eq!(count, expected);
            }
            assert!(placements
                .iter()
                .any(|(resource, _)| resource.branch_reach.is_some()));
            assert!(placements.iter().any(|(resource, _)| {
                resource.kind == ResourceKind::Tree && resource.branch_reach.is_none()
            }));

            let mut has_single = false;
            let mut has_pair = false;
            for (i, &(first, pos)) in placements.iter().enumerate() {
                if first.kind == ResourceKind::Tree {
                    let quarter_turns = first.angle / (PI / 2.0);
                    assert_eq!(quarter_turns, quarter_turns.round());
                }
                assert!(pos.abs().max_element() + first.footprint() <= WORLD_HALF);
                assert!(pos.length() >= 180.0 + first.footprint());
                let mut neighbors = 0;
                for (j, &(second, other_pos)) in placements.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let distance = pos.distance(other_pos);
                    assert!(distance > first.collider_radius() + second.collider_radius());
                    if distance < first.footprint() + second.footprint() + 25.9 {
                        neighbors += 1;
                        if first.kind == ResourceKind::Berry || second.kind == ResourceKind::Berry {
                            has_bush_pair = true;
                        } else if first.kind != ResourceKind::Gold
                            && second.kind != ResourceKind::Gold
                        {
                            let rock_count = usize::from(first.kind == ResourceKind::Rock)
                                + usize::from(second.kind == ResourceKind::Rock);
                            pair_types[rock_count] = true;
                        }
                    }
                }
                assert!(neighbors <= 1);
                has_single |= neighbors == 0;
                has_pair |= neighbors == 1;
            }
            assert!(has_single && has_pair);
        }
        assert_eq!(pair_types, [true; 3]);
        assert!(has_bush_pair);
    }
}
