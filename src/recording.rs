//! Render a short in-engine dusk playtest to an empty folder without creating an OS window.

use std::{path::PathBuf, time::Duration};

use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    input::InputSystems,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{save_to_disk, Screenshot},
    },
    time::TimeUpdateStrategy,
    ui::IsDefaultUiCamera,
};

use crate::{
    camera::setup_camera,
    daylight::{DayPhase, WorldClock},
    player::Player,
    survival::Stats,
    GameState,
};

const DEFAULT_SIZE: UVec2 = UVec2::new(1280, 720);
const SIMULATION_FPS: u32 = 30;
const FRAME_STRIDE: u32 = 2; // The frame sequence is played back at 15 fps.
const START_AT: u32 = 4 * SIMULATION_FPS;
const FINISH_AT: u32 = 24 * SIMULATION_FPS;

#[derive(Resource)]
pub(crate) struct DuskRecording {
    directory: PathBuf,
    target: Handle<Image>,
    size: UVec2,
    tick: u32,
}

pub(crate) fn frame_size() -> UVec2 {
    let from_env = std::env::var("STARVEMANIA_RECORD_SIZE").ok();
    let Some((w, h)) = from_env.as_deref().and_then(|value| value.split_once('x')) else {
        return DEFAULT_SIZE;
    };
    match (w.parse(), h.parse()) {
        (Ok(w @ 320..=1920), Ok(h @ 240..=1080)) => UVec2::new(w, h),
        _ => DEFAULT_SIZE,
    }
}

pub(crate) fn setup(app: &mut App, directory: PathBuf, size: UVec2) {
    app.insert_resource(DuskRecording {
        directory,
        target: Handle::default(),
        size,
        tick: 0,
    })
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / SIMULATION_FPS as f64,
    )))
    .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(5)))
    .add_systems(Startup, set_target.after(setup_camera))
    .add_systems(Update, start_play.run_if(in_state(GameState::MainMenu)))
    .add_systems(
        PreUpdate,
        drive_player
            .after(InputSystems)
            .run_if(in_state(GameState::Playing)),
    )
    .add_systems(
        PostUpdate,
        capture
            .after(bevy::ui::UiSystems::Layout)
            .run_if(in_state(GameState::Playing)),
    );
}

fn set_target(
    mut commands: Commands,
    mut assets: ResMut<Assets<Image>>,
    mut recording: ResMut<DuskRecording>,
    camera: Single<Entity, With<Camera2d>>,
) {
    recording.target = assets.add(Image::new_target_texture(
        recording.size.x,
        recording.size.y,
        TextureFormat::Bgra8UnormSrgb,
        None,
    ));
    commands.entity(*camera).insert((
        RenderTarget::Image(recording.target.clone().into()),
        IsDefaultUiCamera,
    ));
}

fn start_play(
    mut next: ResMut<NextState<GameState>>,
    mut warmed_up: Local<u32>,
    mut clock: ResMut<WorldClock>,
    mut exit: MessageWriter<AppExit>,
) {
    *warmed_up += 1;
    if *warmed_up == 45 {
        // This is the same transition as pressing Play in the main menu.
        // Set the optional capture phase only in this windowless test system.
        if std::env::var("STARVEMANIA_RECORD_PHASE").as_deref() == Ok("dawn") {
            *clock = WorldClock::preview_dawn();
        }
        next.set(GameState::Playing);
    } else if *warmed_up > 45 {
        error!("Playtest unexpectedly returned to the main menu");
        exit.write(AppExit::error());
    }
}

fn drive_player(
    mut recording: ResMut<DuskRecording>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window>,
) {
    recording.tick += 1;
    let seconds = recording.tick as f32 / SIMULATION_FPS as f32;
    for (key, active) in [
        (
            KeyCode::KeyD,
            seconds < 2.5 || (7.5..8.7).contains(&seconds),
        ),
        (KeyCode::KeyW, (2.5..4.0).contains(&seconds)),
        (KeyCode::KeyA, (12.0..13.4).contains(&seconds)),
        (KeyCode::KeyS, (17.0..18.0).contains(&seconds)),
    ] {
        if active {
            keys.press(key);
        } else {
            keys.release(key);
        }
    }

    let center = Vec2::new(window.width(), window.height()) * 0.5;
    let offset = Vec2::from_angle(seconds * 0.46 - 0.9) * 100.0;
    window.set_cursor_position(Some(center + offset));
}

fn capture(
    mut commands: Commands,
    recording: Res<DuskRecording>,
    clock: Res<WorldClock>,
    stats: Res<Stats>,
    player: Single<&Transform, With<Player>>,
    screenshots: Query<(), With<Screenshot>>,
    mut last_phase: Local<Option<DayPhase>>,
    mut exit: MessageWriter<AppExit>,
) {
    let phase = clock.phase();
    if *last_phase != Some(phase) {
        let minute = clock.minute_of_day();
        info!(
            "Preview: {phase:?} {:02}:{:02}; warmth {:.1}; player at {:?}",
            minute / 60,
            minute % 60,
            stats.cold,
            player.translation.truncate()
        );
        *last_phase = Some(phase);
    }

    let tick = recording.tick;
    if (START_AT..FINISH_AT).contains(&tick) && (tick - START_AT) % FRAME_STRIDE == 0 {
        let index = (tick - START_AT) / FRAME_STRIDE;
        let path = recording.directory.join(format!("frame-{index:04}.png"));
        commands
            .spawn(Screenshot::image(recording.target.clone()))
            .observe(save_to_disk(path));
    } else if tick >= FINISH_AT && screenshots.is_empty() {
        info!(
            "Preview completed; warmth {:.1}; player at {:?}",
            stats.cold,
            player.translation.truncate()
        );
        exit.write(AppExit::Success);
    } else if tick > FINISH_AT + 5 * SIMULATION_FPS {
        error!("Preview timed out finishing frame capture");
        exit.write(AppExit::error());
    }
}
