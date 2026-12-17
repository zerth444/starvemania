use bevy::picking::Pickable;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::GameState;

// Each four-minute half includes its final ten-second transition.
const DAY: f64 = 230.0;
const DUSK: f64 = 10.0;
const NIGHT: f64 = 230.0;
const DAWN: f64 = 10.0;
const NIGHT_START: f64 = DAY + DUSK;
const DAWN_START: f64 = NIGHT_START + NIGHT;
const CYCLE: f64 = DAWN_START + DAWN;

// The existing world_time field defines a 235-second coordinate in save files.
// Keep that wire format; preserve phase and progress as real durations change.
const SAVED_DAY: f64 = 150.0;
const SAVED_NIGHT: f64 = 65.0;
const SAVED_NIGHT_START: f64 = SAVED_DAY + DUSK;
const SAVED_DAWN_START: f64 = SAVED_NIGHT_START + SAVED_NIGHT;
const SAVED_CYCLE: f64 = SAVED_DAWN_START + DAWN;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DayPhase {
    Day,
    Dusk,
    Night,
    Dawn,
}

#[derive(Resource, Clone, Copy, Default)]
pub(crate) struct WorldClock {
    elapsed: f64,
}

impl WorldClock {
    pub(crate) fn preview_dusk() -> Self {
        Self::from_seconds(DAY - 7.0)
    }

    pub(crate) fn preview_dawn() -> Self {
        Self::from_seconds(DAWN_START - 7.0)
    }

    fn from_seconds(seconds: f64) -> Self {
        let elapsed = if seconds.is_finite() {
            seconds.clamp(0.0, CYCLE).rem_euclid(CYCLE)
        } else {
            0.0
        };
        Self { elapsed }
    }

    #[cfg(test)]
    pub(crate) fn from_elapsed(seconds: f32) -> Self {
        Self::from_seconds(f64::from(seconds))
    }

    #[cfg(test)]
    pub(crate) fn elapsed(self) -> f32 {
        self.elapsed as f32
    }

    pub(crate) fn from_saved_time(seconds: f64) -> Self {
        if !(0.0..SAVED_CYCLE).contains(&seconds) {
            return Self::default();
        }
        let elapsed = if seconds < SAVED_DAY {
            seconds * (DAY / SAVED_DAY)
        } else if seconds < SAVED_NIGHT_START {
            DAY + (seconds - SAVED_DAY)
        } else if seconds < SAVED_DAWN_START {
            NIGHT_START + (seconds - SAVED_NIGHT_START) * (NIGHT / SAVED_NIGHT)
        } else {
            DAWN_START + (seconds - SAVED_DAWN_START)
        };
        Self::from_seconds(elapsed)
    }

    pub(crate) fn saved_time(self) -> f64 {
        match self.phase() {
            DayPhase::Day => self.elapsed * (SAVED_DAY / DAY),
            DayPhase::Dusk => SAVED_DAY + (self.elapsed - DAY),
            DayPhase::Night => {
                SAVED_NIGHT_START + (self.elapsed - NIGHT_START) * (SAVED_NIGHT / NIGHT)
            }
            DayPhase::Dawn => SAVED_DAWN_START + (self.elapsed - DAWN_START),
        }
    }

    pub(crate) fn phase(self) -> DayPhase {
        if self.elapsed < DAY {
            DayPhase::Day
        } else if self.elapsed < NIGHT_START {
            DayPhase::Dusk
        } else if self.elapsed < DAWN_START {
            DayPhase::Night
        } else {
            DayPhase::Dawn
        }
    }

    pub(crate) fn phase_progress(self) -> f32 {
        let progress = match self.phase() {
            DayPhase::Day => self.elapsed / DAY,
            DayPhase::Dusk => (self.elapsed - DAY) / DUSK,
            DayPhase::Night => (self.elapsed - NIGHT_START) / NIGHT,
            DayPhase::Dawn => (self.elapsed - DAWN_START) / DAWN,
        };
        progress as f32
    }

    pub(crate) fn minute_of_day(self) -> u16 {
        let (start, length) = match self.phase() {
            DayPhase::Day => (6 * 60, 12 * 60),
            DayPhase::Dusk => (18 * 60, 2 * 60),
            DayPhase::Night => (20 * 60, 8 * 60),
            DayPhase::Dawn => (4 * 60, 2 * 60),
        };
        let within_phase = ((length as f32 * self.phase_progress()) as u16).min(length - 1);
        (start + within_phase) % (24 * 60)
    }

    /// Sun in the upper half, moon in the lower half. Dawn and dusk straddle the horizon.
    pub(crate) fn dial_angle(self) -> f32 {
        let t = self.phase_progress();
        let turn = match self.phase() {
            DayPhase::Day => 0.02 + 0.46 * t,
            DayPhase::Dusk => 0.48 + 0.04 * t,
            DayPhase::Night => 0.52 + 0.46 * t,
            DayPhase::Dawn => 0.98 + 0.04 * t,
        };
        PI + TAU * turn
    }

    pub(crate) fn darkness(self) -> f32 {
        let t = self.phase_progress();
        let smooth = t * t * (3.0 - 2.0 * t);
        match self.phase() {
            DayPhase::Day => 0.0,
            DayPhase::Dusk => smooth,
            DayPhase::Night => 1.0,
            DayPhase::Dawn => 1.0 - smooth,
        }
    }

    /// The matching cold exposure uses the midpoint of each small gameplay step.
    pub(crate) fn advance(&mut self, step: f32) -> f32 {
        let seconds = f64::from(step);
        let midpoint = Self {
            elapsed: (self.elapsed + seconds * 0.5).rem_euclid(CYCLE),
        };
        self.elapsed = (self.elapsed + seconds).rem_euclid(CYCLE);
        midpoint.darkness() * step
    }
}

#[derive(Component)]
pub(crate) struct AmbientTint;

const MASK_W: usize = 256;
const MASK_H: usize = 144;

pub(crate) fn setup_daylight(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mask = Image::new_fill(
        Extent3d {
            width: MASK_W as u32,
            height: MASK_H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255; 4],
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    commands.spawn((
        AmbientTint,
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            left: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(images.add(mask)).with_mode(NodeImageMode::Stretch),
        GlobalZIndex(-20),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

// The mask multiplies the night tint. Overlapping fires use the brightest
// contribution, so the center stays clear without bleaching the ground.
fn clear_light(data: &mut [u8], center: Vec2, radius: Vec2) {
    let lo = (center - radius).floor().max(Vec2::ZERO).as_uvec2();
    let hi = (center + radius)
        .ceil()
        .min(Vec2::new(MASK_W as f32, MASK_H as f32))
        .as_uvec2();
    for y in lo.y..hi.y {
        for x in lo.x..hi.x {
            let d = ((Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - center) / radius).length();
            let t = ((d - 0.18) / 0.82).clamp(0., 1.);
            let alpha = &mut data[4 * (y as usize * MASK_W + x as usize) + 3];
            *alpha = (*alpha).min((255. * t * t * (3. - 2. * t)) as u8);
        }
    }
}

pub(crate) fn update_daylight(
    clock: Res<WorldClock>,
    state: Res<State<GameState>>,
    mut overlay: Single<(&mut ImageNode, &mut Visibility), With<AmbientTint>>,
    camera: Single<(&Transform, &Projection), With<Camera2d>>,
    window: Single<&Window>,
    fires: Query<&Transform, With<crate::campfire::Campfire>>,
    mut images: ResMut<Assets<Image>>,
    mut previous: Local<Vec<(Vec2, Vec2)>>,
) {
    let (tint, visible) = &mut *overlay;
    let darkness = clock.darkness();
    if darkness <= 0. || *state.get() == GameState::MainMenu {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    visible.set_if_neq(Visibility::Visible);
    let color = ambient_tint(darkness);
    if tint.color != color {
        tint.color = color;
    }
    let (tf, projection) = *camera;
    let Projection::Orthographic(projection) = projection else {
        return;
    };
    let size = Vec2::new(MASK_W as f32, MASK_H as f32);
    let scale = size / (window.size().max(Vec2::ONE) * projection.scale);
    let radius = scale * crate::campfire::HEAT_RADIUS;
    let mut lights = Vec::new();
    for fire in &fires {
        let center = (fire.translation - tf.translation).truncate() * Vec2::new(1., -1.) * scale
            + size * 0.5;
        if (center + radius).min_element() > 0. && (size - center + radius).min_element() > 0. {
            lights.push((center, radius));
        }
    }
    if *previous == lights {
        return;
    }
    if let Some(mut image) = images.get_mut(&tint.image) {
        let Some(data) = image.data.as_mut() else {
            return;
        };
        data.fill(255);
        for &(center, radius) in &lights {
            clear_light(data, center, radius);
        }
        *previous = lights;
    }
}

pub(crate) fn ambient_tint(darkness: f32) -> Color {
    let twilight = 4.0 * darkness * (1.0 - darkness);
    // Keep twilight in the same cool slate palette as night; no warm overlay.
    Color::srgba(
        0.055 + 0.055 * twilight,
        0.085 + 0.045 * twilight,
        0.22 + 0.035 * twilight,
        0.63 * darkness + 0.12 * twilight,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_mask_keeps_flame_bright_and_fades_to_full_night() {
        let mut data = vec![255; MASK_W * MASK_H * 4];
        clear_light(&mut data, Vec2::splat(0.5), Vec2::splat(50.));
        assert_eq!(data[3], 0);
        assert!((1..255).contains(&data[25 * 4 + 3]));
        assert_eq!(data[50 * 4 + 3], 255);
        clear_light(&mut data, Vec2::new(25.5, 0.5), Vec2::splat(50.));
        assert_eq!(data[3], 0);
        assert_eq!(data[25 * 4 + 3], 0);
    }

    #[test]
    fn daylight_dusk_night_and_dawn_follow_in_order() {
        let mut clock = WorldClock::preview_dusk();
        assert_eq!(clock.phase(), DayPhase::Day);
        assert_eq!(clock.darkness(), 0.0);
        clock.advance(7.0);
        assert_eq!(clock.phase(), DayPhase::Dusk);
        assert_eq!(clock.darkness(), 0.0);
        clock.advance((DUSK / 2.0) as f32);
        assert_eq!(clock.darkness(), 0.5);
        clock.advance((DUSK / 2.0) as f32);
        assert_eq!(clock.phase(), DayPhase::Night);
        assert_eq!(clock.darkness(), 1.0);
        clock.advance(NIGHT as f32);
        assert_eq!(clock.phase(), DayPhase::Dawn);
        assert_eq!(clock.darkness(), 1.0);
        clock.advance((DAWN / 2.0) as f32);
        assert_eq!(clock.darkness(), 0.5);
        clock.advance((DAWN / 2.0) as f32);
        assert_eq!(clock.phase(), DayPhase::Day);
        assert_eq!(clock.elapsed(), 0.0);
    }

    #[test]
    fn clock_shows_phase_boundaries_and_wraps_at_midnight() {
        for (elapsed, minutes) in [
            (0.0, 6 * 60),
            (DAY, 18 * 60),
            (NIGHT_START, 20 * 60),
            (NIGHT_START + NIGHT * 0.5, 0),
            (DAWN_START, 4 * 60),
            (CYCLE, 6 * 60),
        ] {
            assert_eq!(WorldClock::from_seconds(elapsed).minute_of_day(), minutes);
        }
        let mut last = 6 * 60;
        for tick in 1..(CYCLE * 30.0) as u16 {
            let time = WorldClock::from_seconds(f64::from(tick) / 30.0).minute_of_day();
            assert!((time + 1440 - last) % 1440 <= 1);
            last = time;
        }
    }

    #[test]
    fn dial_crosses_the_correct_horizons_and_advances_without_a_jump() {
        for (elapsed, cardinal) in [
            (DAY * 0.5, Vec2::NEG_Y),
            (DAY + DUSK * 0.5, Vec2::X),
            (NIGHT_START + NIGHT * 0.5, Vec2::Y),
            (DAWN_START + DAWN * 0.5, Vec2::NEG_X),
        ] {
            let at = Vec2::from_angle(WorldClock::from_seconds(elapsed).dial_angle());
            assert!(at.distance(cardinal) < 0.0001);
        }
        for edge in [DAY, NIGHT_START, DAWN_START, CYCLE] {
            let before = Vec2::from_angle(WorldClock::from_seconds(edge - 0.001).dial_angle());
            let after = Vec2::from_angle(WorldClock::from_seconds(edge + 0.001).dial_angle());
            assert!(before.distance(after) < 0.001);
        }
    }

    #[test]
    fn standard_cycle_is_four_minutes_per_half_with_ten_second_transitions() {
        let mut clock = WorldClock::default();
        // Exercise the runtime accumulator with thirty small steps per second.
        for tick in 1..=480 * 30 {
            clock.advance(1.0 / 30.0);
            let expected = match tick {
                1..=6899 => DayPhase::Day,       // Until 3:50.
                6900..=7199 => DayPhase::Dusk,   // Until 4:00.
                7200..=14099 => DayPhase::Night, // Until 7:50.
                14100..=14399 => DayPhase::Dawn, // Until 8:00.
                _ => DayPhase::Day,
            };
            assert_eq!(clock.phase(), expected, "frame {tick}");
        }
        assert!(clock.elapsed() < 0.001);
    }

    #[test]
    fn legacy_clock_field_preserves_phase_progress_in_the_longer_cycle() {
        for (old_seconds, elapsed, phase, progress) in [
            (0.0, 0.0, DayPhase::Day, 0.0),
            (75.0, 115.0, DayPhase::Day, 0.5),
            (150.0, 230.0, DayPhase::Dusk, 0.0),
            (155.0, 235.0, DayPhase::Dusk, 0.5),
            (160.0, 240.0, DayPhase::Night, 0.0),
            (192.5, 355.0, DayPhase::Night, 0.5),
            (225.0, 470.0, DayPhase::Dawn, 0.0),
            (230.0, 475.0, DayPhase::Dawn, 0.5),
        ] {
            let clock = WorldClock::from_saved_time(old_seconds);
            assert_eq!(
                (clock.elapsed(), clock.phase(), clock.phase_progress()),
                (elapsed, phase, progress)
            );
            assert!((clock.saved_time() - old_seconds).abs() < 0.000001);
        }
    }

    #[test]
    fn invalid_saved_clocks_start_in_daylight() {
        for seconds in [f64::NAN, f64::INFINITY, -1.0, SAVED_CYCLE, CYCLE * 2.0] {
            assert_eq!(WorldClock::from_saved_time(seconds).elapsed(), 0.0);
        }
    }

    #[test]
    fn dawn_reverses_dusks_lighting_using_the_same_ambient_palette() {
        let mut dusk = WorldClock::preview_dusk();
        let mut dawn = WorldClock::preview_dawn();
        assert_eq!(
            (dusk.phase(), dawn.phase()),
            (DayPhase::Day, DayPhase::Night)
        );
        dusk.advance(7.0);
        dawn.advance(7.0);
        assert_eq!(
            (dusk.phase(), dawn.phase()),
            (DayPhase::Dusk, DayPhase::Dawn)
        );

        // At matched transition progress, dawn reverses dusk from night to day.
        for step in 0..=10 {
            let time = f64::from(step);
            let dusk = WorldClock::from_seconds(DAY + time);
            let dawn = WorldClock::from_seconds(DAWN_START + DAWN - time);
            let a = ambient_tint(dusk.darkness()).to_srgba();
            let b = ambient_tint(dawn.darkness()).to_srgba();
            for (a, b) in [
                (a.red, b.red),
                (a.green, b.green),
                (a.blue, b.blue),
                (a.alpha, b.alpha),
            ] {
                assert!((a - b).abs() < 0.000001);
            }
        }
    }

    #[test]
    fn twilight_stays_cool_and_fades_without_brightening_at_nightfall() {
        let mut alpha = 0.0;
        for i in 0..=100 {
            let color = ambient_tint(i as f32 / 100.0).to_srgba();
            assert!(color.red < color.green && color.green < color.blue);
            assert!(color.alpha >= alpha);
            alpha = color.alpha;
        }
        let night = ambient_tint(1.0).to_srgba();
        assert_eq!(
            (night.red, night.green, night.blue, night.alpha),
            (0.055, 0.085, 0.22, 0.63)
        );
    }
}
