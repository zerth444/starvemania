use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::VisualBox;
use bevy::window::PrimaryWindow;

use crate::daylight::{ambient_tint, WorldClock};
use crate::hud::{hotbar_width, STATS_TOP, STATS_TOTAL_WIDTH};
use crate::inventory::Inventory;
use crate::lakes::Lakes;
use crate::player::Player;
use crate::visuals::{rgb, sd_poly, sd_round_box, sd_triangle, Canvas};
use crate::world::{Resource, ResourceKind, WORLD_HALF};
use crate::GameState;

const MAP_WIDTH: f32 = 224.0;
const COMPACT_WIDTH: f32 = 184.0;
const MIN_VISIBLE_WIDTH: f32 = 96.0;
const SCREEN_MARGIN: f32 = 16.0;
const FRAME_WIDTH: f32 = 2.0;
const PLAYER_MARKER_SIZE: f32 = 24.0;
// Two texels per screen pixel at full size, excluding the frame.
const MAP_PIXELS: usize = 2 * (MAP_WIDTH - 2.0 * FRAME_WIDTH) as usize;
const ICON_SCALE: f32 = 2.55;
// The playfield is darker than a paper atlas: match its muted green family.
const LAND: u32 = 0x49684B;
const WOODLAND: u32 = 0x3B5D42;
const CANOPY: u32 = 0x30543C;
const MAP_OPACITY: f32 = 0.90;
const FRAME_COLOR: Color = Color::srgba(0.31, 0.52, 0.48, 0.96);
const SHOAL: u32 = 0x63ADAE;
const WATER: u32 = 0x245E78;

#[derive(Component)]
pub(crate) struct Minimap;

#[derive(Component)]
pub(crate) struct MinimapPlayer;

#[derive(Component)]
pub(crate) struct MinimapShade;

fn map_position(world: Vec2) -> Vec2 {
    Vec2::new(world.x, -world.y) / (WORLD_HALF * 2.0) + Vec2::splat(0.5)
}

fn map_box(view: Vec2, slots: usize) -> (f32, f32) {
    // Keep the illustrated map readable: move above the bars before shrinking further.
    let side = (view.x - hotbar_width(slots).max(STATS_TOTAL_WIDTH)) * 0.5 - SCREEN_MARGIN - 8.0;
    let (preferred, bottom) = if side >= COMPACT_WIDTH {
        (MAP_WIDTH.min(side), SCREEN_MARGIN)
    } else {
        (COMPACT_WIDTH, STATS_TOP + 12.0)
    };
    let available = (view.y - bottom - 120.0).min(view.x - 2.0 * SCREEN_MARGIN);
    (preferred.min(available).max(0.0), bottom)
}

fn stamp(canvas: &mut Canvas, center: Vec2, color: u32, shape: impl Fn(Vec2) -> f32) {
    let margin = Vec2::splat(5.5 * ICON_SCALE);
    canvas.paint_region(center - margin, center + margin, rgb(color, 1.0), |p| {
        shape((p - center) / ICON_SCALE) * ICON_SCALE
    });
}

fn draw_resource(canvas: &mut Canvas, center: Vec2, kind: ResourceKind) {
    match kind {
        ResourceKind::Tree => {
            // The map looks straight down: show only the crown.
            stamp(canvas, center, 0x214C3A, |p| {
                sd_round_box(p, Vec2::new(3.2, 2.85), 1.35)
            });
            stamp(canvas, center, 0x5E8B5C, |p| {
                sd_round_box(p + Vec2::new(0.3, 0.30), Vec2::new(2.4, 1.97), 0.9)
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
            stamp(canvas, center, 0xE2A535, |p| {
                sd_poly(p, Vec2::ZERO, 5, 3.55, 0.32)
            });
            stamp(canvas, center, 0xFFE78A, |p| {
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
                stamp(canvas, center, 0xFF8FBB, |p| {
                    p.distance(offset - Vec2::splat(0.2)) - 0.98
                });
            }
        }
    }
}

fn paint_woodland(canvas: &mut Canvas, trees: impl Iterator<Item = Vec2>) {
    // Smooth the actual broadleaf tree positions into a cover field. Isolated
    // trees register as symbols only; a grove needs contributions from neighbors.
    let mut density = vec![0.0; MAP_PIXELS * MAP_PIXELS];
    let radius = 44.0;
    for center in trees {
        let lo = (center - Vec2::splat(radius)).max(Vec2::ZERO).as_uvec2();
        let hi = (center + Vec2::splat(radius))
            .ceil()
            .min(Vec2::splat(MAP_PIXELS as f32))
            .as_uvec2();
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let cover = (1.0 - p.distance_squared(center) / (radius * radius)).max(0.0);
                density[y as usize * MAP_PIXELS + x as usize] += cover * cover;
            }
        }
    }
    for (threshold, color) in [(1.08, WOODLAND), (1.76, CANOPY)] {
        canvas.paint(rgb(color, 1.0), |p| {
            let cover = density[p.y as usize * MAP_PIXELS + p.x as usize];
            (threshold - cover) * 15.0
        });
    }
}

fn map_image(lakes: &Lakes, resources: &Query<(&Resource, &Transform)>) -> Image {
    let size = MAP_PIXELS as f32;
    let world_span = WORLD_HALF * 2.0;
    let mut canvas = Canvas::new(MAP_PIXELS);
    canvas.paint(rgb(LAND, 1.0), |_| -1.0);
    paint_woodland(
        &mut canvas,
        resources
            .iter()
            .filter(|(resource, _)| resource.kind == ResourceKind::Tree)
            .map(|(_, transform)| map_position(transform.translation.truncate()) * size),
    );

    for lake in &lakes.0 {
        let center = map_position(lake.center) * size;
        for (scale, color) in [
            // The light edge follows the real shoreline. Inset fills describe
            // the lake, not additional wave marks or simulated depth data.
            (1.065, 0x476A5A),
            (1.0, 0xC4E1D2),
            (0.91, SHOAL),
            (0.63, WATER),
        ] {
            let extent = lake.size * (2.0 * scale * size / world_span) + Vec2::ONE;
            canvas.paint_region(center - extent, center + extent, rgb(color, 1.0), |pixel| {
                let offset = (pixel - center) * (world_span / size / scale);
                let world = lake.center + Vec2::new(offset.x, -offset.y);
                if lake.contains(world) {
                    -1.0
                } else {
                    1.0
                }
            });
        }
    }
    // Draw landmarks last so they don't disappear beneath clustered tree marks.
    for layer in [
        ResourceKind::Tree,
        ResourceKind::Rock,
        ResourceKind::Berry,
        ResourceKind::Gold,
    ] {
        for (resource, transform) in resources
            .iter()
            .filter(|(resource, _)| resource.kind == layer)
        {
            let center = map_position(transform.translation.truncate()) * size;
            draw_resource(&mut canvas, center, resource.kind);
        }
    }
    canvas.into_image()
}

fn player_marker_image() -> Image {
    let mut canvas = Canvas::new(48);
    let center = Vec2::splat(24.0);
    let body = |p| sd_round_box(p - center, Vec2::new(14.5, 11.0), 5.5);
    canvas.paint(rgb(0x173843, 1.0), |p| body(p) - 2.7);
    canvas.paint(rgb(0xD6F3F8, 1.0), body);
    for side in [-1.0, 1.0] {
        let eye = center + Vec2::new(side * 5.5, 1.6);
        canvas.paint(rgb(0x182B37, 1.0), |p| p.distance(eye) - 3.45);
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
                height: px(MAP_WIDTH),
                border: UiRect::all(px(FRAME_WIDTH)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            ImageNode {
                color: Color::srgba(1.0, 1.0, 1.0, MAP_OPACITY),
                visual_box: VisualBox::PaddingBox,
                ..ImageNode::new(image)
            },
            BorderColor::all(FRAME_COLOR),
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
            // Above both art and face, but inside the border.
            map.spawn((
                MinimapShade,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px(0),
                    bottom: px(0),
                    border_radius: BorderRadius::all(px(8.0 - FRAME_WIDTH)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                ZIndex(1),
                Pickable::IGNORE,
            ));
        });
}

fn map_lighting(ambient: Color) -> (Color, Color, Color) {
    let light = ambient.to_linear();
    let frame = FRAME_COLOR.to_linear();
    // Equivalent to tinting opaque art first, then compositing at MAP_OPACITY.
    // The daylight layer still covers the face but doesn't double-tint the
    // portion of the already-dark world that shows through the terrain.
    let shade_alpha = MAP_OPACITY * light.alpha;
    let art_alpha = (MAP_OPACITY - shade_alpha) / (1.0 - shade_alpha);
    let frame_channel = |base: f32, tint: f32| base + (tint - base) * light.alpha;
    (
        Color::linear_rgba(1.0, 1.0, 1.0, art_alpha),
        Color::linear_rgba(light.red, light.green, light.blue, shade_alpha),
        Color::linear_rgba(
            frame_channel(frame.red, light.red),
            frame_channel(frame.green, light.green),
            frame_channel(frame.blue, light.blue),
            frame.alpha,
        ),
    )
}

pub(crate) fn update_minimap(
    inventory: Res<Inventory>,
    state: Res<State<GameState>>,
    clock: Res<WorldClock>,
    window: Single<&Window, With<PrimaryWindow>>,
    player: Single<&Transform, With<Player>>,
    panel: Single<(&mut Node, &mut Visibility, &mut ImageNode, &mut BorderColor), With<Minimap>>,
    marker: Single<&mut Node, (With<MinimapPlayer>, Without<Minimap>)>,
    shade: Single<&mut BackgroundColor, With<MinimapShade>>,
) {
    let (mut panel, mut visibility, mut art, mut frame) = panel.into_inner();
    let (width, bottom) = map_box(
        Vec2::new(window.width(), window.height()),
        inventory.slots.len(),
    );
    if *state.get() != GameState::Playing || width < MIN_VISIBLE_WIDTH {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);

    let (width_val, bottom_val) = (px(width), px(bottom));
    if panel.width != width_val || panel.bottom != bottom_val {
        panel.width = width_val;
        panel.height = width_val;
        panel.bottom = bottom_val;
    }
    let (art_tint, shade_tint, frame_tint) = map_lighting(ambient_tint(clock.darkness()));
    if art.color != art_tint {
        art.color = art_tint;
    }
    shade.into_inner().set_if_neq(BackgroundColor(shade_tint));
    frame.set_if_neq(BorderColor::all(frame_tint));

    let padding = PLAYER_MARKER_SIZE * 0.5 / (width - 2.0 * FRAME_WIDTH);
    let position = map_position(player.translation.truncate())
        .clamp(Vec2::splat(padding), Vec2::splat(1.0 - padding));
    let mut marker = marker.into_inner();
    let (left, top) = (percent(position.x * 100.0), percent(position.y * 100.0));
    if marker.left != left || marker.top != top {
        marker.left = left;
        marker.top = top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lakes::generate_lakes;
    use crate::world::Rng;

    #[test]
    fn layout_keeps_the_map_square_and_clear_of_the_lower_hud() {
        let slots = crate::inventory::HOTBAR_SLOTS;
        let (regular, bottom) = map_box(Vec2::new(1280.0, 720.0), slots);
        assert_eq!((regular, bottom), (MAP_WIDTH, SCREEN_MARGIN));
        let mid_width = hotbar_width(slots).max(STATS_TOTAL_WIDTH) + 2.0 * (SCREEN_MARGIN + 208.0);
        let (mid, mid_bottom) = map_box(Vec2::new(mid_width, 630.0), slots);
        assert!((COMPACT_WIDTH..MAP_WIDTH).contains(&mid));
        assert_eq!(mid_bottom, SCREEN_MARGIN);
        let (narrow, narrow_bottom) = map_box(Vec2::new(800.0, 600.0), slots);
        assert_eq!((narrow, narrow_bottom), (COMPACT_WIDTH, STATS_TOP + 12.0));
        let (short, short_bottom) = map_box(Vec2::new(640.0, 360.0), slots);
        assert!((MIN_VISIBLE_WIDTH..COMPACT_WIDTH).contains(&short));
        assert_eq!(short_bottom, narrow_bottom);
        assert!(map_box(Vec2::new(400.0, 200.0), slots).0 < MIN_VISIBLE_WIDTH);
    }

    #[test]
    fn map_tracks_player_and_lights_art_portrait_and_frame_together() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<WorldClock>();
        world.init_resource::<Inventory>();
        world.insert_resource(Lakes(generate_lakes(&mut Rng(crate::WORLD_SEED))));
        world.insert_resource(State::new(GameState::MainMenu));
        let window = world
            .spawn((
                Window {
                    resolution: bevy::window::WindowResolution::new(1280, 720),
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        let player = world
            .spawn((
                Player,
                Transform::from_xyz(WORLD_HALF * 0.5, WORLD_HALF * 0.5, 0.0),
            ))
            .id();
        world.run_system_cached(setup_minimap).unwrap();
        world.run_system_cached(update_minimap).unwrap();
        let mut panel =
            world.query_filtered::<(&Node, &Visibility, &ImageNode, &BorderColor), With<Minimap>>();
        let mut shades = world.query_filtered::<(&BackgroundColor, &ZIndex), With<MinimapShade>>();
        assert_eq!(*panel.single(&world).unwrap().1, Visibility::Hidden);

        world.insert_resource(State::new(GameState::Playing));
        world.run_system_cached(update_minimap).unwrap();
        let (node, visible, art, frame) = panel.single(&world).unwrap();
        assert_eq!(*visible, Visibility::Inherited);
        assert_eq!(
            (node.left, node.width, node.height),
            (px(SCREEN_MARGIN), px(MAP_WIDTH), px(MAP_WIDTH))
        );
        let (art_tint, shade_tint, frame_tint) = map_lighting(ambient_tint(0.0));
        assert_eq!(art.color, art_tint);
        assert_eq!(*frame, BorderColor::all(frame_tint));
        assert_eq!(shades.single(&world).unwrap().0 .0, shade_tint);
        assert!(shades.single(&world).unwrap().1 .0 > 0);
        let mut markers = world.query_filtered::<(&Node, &ImageNode), With<MinimapPlayer>>();
        let marker = markers.single(&world).unwrap().0;
        assert_eq!((marker.left, marker.top), (percent(75.0), percent(25.0)));

        world
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(800.0, 600.0);
        world.get_mut::<Transform>(player).unwrap().translation =
            Vec3::new(WORLD_HALF, WORLD_HALF, 0.0);
        let preview = WorldClock::preview_dusk().elapsed();
        let night = (0..120)
            .map(|seconds| WorldClock::from_elapsed(preview + seconds as f32))
            .find(|clock| clock.darkness() == 1.0)
            .expect("dusk leads into full night");
        world.insert_resource(night);
        world.run_system_cached(update_minimap).unwrap();
        let (node, _, art, frame) = panel.single(&world).unwrap();
        assert_eq!(node.bottom, px(STATS_TOP + 12.0));
        assert_eq!(node.width, node.height);
        let (art_tint, shade_tint, frame_tint) = map_lighting(ambient_tint(1.0));
        assert_eq!(art.color, art_tint);
        assert_eq!(*frame, BorderColor::all(frame_tint));
        assert_eq!(shades.single(&world).unwrap().0 .0, shade_tint);
        assert!(shade_tint.to_linear().alpha > 0.5);
        let (marker, icon) = markers.single(&world).unwrap();
        assert_ne!(marker.left, percent(100.0));
        assert_ne!(marker.top, percent(0.0));
        assert_eq!(icon.color, Color::WHITE);
    }

    #[test]
    fn minimap_stays_slightly_translucent_through_the_daylight_cycle() {
        let baseline = ambient_tint(0.0).to_linear();
        let mut previous = baseline.alpha;
        for i in 0..=20 {
            let ambient = ambient_tint(i as f32 / 20.0);
            let (art, shade, _) = map_lighting(ambient);
            let (art, shade, ambient) = (art.to_linear(), shade.to_linear(), ambient.to_linear());
            let alpha = shade.alpha + art.alpha * (1.0 - shade.alpha);
            assert!((alpha - MAP_OPACITY).abs() < 1e-6);
            assert!((shade.alpha / MAP_OPACITY - ambient.alpha).abs() < 1e-6);
            assert_eq!(
                (shade.red, shade.green, shade.blue),
                (ambient.red, ambient.green, ambient.blue)
            );
            assert!(shade.alpha >= previous);
            previous = shade.alpha;
        }
    }

    #[test]
    fn portrait_has_no_outer_halo() {
        let image = player_marker_image();
        let data = image.data.as_ref().unwrap();
        let alpha = |x: usize, y: usize| data[4 * (y * 48 + x) + 3];
        assert_eq!(alpha(5, 24), 0);
        assert_eq!(alpha(24, 40), 0);
        assert_eq!(alpha(24, 24), 255);
    }

    #[test]
    fn landmarks_stay_legible_at_normal_map_scale() {
        for kind in [
            ResourceKind::Tree,
            ResourceKind::Rock,
            ResourceKind::Gold,
            ResourceKind::Berry,
        ] {
            let mut canvas = Canvas::new(32);
            draw_resource(&mut canvas, Vec2::splat(16.0), kind);
            let image = canvas.downsample(2);
            let pixels = image.data.as_ref().unwrap();
            let solid = pixels.chunks_exact(4).filter(|p| p[3] >= 128).count();
            // The smallest illustrated icon must still cover more than a 6x6 dot.
            assert!(solid > 36);
        }
    }

    fn rgb_pixel(image: &Image, position: UVec2) -> [u8; 3] {
        let index = 4 * (position.y as usize * MAP_PIXELS + position.x as usize);
        image.data.as_ref().unwrap()[index..index + 3]
            .try_into()
            .unwrap()
    }

    fn color_bytes(hex: u32) -> [u8; 3] {
        [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
    }

    #[test]
    fn woodland_contours_require_nearby_trees() {
        let center = Vec2::splat(100.0);
        let mut canvas = Canvas::new(MAP_PIXELS);
        canvas.paint(rgb(LAND, 1.0), |_| -1.0);
        paint_woodland(
            &mut canvas,
            [
                center - Vec2::X * 16.0,
                center + Vec2::X * 16.0,
                Vec2::splat(330.0),
            ]
            .into_iter(),
        );
        let image = canvas.into_image();
        assert_eq!(rgb_pixel(&image, center.as_uvec2()), color_bytes(WOODLAND));
        assert_eq!(rgb_pixel(&image, UVec2::splat(330)), color_bytes(LAND));
    }

    #[test]
    fn the_map_draws_generated_lakes_on_the_correct_land_texture() {
        let mut world = World::new();
        let lakes = generate_lakes(&mut Rng(crate::WORLD_SEED));
        let lake = &lakes[0];
        let center = lake.center;
        let (mut inside, mut outside) = (0.0, 2.0 * lake.size.x);
        for _ in 0..16 {
            let mid = (inside + outside) * 0.5;
            if lake.contains(center + Vec2::X * mid) {
                inside = mid;
            } else {
                outside = mid;
            }
        }
        let shoal = center + Vec2::X * (inside * 0.76);
        world.insert_resource(Lakes(lakes));
        world.init_resource::<Assets<Image>>();
        world.run_system_cached(setup_minimap).unwrap();
        let mut query = world.query_filtered::<&ImageNode, With<Minimap>>();
        let image = &query.single(&world).unwrap().image;
        let image = world.resource::<Assets<Image>>().get(image).unwrap();
        let pixel =
            |world: Vec2| rgb_pixel(image, (map_position(world) * MAP_PIXELS as f32).as_uvec2());
        assert_eq!(pixel(center), color_bytes(WATER));
        assert_eq!(pixel(shoal), color_bytes(SHOAL));
        assert_eq!(
            pixel(Vec2::new(-WORLD_HALF + 10.0, WORLD_HALF - 10.0)),
            color_bytes(LAND)
        );
    }
}
