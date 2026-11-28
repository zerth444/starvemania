use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::VisualBox;
use bevy::window::PrimaryWindow;

use crate::hud::{HOTBAR_WIDTH, STATS_TOP, STATS_TOTAL_WIDTH};
use crate::lakes::Lakes;
use crate::player::Player;
use crate::visuals::{rgb, sd_capsule, sd_poly, sd_round_box, sd_triangle, Canvas};
use crate::world::{Resource, ResourceKind, WORLD_HALF};
use crate::GameState;

const MAP_PIXELS: usize = 336;
const ICON_SCALE: f32 = 1.95;
const MAP_WIDTH: f32 = 224.0;
const COMPACT_MAP_WIDTH: f32 = 184.0;
const SCREEN_MARGIN: f32 = 16.0;
const PLAYER_MARKER_SIZE: f32 = 24.0;

#[derive(Component)]
pub(crate) struct Minimap;

#[derive(Component)]
pub(crate) struct MinimapPlayer;

fn map_position(world: Vec2) -> Vec2 {
    Vec2::new(world.x, -world.y) / (WORLD_HALF * 2.0) + Vec2::splat(0.5)
}

fn stamp(canvas: &mut Canvas, center: Vec2, color: u32, shape: impl Fn(Vec2) -> f32) {
    let margin = Vec2::splat(8.0 * ICON_SCALE);
    canvas.paint_region(center - margin, center + margin, rgb(color, 1.0), |p| {
        shape((p - center) / ICON_SCALE) * ICON_SCALE
    });
}

fn draw_resource(canvas: &mut Canvas, center: Vec2, kind: ResourceKind) {
    match kind {
        ResourceKind::Tree => {
            stamp(canvas, center, 0x784624, |p| {
                sd_round_box(p - Vec2::new(0.0, 2.6), Vec2::new(1.4, 2.0), 0.6)
            });
            stamp(canvas, center, 0x173F32, |p| {
                sd_round_box(p + Vec2::Y, Vec2::new(3.9, 3.05), 1.65)
            });
            stamp(canvas, center, 0x398655, |p| {
                sd_round_box(p + Vec2::Y, Vec2::new(3.1, 2.23), 1.25)
            });
            stamp(canvas, center, 0x9CC674, |p| {
                sd_round_box(p + Vec2::new(0.4, 1.65), Vec2::new(2.15, 1.3), 0.75)
            });
        }
        ResourceKind::Rock => {
            stamp(canvas, center, 0x364954, |p| {
                sd_poly(p, Vec2::ZERO, 6, 4.1, 0.26)
            });
            stamp(canvas, center, 0x97ACB9, |p| {
                sd_poly(p, Vec2::ZERO, 6, 3.35, 0.26)
            });
            stamp(canvas, center, 0xE5EDF3, |p| {
                sd_poly(p, Vec2::new(-0.7, -0.6), 5, 2.0, 0.10)
            });
        }
        ResourceKind::Gold => {
            stamp(canvas, center, 0x654F28, |p| {
                sd_poly(p, Vec2::ZERO, 5, 4.3, 0.32)
            });
            stamp(canvas, center, 0xD8A034, |p| {
                sd_poly(p, Vec2::ZERO, 5, 3.55, 0.32)
            });
            stamp(canvas, center, 0xFFDF76, |p| {
                sd_triangle(
                    p,
                    Vec2::new(-1.8, 0.2),
                    Vec2::new(0.9, -2.0),
                    Vec2::new(2.0, 1.0),
                )
            });
        }
        ResourceKind::Berry => {
            let leaves = |p: Vec2| {
                (p - Vec2::new(-2.0, 1.0))
                    .length()
                    .min((p - Vec2::new(2.0, 1.0)).length())
                    .min((p + Vec2::Y * 1.65).length())
                    - 2.45
            };
            stamp(canvas, center, 0x214B38, |p| leaves(p) - 0.65);
            stamp(canvas, center, 0x69A55F, leaves);
            for offset in [
                Vec2::new(-1.45, 0.5),
                Vec2::new(0.1, -1.25),
                Vec2::new(1.5, 0.75),
            ] {
                stamp(canvas, center, 0x652F70, |p| p.distance(offset) - 1.45);
                stamp(canvas, center, 0xED83BA, |p| {
                    p.distance(offset - Vec2::splat(0.2)) - 0.89
                });
            }
        }
    }
}

fn map_image(lakes: &Lakes, resources: &Query<(&Resource, &Transform)>) -> Image {
    let size = MAP_PIXELS as f32;
    let mut canvas = Canvas::new(MAP_PIXELS);
    canvas.paint(rgb(0x49684B, 1.0), |_| -1.0);

    for lake in &lakes.0 {
        for (scale, color) in [(1.09, 0x2B5755), (1.0, 0x88CCD1), (0.87, 0x428DA8)] {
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
        let center = map_position(lake.center) * size;
        for offset in [Vec2::new(-2.4, -2.0), Vec2::new(2.5, 2.0)] {
            stamp(&mut canvas, center, 0x9ACDD5, |p| {
                let p = p - offset;
                sd_capsule(p, Vec2::new(-3.4, 0.3), Vec2::new(-0.5, -0.45), 0.46).min(sd_capsule(
                    p,
                    Vec2::new(-0.5, -0.45),
                    Vec2::new(3.1, 0.15),
                    0.46,
                ))
            });
        }
    }
    for (resource, transform) in resources.iter() {
        let center = map_position(transform.translation.truncate()) * size;
        draw_resource(&mut canvas, center, resource.kind);
    }
    canvas.into_image()
}

fn player_marker_image() -> Image {
    let mut canvas = Canvas::new(48);
    let center = Vec2::splat(24.0);
    let body = |p| sd_round_box(p - center, Vec2::new(13.0, 10.0), 5.0);
    canvas.paint(rgb(0x163744, 1.0), |p| body(p) - 2.7);
    canvas.paint(rgb(0xD6F3F8, 1.0), body);
    for side in [-1.0, 1.0] {
        let hand = center + Vec2::new(side * 18.0, 3.0);
        canvas.paint(rgb(0x163744, 1.0), |p| p.distance(hand) - 4.8);
        canvas.paint(rgb(0xBFE6EF, 1.0), |p| p.distance(hand) - 2.9);
        let eye = center + Vec2::new(side * 5.0, 1.4);
        canvas.paint(rgb(0x182B37, 1.0), |p| p.distance(eye) - 3.15);
        canvas.paint(rgb(0xFFFFFF, 1.0), |p| {
            p.distance(eye - Vec2::splat(0.95)) - 1.05
        });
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
    let player_marker = images.add(player_marker_image());
    commands
        .spawn((
            Minimap,
            Node {
                position_type: PositionType::Absolute,
                left: px(SCREEN_MARGIN),
                bottom: px(SCREEN_MARGIN),
                width: px(MAP_WIDTH),
                aspect_ratio: Some(1.0),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            ImageNode {
                color: Color::srgba(1.0, 1.0, 1.0, 0.86),
                visual_box: VisualBox::PaddingBox,
                ..ImageNode::new(image)
            },
            BorderColor::all(Color::srgba(0.37, 0.64, 0.66, 0.75)),
            GlobalZIndex(5),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|map| {
            map.spawn((
                MinimapPlayer,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(PLAYER_MARKER_SIZE),
                    height: px(PLAYER_MARKER_SIZE),
                    ..default()
                },
                UiTransform::from_translation(Val2::new(
                    px(-PLAYER_MARKER_SIZE * 0.5),
                    px(-PLAYER_MARKER_SIZE * 0.5),
                )),
                ImageNode::new(player_marker),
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
    let width = px(if compact {
        COMPACT_MAP_WIDTH
    } else {
        MAP_WIDTH
    });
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
