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
const FIRE_RADIUS: f32 = 24.0;
const WORKBENCH_RADIUS: f32 = 30.0;
const WORKBENCH_SPRITE_SIZE: f32 = 88.0;
pub(crate) const WORKBENCH_REACH: f32 = 125.0;
const PLACEMENT_DISTANCE: f32 = 76.0;
const SPRITE_SIZE: f32 = 76.0;
pub(crate) const FLAME_LAYERS: [(f32, u32); 3] =
    [(24.0, 0xC9C656), (17.0, 0xFFD14C), (10.0, 0xEE922F)];
const FLAME_RADIUS: f32 = FLAME_LAYERS[0].0 * SPRITE_SIZE / 96.0;

#[derive(Component)]
pub(crate) struct Campfire(Timer);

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
        Self(Timer::from_seconds(LIFETIME, TimerMode::Once))
    }

    pub(crate) fn warms(&self, center: Vec2, point: Vec2) -> bool {
        !self.0.is_finished() && center.distance_squared(point) <= HEAT_RADIUS * HEAT_RADIUS
    }

    pub(crate) fn burns(&self, center: Vec2, point: Vec2) -> bool {
        !self.0.is_finished() && center.distance_squared(point) <= FLAME_RADIUS * FLAME_RADIUS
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
    light: Handle<ColorMaterial>,
    flames: [Handle<ColorMaterial>; 3],
}

pub(crate) fn setup_campfire(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.insert_resource(CampfireAssets {
        logs: images.add(make_campfire_image(false)),
        light: materials.add(Color::srgba(1.0, 0.76, 0.27, 0.055)),
        flames: FLAME_LAYERS.map(|(_, hex)| {
            materials.add(Color::srgb_u8(
                (hex >> 16) as u8,
                (hex >> 8) as u8,
                hex as u8,
            ))
        }),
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
    resources: Query<(&Transform, &Collider, &Resource), Without<PlacementPreview>>,
    structures: Query<
        (&Transform, Has<Workbench>),
        (
            Or<(With<Campfire>, With<Workbench>)>,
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
    let pos = origin + forward * PLACEMENT_DISTANCE;
    let (radius, size) = if kind == ItemKind::Workbench {
        (WORKBENCH_RADIUS, WORKBENCH_SPRITE_SIZE)
    } else {
        (FIRE_RADIUS, SPRITE_SIZE)
    };
    let blocked = pos.abs().max_element() > WORLD_HALF - radius
        || lakes.contains_with_margin(pos, radius)
        || structures.iter().any(|(tf, bench)| {
            let other_radius = if bench { WORKBENCH_RADIUS } else { FIRE_RADIUS };
            pos.distance(tf.translation.truncate()) < radius + other_radius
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
    spawn_fire(&mut commands, pos, &shared, &assets);
}

pub(crate) fn spawn_fire(
    commands: &mut Commands,
    pos: Vec2,
    shared: &Shared,
    assets: &CampfireAssets,
) {
    commands
        .spawn((
            Campfire::lit(),
            Transform::from_translation(pos.extend(8.0)),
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
                    image: assets.logs.clone(),
                    custom_size: Some(Vec2::splat(SPRITE_SIZE)),
                    ..default()
                },
                Transform::default(),
            ));
            for (index, (radius, _)) in FLAME_LAYERS.into_iter().enumerate() {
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
