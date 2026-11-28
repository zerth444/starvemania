use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::hud::{HOTBAR_WIDTH, STATS_TOP, STATS_TOTAL_WIDTH};
use crate::lakes::Lakes;
use crate::player::Player;
use crate::visuals::{rgb, sd_poly, Canvas};
use crate::world::{Resource, ResourceKind, WORLD_HALF};
use crate::GameState;

const MAP_PIXELS: usize = 224;
const MAP_WIDTH: f32 = 164.0;
const SCREEN_MARGIN: f32 = 16.0;

#[derive(Component)]
pub(crate) struct Minimap;

#[derive(Component)]
pub(crate) struct MinimapPlayer;

fn map_position(world: Vec2) -> Vec2 {
    Vec2::new(world.x, -world.y) / (WORLD_HALF * 2.0) + Vec2::splat(0.5)
}

fn map_image(lakes: &Lakes, resources: &Query<(&Resource, &Transform)>) -> Image {
    let size = MAP_PIXELS as f32;
    let mut canvas = Canvas::new(MAP_PIXELS);
    canvas.paint(rgb(0x416543, 1.0), |_| -1.0);

    for lake in &lakes.0 {
        for (scale, color) in [(1.0, 0x609FA5), (0.88, 0x477F94)] {
            canvas.paint(rgb(color, 1.0), |pixel| {
                let uv = pixel / size - Vec2::splat(0.5);
                let world = Vec2::new(uv.x, -uv.y) * (WORLD_HALF * 2.0);
                let offset = (world - lake.center) / scale;
                if offset.abs().cmple(lake.size * 2.0).all() && lake.contains(lake.center + offset)
                {
                    -1.0
                } else {
                    1.0
                }
            });
        }
    }
    for (resource, transform) in resources.iter() {
        let center = map_position(transform.translation.truncate()) * size;
        match resource.kind {
            ResourceKind::Tree => {
                canvas.paint(rgb(0x224A31, 1.0), |p| {
                    (p - center).abs().max_element() - 2.15
                });
                canvas.paint(rgb(0x56845A, 1.0), |p| {
                    (p - center + Vec2::splat(0.25)).abs().max_element() - 1.45
                });
            }
            ResourceKind::Rock | ResourceKind::Gold => {
                let center_color = if resource.kind == ResourceKind::Gold {
                    0xE8B848
                } else {
                    0xC2CBC6
                };
                canvas.paint(rgb(0x879798, 1.0), |p| sd_poly(p, center, 6, 2.15, 0.12));
                canvas.paint(rgb(center_color, 1.0), |p| {
                    sd_poly(p, center - Vec2::splat(0.3), 6, 1.4, 0.12)
                });
            }
            ResourceKind::Berry => {
                canvas.paint(rgb(0x234A36, 1.0), |p| p.distance(center) - 2.25);
                for offset in [Vec2::new(-0.7, 0.3), Vec2::new(0.65, -0.5)] {
                    canvas.paint(rgb(0xB981A0, 1.0), |p| p.distance(center + offset) - 0.85);
                }
            }
        }
    }
    canvas.into_image()
}

pub(crate) fn setup_minimap(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    lakes: Res<Lakes>,
    resources: Query<(&Resource, &Transform)>,
) {
    let image = images.add(map_image(&lakes, &resources));
    commands
        .spawn((
            Minimap,
            Node {
                position_type: PositionType::Absolute,
                left: px(SCREEN_MARGIN),
                bottom: px(SCREEN_MARGIN),
                width: px(MAP_WIDTH),
                aspect_ratio: Some(1.0),
                ..default()
            },
            ImageNode::new(image),
            GlobalZIndex(5),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|map| {
            map.spawn((
                MinimapPlayer,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(8),
                    height: px(8),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                UiTransform::from_translation(Val2::new(px(-4), px(-4))),
                BackgroundColor(Color::srgb(1.0, 0.74, 0.27)),
                Pickable::IGNORE,
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lakes::generate_lakes;
    use crate::world::Rng;

    #[test]
    fn map_tracks_player_without_covering_the_hotbar_in_a_narrow_window() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.insert_resource(Lakes(generate_lakes(&mut Rng(crate::WORLD_SEED))));
        world.insert_resource(State::new(GameState::MainMenu));
        world.spawn((Window::default(), PrimaryWindow));
        world.spawn((
            Player,
            Transform::from_xyz(WORLD_HALF * 0.5, WORLD_HALF * 0.5, 0.0),
        ));
        world.run_system_cached(setup_minimap).unwrap();
        world.run_system_cached(update_minimap).unwrap();
        let mut panel = world.query_filtered::<(&Node, &Visibility), With<Minimap>>();
        assert_eq!(*panel.single(&world).unwrap().1, Visibility::Hidden);

        world.insert_resource(State::new(GameState::Playing));
        world.run_system_cached(update_minimap).unwrap();
        assert_eq!(*panel.single(&world).unwrap().1, Visibility::Inherited);
        let marker = world
            .query_filtered::<&Node, With<MinimapPlayer>>()
            .single(&world)
            .unwrap();
        assert_eq!((marker.left, marker.top), (percent(75.0), percent(25.0)));

        world
            .query::<&mut Window>()
            .single_mut(&mut world)
            .unwrap()
            .resolution
            .set(800.0, 600.0);
        world.run_system_cached(update_minimap).unwrap();
        assert_eq!(panel.single(&world).unwrap().0.bottom, px(STATS_TOP + 12.0));
    }
}

pub(crate) fn update_minimap(
    state: Res<State<GameState>>,
    window: Single<&Window, With<PrimaryWindow>>,
    player: Single<&Transform, With<Player>>,
    panel: Single<(&mut Node, &mut Visibility), With<Minimap>>,
    marker: Single<&mut Node, (With<MinimapPlayer>, Without<Minimap>)>,
) {
    let (mut panel, mut visibility) = panel.into_inner();
    if *state.get() != GameState::Playing {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);

    let hotbar_left = (window.width() - HOTBAR_WIDTH.max(STATS_TOTAL_WIDTH)) * 0.5;
    let compact = hotbar_left < MAP_WIDTH + SCREEN_MARGIN * 1.5;
    let width = px(if compact { 144.0 } else { MAP_WIDTH });
    let bottom = px(if compact {
        STATS_TOP + 12.0
    } else {
        SCREEN_MARGIN
    });
    if panel.width != width || panel.bottom != bottom {
        panel.width = width;
        panel.bottom = bottom;
    }

    let position = map_position(player.translation.truncate()).clamp(Vec2::ZERO, Vec2::ONE);
    let mut marker = marker.into_inner();
    let (left, top) = (percent(position.x * 100.0), percent(position.y * 100.0));
    if marker.left != left || marker.top != top {
        marker.left = left;
        marker.top = top;
    }
}
