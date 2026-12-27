use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::crafting::Crafting;
use crate::hud::{cursor_over_hotbar, icon_for, DragState, Notice, SelectedSlot};
use crate::inventory::{Inventory, ItemKind};
use crate::lakes::Lakes;
use crate::player::Player;
use crate::settings::Settings;
use crate::visuals::{make_campfire_image, Hud, Shared};
use crate::world::{Collider, Resource, ResourceKind, WORLD_HALF};
use crate::GameState;

pub(crate) const HEAT_RADIUS: f32 = 185.0;
const LIFETIME: f32 = 120.0;
const LARGE_LIFETIME: f32 = LIFETIME * 2.;
pub(crate) fn flame_layers(big: bool) -> [(f32, u32); 3] {
    FLAME_LAYERS.map(|(radius, color)| (if big { radius * 1.2 } else { radius }, color))
}
const FIRE_RADIUS: f32 = 24.0;
const WORKBENCH_RADIUS: f32 = 30.0;
const WORKBENCH_SPRITE_SIZE: f32 = 88.0;
pub(crate) const WORKBENCH_REACH: f32 = 125.0;

const SPRITE_SIZE: f32 = 76.0;
pub(crate) const FLAME_LAYERS: [(f32, u32); 3] =
    [(24.0, 0xC9C656), (17.0, 0xFFD14C), (10.0, 0xEE922F)];
const FLAME_RADIUS: f32 = FLAME_LAYERS[0].0 * SPRITE_SIZE / 96.0;

#[derive(Component)]
pub(crate) struct Campfire(Timer, pub(crate) bool);

#[derive(Component)]
pub(crate) struct Workbench;

impl Workbench {
    pub(crate) fn spawn(commands: &mut Commands, pos: Vec2, image: Handle<Image>) {
        commands.spawn((
            Self,
            Collider {
                radius: WORKBENCH_RADIUS,
            },
            Sprite {
                image,
                custom_size: Some(Vec2::splat(WORKBENCH_SPRITE_SIZE)),
                ..default()
            },
            Transform::from_translation(pos.extend(12.0)),
        ));
    }
}

impl Campfire {
    pub(crate) fn lit() -> Self {
        Self(Timer::from_seconds(LIFETIME, TimerMode::Once), false)
    }

    pub(crate) fn remaining(&self) -> f32 {
        self.0.remaining_secs()
    }
    pub(crate) fn radius(&self) -> f32 {
        HEAT_RADIUS * self.scale()
    }
    fn scale(&self) -> f32 {
        if self.1 {
            1.5
        } else {
            1.
        }
    }
    pub(crate) fn refuel(&mut self, inv: &mut Inventory) -> &'static str {
        let max = self.0.duration().as_secs_f32();
        if self.remaining() > max - 30. {
            return "Fire has enough fuel";
        }
        if !inv.take(ResourceKind::Tree.into(), 5) {
            return "Need 5 wood";
        }
        self.0.set_elapsed(
            self.0
                .elapsed()
                .saturating_sub(std::time::Duration::from_secs(30)),
        );
        "Added 30s"
    }
    pub(crate) fn warms(&self, center: Vec2, point: Vec2) -> bool {
        !self.0.is_finished() && center.distance_squared(point) <= self.radius().powi(2)
    }

    pub(crate) fn burns(&self, center: Vec2, point: Vec2) -> bool {
        !self.0.is_finished()
            && center.distance_squared(point) <= (FLAME_RADIUS * self.scale()).powi(2)
    }
}

#[derive(Component)]
pub(crate) struct FlameLayer {
    radius: f32,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct CampfireGlow;

#[derive(Component)]
pub(crate) struct PlacementPreview;

impl PlacementPreview {
    pub(crate) fn begin(commands: &mut Commands) {
        commands.spawn((
            Self,
            DespawnOnExit(GameState::Playing),
            Sprite::default(),
            Visibility::Hidden,
            Pickable::IGNORE,
        ));
    }
}

#[derive(Resource)]
pub(crate) struct CampfireAssets {
    logs: Handle<Image>,
    large_logs: Handle<Image>,

    light: Handle<ColorMaterial>,
    flames: [Handle<ColorMaterial>; 3],
}

pub(crate) fn setup_campfire(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let flame_material = |(_, hex): (f32, u32)| {
        materials.add(Color::srgb_u8(
            (hex >> 16) as u8,
            (hex >> 8) as u8,
            hex as u8,
        ))
    };
    commands.insert_resource(CampfireAssets {
        large_logs: images.add(make_campfire_image(false, true)),

        flames: FLAME_LAYERS.map(flame_material),
        logs: images.add(make_campfire_image(false, false)),
        light: materials.add(Color::srgba(1.0, 0.76, 0.27, 0.055)),
    });
}

pub(crate) fn place_structure(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    player: Single<&Transform, (With<Player>, Without<PlacementPreview>)>,
    mut inventory: ResMut<Inventory>,
    mut selected: ResMut<SelectedSlot>,
    drag: Res<DragState>,
    crafting: Res<Crafting>,
    settings: Res<Settings>,
    lakes: Res<Lakes>,
    (buildings, mobs): (
        Query<&crate::shelter::Building>,
        Query<&Transform, (With<crate::creatures::Creature>, Without<PlacementPreview>)>,
    ),
    resources: Query<(&Transform, &Collider, &Resource), Without<PlacementPreview>>,
    structures: Query<
        (&Transform, Option<&Campfire>),
        (
            Or<(
                With<Campfire>,
                With<Workbench>,
                With<crate::shelter::Building>,
            )>,
            Without<PlacementPreview>,
        ),
    >,
    preview: Option<
        Single<(Entity, &mut Transform, &mut Sprite, &mut Visibility), With<PlacementPreview>>,
    >,
    (shared, assets, hud): (Res<Shared>, Res<CampfireAssets>, Res<Hud>),
    mut notice: ResMut<Notice>,
) {
    let Some(preview) = preview else { return };
    let (entity, mut transform, mut sprite, mut visibility) = preview.into_inner();
    if buildings
        .iter()
        .any(|b| b.kind == ItemKind::Chest && b.open)
    {
        *visibility = Visibility::Hidden;
        return;
    }
    let Some(kind) = selected.item(&inventory).filter(|kind| kind.is_placeable()) else {
        commands.entity(entity).despawn();
        return;
    };
    if mouse.just_pressed(MouseButton::Right) {
        selected.finish_placement(&inventory);
        commands.entity(entity).despawn();
        return;
    }
    if drag.from.is_some() {
        *visibility = Visibility::Hidden;
        return;
    }
    let origin = player.translation.truncate();
    let forward = (player.rotation * Vec3::X).truncate();
    let pos = crate::shelter::snap(origin, forward);

    let (radius, size) = if kind == ItemKind::Workbench {
        (WORKBENCH_RADIUS, WORKBENCH_SPRITE_SIZE)
    } else {
        match kind {
            ItemKind::LargeFire => (36., 114.),
            ItemKind::Campfire => (FIRE_RADIUS, SPRITE_SIZE),
            _ => (32., 64.),
        }
    };
    let blocked = pos.distance(origin) < radius + crate::player::PLAYER_R
        || mobs.iter().any(|m| {
            pos.distance(m.translation.truncate()) < radius + crate::creatures::CREATURE_RADIUS
        })
        || pos.abs().max_element() > WORLD_HALF - radius
        || lakes.contains_with_margin(pos, radius)
        || structures.iter().any(|(tf, bench)| {
            let other_radius = bench.map_or(32., |f| FIRE_RADIUS * f.scale());
            pos.distance(tf.translation.truncate()) < (radius + other_radius).min(64.)
        })
        || resources.iter().any(|(transform, collider, resource)| {
            let other_radius = if resource.kind == ResourceKind::Tree {
                collider.radius * 2.5
            } else {
                collider.radius
            };
            pos.distance(transform.translation.truncate()) < radius + other_radius
        });
    transform.translation = pos.extend(18.0);
    sprite.image = icon_for(&hud, kind);
    sprite.custom_size = Some(Vec2::splat(size));
    sprite.color = if blocked {
        Color::srgba(1.0, 0.35, 0.31, 0.35)
    } else {
        Color::srgba(0.72, 1.0, 0.95, 0.35)
    };
    *visibility = Visibility::Visible;
    if !mouse.just_pressed(MouseButton::Left)
        || cursor_over_hotbar(&window, &inventory)
        || crafting.blocks_attack(&window, &inventory, &settings)
    {
        return;
    }
    if blocked {
        notice.show("Choose a clear spot to build");
        return;
    }
    selected.take_placement(&mut inventory);
    commands.entity(entity).despawn();
    if kind == ItemKind::Workbench {
        Workbench::spawn(&mut commands, pos, hud.workbench.clone());
        return;
    }
    match kind {
        ItemKind::Campfire => spawn_fire(&mut commands, pos, &shared, &assets),
        ItemKind::LargeFire => {
            spawn_lit(&mut commands, pos, &shared, &assets, true, LARGE_LIFETIME)
        }
        _ => crate::shelter::Building::new(kind).spawn(&mut commands, pos, &hud),
    }
}

pub(crate) fn spawn_fire(
    commands: &mut Commands,
    pos: Vec2,
    shared: &Shared,
    assets: &CampfireAssets,
) {
    spawn_lit(commands, pos, shared, assets, false, LIFETIME)
}
pub(crate) fn spawn_lit(
    commands: &mut Commands,
    pos: Vec2,
    shared: &Shared,
    assets: &CampfireAssets,
    big: bool,
    remaining: f32,
) {
    let max: f32 = if big { LARGE_LIFETIME } else { LIFETIME };
    let mut fire = Campfire::lit();
    fire.1 = big;
    fire.0.set_duration(std::time::Duration::from_secs_f32(max));
    fire.0.set_elapsed(std::time::Duration::from_secs_f32(
        max - remaining.clamp(0., max),
    ));
    let scale = fire.scale();
    commands
        .spawn((
            fire,
            Transform::from_translation(pos.extend(8.0)).with_scale(Vec3::new(scale, scale, 1.)),
            Visibility::default(),
        ))
        .with_children(|fire| {
            fire.spawn((
                CampfireGlow,
                Mesh2d(shared.circle.clone()),
                MeshMaterial2d(assets.light.clone()),
                Transform::from_xyz(0.0, 0.0, -14.0).with_scale(Vec3::splat(HEAT_RADIUS)),
            ));
            fire.spawn((
                Sprite {
                    image: if big {
                        assets.large_logs.clone()
                    } else {
                        assets.logs.clone()
                    },
                    custom_size: Some(Vec2::splat(SPRITE_SIZE)),
                    ..default()
                },
                Transform::default(),
            ));
            for (index, (radius, _)) in flame_layers(big).into_iter().enumerate() {
                let radius = radius * SPRITE_SIZE / 96.0;
                fire.spawn((
                    FlameLayer {
                        radius,
                        phase: index as f32 * 0.55,
                    },
                    Mesh2d(shared.circle.clone()),
                    MeshMaterial2d(assets.flames[index].clone()),
                    Transform::from_xyz(0.0, 0.0, 0.001 + index as f32 * 0.001)
                        .with_scale(Vec3::splat(radius)),
                ));
            }
        });
}

pub(crate) fn update_campfires(
    mut commands: Commands,
    time: Res<Time>,
    mut fires: Query<(Entity, &mut Campfire)>,
    mut flames: Query<(&FlameLayer, &mut Transform), Without<CampfireGlow>>,
    mut lights: Query<&mut Transform, With<CampfireGlow>>,
) {
    for (entity, mut fire) in &mut fires {
        if fire.0.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
        }
    }
    let elapsed = time.elapsed_secs();
    for (layer, mut transform) in &mut flames {
        let pulse = 1.0 + 0.12 * (elapsed * 2.65 + layer.phase).sin();
        transform.scale = Vec3::splat(layer.radius * pulse);
    }
    for mut light in &mut lights {
        let pulse = 1.0 + 0.015 * (elapsed * 1.75).sin();
        light.scale = Vec3::splat(HEAT_RADIUS * pulse);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn large_fire_outlasts_normal_fire_by_two_minutes() {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        world.init_resource::<Assets<Font>>();
        world
            .run_system_cached(crate::visuals::setup_shared)
            .unwrap();
        world.run_system_cached(setup_campfire).unwrap();
        world
            .run_system_cached(
                |mut commands: Commands, shared: Res<Shared>, assets: Res<CampfireAssets>| {
                    spawn_fire(&mut commands, Vec2::ZERO, &shared, &assets);
                    spawn_lit(
                        &mut commands,
                        Vec2::X * 300.,
                        &shared,
                        &assets,
                        true,
                        LARGE_LIFETIME,
                    );
                },
            )
            .unwrap();
        for (dt, count) in [(119, 2), (1, 1), (119, 1), (1, 0)] {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs(dt));
            world.run_system_cached(update_campfires).unwrap();
            let mut fires = world.query::<&Campfire>();
            assert_eq!(fires.iter(&world).count(), count);
            if count == 1 {
                assert!(fires.single(&world).unwrap().1);
            }
        }
    }

    #[test]
    fn fire_warms_inside_the_light_and_despawns_at_two_minutes() {
        let mut world = World::new();
        world.insert_resource(Time::<()>::default());
        let entity = world.spawn(Campfire::lit()).id();
        let fire = world.get::<Campfire>(entity).unwrap();
        assert!(fire.burns(Vec2::ZERO, Vec2::ZERO));
        assert!(!fire.burns(Vec2::ZERO, Vec2::X * (FLAME_RADIUS + 1.0)));
        assert!(fire.warms(Vec2::ZERO, Vec2::X * HEAT_RADIUS));
        assert!(!fire.warms(Vec2::ZERO, Vec2::X * (HEAT_RADIUS + 1.0)));

        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(119));
        world.run_system_cached(update_campfires).unwrap();
        assert!(world.get::<Campfire>(entity).is_some());
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        world.run_system_cached(update_campfires).unwrap();
        assert!(world.get_entity(entity).is_err());
    }
}
