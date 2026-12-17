use bevy::picking::Pickable;
use bevy::prelude::*;
use std::f32::consts::PI;

use crate::daylight::WorldClock;
use crate::visuals::{rgb, sd_capsule, sd_triangle, Canvas};
use crate::GameState;

const WIDTH: f32 = 96.0;
const DIAL: f32 = 72.0;
const HUB: Vec2 = Vec2::new(WIDTH * 0.5, WIDTH * 0.5 - 2.0);

#[derive(Component)]
pub(crate) struct ClockPanel;
#[derive(Component)]
pub(crate) struct CelestialIcon {
    moon: bool,
}
#[derive(Component)]
pub(crate) struct ClockHand;

fn bezeled_face() -> Image {
    let mut art = Canvas::new(WIDTH as usize);
    // Offset the lower lip and upper highlight, keeping the dial concentric.
    for (dy, radius, color) in [
        (4.0, 45.5, 0x271A13),
        (2.5, 44.5, 0x52321F),
        (0.0, 45.5, 0x301E16),
        (0.0, 43.5, 0xA36A39),
        (1.0, 42.7, 0x80502B),
        (0.0, 39.5, 0x4A2D1C),
        (0.0, 38.0, 0xAC7846),
        (0.0, 36.5, 0x302018),
        (0.0, 35.0, 0x432C1B),
        (0.0, 20.0, 0x774722),
    ] {
        let center = HUB + Vec2::Y * dy;
        art.paint(rgb(color, 1.0), |p| p.distance(center) - radius);
    }
    // The sun remains carved into the unlit face at night.
    sun_rays(&mut art, HUB, 0x774722);
    // Short, broken grain follows the curve of the turned wood.
    for (angle, radius, length, color) in [
        (-2.4, 41.5, 15.0, 0xC28B53),
        (-1.6, 40.8, 8.0, 0x633C22),
        (-0.4, 41.4, 10.0, 0xAD7849),
        (0.8, 42.0, 14.0, 0x5E3721),
        (2.0, 41.0, 11.0, 0xA36B38),
    ] {
        let start = HUB + Vec2::from_angle(angle) * radius;
        art.paint(rgb(color, 0.85), |p| {
            ((p.distance(HUB) - radius).abs() - 0.6).max(p.distance(start) - length)
        });
    }
    art.paint(rgb(0x966437, 1.0), |p| {
        let q = p - HUB;
        (q.length() - 36.0).max(q.y.abs() - 1.0)
    });
    art.into_image()
}

fn sun_rays(art: &mut Canvas, center: Vec2, color: u32) {
    for i in 1..8 {
        let ray = Vec2::from_angle(-PI * i as f32 / 8.0);
        let tip = if i % 2 == 0 { 28.0 } else { 24.0 };
        art.paint(rgb(color, 1.0), |p| {
            sd_capsule(p, center + ray * 17.0, center + ray * tip, 2.2)
        });
    }
}

fn luminary(moon: bool) -> Image {
    let center = Vec2::splat(DIAL * 0.5);
    let mut art = Canvas::new(DIAL as usize);
    if moon {
        art.paint(rgb(0x162638, 1.0), |p| {
            let q = p - center;
            (q.length() - 35.0).max(1.0 - q.y)
        });
        // A crescent cradles the pivot instead of travelling through the hand.
        let crescent = |p: Vec2| {
            let q = p - center;
            (q.length() - 22.0)
                .max(23.0 - (q + Vec2::Y * 12.0).length())
                .max(1.0 - q.y)
        };
        art.paint(rgb(0xB6CFD6, 1.0), crescent);
        art.paint(rgb(0xFFF9E5, 1.0), |p| {
            crescent(p).max(p.distance(center - Vec2::Y * 2.5) - 22.0)
        });
    } else {
        art.paint(rgb(0x184A3D, 1.0), |p| {
            let q = p - center;
            (q.length() - 35.0).max(q.y + 1.0)
        });
        sun_rays(&mut art, center, 0xFFDE66);
        for (radius, color) in [(20.0, 0xFFE377), (18.0, 0xF5B73C)] {
            art.paint(rgb(color, 1.0), |p| {
                let q = p - center;
                (q.length() - radius).max(q.y + 1.0)
            });
        }
    }
    let ink = if moon { 0xB6D1DB } else { 0xDEBD78 };
    for i in 1..8 {
        let angle = PI * i as f32 / 8.0;
        let point = center + Vec2::from_angle(if moon { angle } else { -angle }) * 32.5;
        let size = if i % 2 == 0 { 1.15 } else { 0.8 };
        art.paint(rgb(ink, 0.8), |p| p.distance(point) - size);
    }
    art.into_image()
}

fn pointer() -> Image {
    let mut art = Canvas::new(DIAL as usize);
    let shape = |p: Vec2| {
        let q = p - Vec2::splat(DIAL * 0.5);
        let shaft = sd_capsule(q, Vec2::ZERO, Vec2::X * 25.0, 1.6);
        let tip = sd_triangle(
            q,
            Vec2::new(23.5, -4.6),
            Vec2::new(32.5, 0.0),
            Vec2::new(23.5, 4.6),
        );
        shaft.min(tip)
    };
    art.paint(rgb(0x4C2B17, 1.0), |p| shape(p) - 1.3);
    art.paint(rgb(0xF1BB7D, 1.0), shape);
    let pivot = Vec2::splat(DIAL * 0.5);
    for (radius, color) in [(7.8, 0x532F19), (6.0, 0xBA7940), (4.5, 0xF1C28A)] {
        art.paint(rgb(color, 1.0), |p| p.distance(pivot) - radius);
    }
    art.into_image()
}

pub(crate) fn setup_clock(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let layer = || Node {
        position_type: PositionType::Absolute,
        left: px(HUB.x - DIAL * 0.5),
        top: px(HUB.y - DIAL * 0.5),
        width: px(DIAL),
        height: px(DIAL),
        ..default()
    };
    commands
        .spawn((
            ClockPanel,
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                top: px(12),
                width: px(WIDTH),
                height: px(WIDTH),
                ..default()
            },
            ImageNode::new(images.add(bezeled_face())),
            GlobalZIndex(5),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|dial| {
            for moon in [false, true] {
                dial.spawn((
                    CelestialIcon { moon },
                    layer(),
                    ImageNode::new(images.add(luminary(moon))),
                    Pickable::IGNORE,
                ));
            }
            dial.spawn((
                ClockHand,
                layer(),
                ImageNode::new(images.add(pointer())),
                Pickable::IGNORE,
            ));
        });
}

pub(crate) fn update_clock(
    state: Res<State<GameState>>,
    clock: Res<WorldClock>,
    mut panel: Single<&mut Visibility, With<ClockPanel>>,
    mut hand: Single<&mut UiTransform, With<ClockHand>>,
    mut icons: Query<(&CelestialIcon, &mut UiTransform, &mut ImageNode), Without<ClockHand>>,
) {
    let playing = *state.get() == GameState::Playing;
    panel.set_if_neq(if playing {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    if !playing {
        return;
    }

    hand.rotation = Rot2::radians(clock.dial_angle());
    let moonlight = ((clock.darkness() - 0.30) / 0.40).clamp(0.0, 1.0);
    for (icon, _, mut art) in &mut icons {
        let opacity = if icon.moon {
            moonlight
        } else {
            1.0 - moonlight
        };
        art.color = Color::srgba(1.0, 1.0, 1.0, opacity);
    }
}
