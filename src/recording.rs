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
    creatures::{spawn_wolf, Creature, CreatureArt, CREATURE_RADIUS},
    daylight::{DayPhase, WorldClock},
    inventory::{Inventory, ItemKind},
    lakes::Lakes,
    player::Player,
    survival::Stats,
    world::Collider,
    GameState,
};

const DEFAULT_SIZE: UVec2 = UVec2::new(1280, 720);
const SIMULATION_FPS: u32 = 30;
const FRAME_STRIDE: u32 = 2; // The frame sequence is played back at 15 fps.
const START_AT: u32 = 4 * SIMULATION_FPS;
const FINISH_AT: u32 = 24 * SIMULATION_FPS;
const WOLF_SPAWN_AT: u32 = START_AT + 54;
const WOLF_FIGHT_AT: u32 = START_AT + 152;

#[derive(Resource)]
pub(crate) struct DuskRecording {
    directory: PathBuf,
    target: Handle<Image>,
    size: UVec2,
    tick: u32,
    wolf_demo: bool,
    backpack_demo: bool,
    camp_demo: bool,
    closest_wolf: f32,
}

impl DuskRecording {
    pub(crate) fn skip_random_mobs(&self) -> bool {
        self.wolf_demo || self.backpack_demo || self.camp_demo
    }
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
        wolf_demo: std::env::var("STARVEMANIA_RECORD_PHASE").as_deref() == Ok("wolf"),
        backpack_demo: std::env::var("STARVEMANIA_RECORD_PHASE").as_deref() == Ok("backpack"),
        camp_demo: std::env::var("STARVEMANIA_RECORD_PHASE")
            .as_deref()
            .is_ok_and(|s| matches!(s, "camp" | "shelter")),
        closest_wolf: f32::INFINITY,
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
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    shared: Res<crate::visuals::Shared>,
    hud: Res<crate::visuals::Hud>,
    assets: Res<crate::campfire::CampfireAssets>,
    mut stats: ResMut<Stats>,
    mut next: ResMut<NextState<GameState>>,
    mut warmed_up: Local<u32>,
    mut clock: ResMut<WorldClock>,
    mut inv: ResMut<Inventory>,
    recording: Res<DuskRecording>,
    mut exit: MessageWriter<AppExit>,
) {
    *warmed_up += 1;
    if *warmed_up == 45 {
        // This is the same transition as pressing Play in the main menu.
        // Set the optional capture phase only in this windowless test system.
        if std::env::var("STARVEMANIA_RECORD_PHASE").as_deref() == Ok("dawn") {
            *clock = WorldClock::preview_dawn();
        } else if recording.camp_demo {
            if std::env::var("STARVEMANIA_RECORD_PHASE").as_deref() == Ok("shelter") {
                use crate::inventory::ItemKind::*;
                let p = player.translation.truncate();
                *clock = WorldClock::default();
                inv.hat = true;
                for k in [
                    GoldenSpear,
                    WoodWall,
                    StoneWall,
                    Door,
                    Spikes,
                    Chest,
                    Campfire,
                    LargeFire,
                ] {
                    inv.add(k, 1);
                }
                for (i, k) in [
                    Spikes, WoodWall, Door, WoodWall, StoneWall, StoneWall, Spikes,
                ]
                .into_iter()
                .enumerate()
                {
                    crate::shelter::Building::new(k).spawn(
                        &mut commands,
                        p + Vec2::new((i as f32 - 3.) * 64., 128.),
                        &hud,
                    );
                }
                let mut chest = crate::shelter::Building::new(Chest);
                chest.storage.add(StoneSpear, 1);
                chest.storage.add(Spikes, 12);
                chest.open = false;
                chest.spawn(&mut commands, p - Vec2::X * 190., &hud);
                crate::campfire::spawn_fire(&mut commands, p - Vec2::X * 96., &shared, &assets);
                crate::campfire::spawn_lit(
                    &mut commands,
                    p + Vec2::X * 96.,
                    &shared,
                    &assets,
                    true,
                    240.,
                );
            } else {
                *clock = WorldClock::from_saved_time(192.5);
                let pos = player.translation.truncate();
                crate::campfire::spawn_fire(&mut commands, pos + Vec2::X * 83., &shared, &assets);
                crate::campfire::Workbench::spawn(
                    &mut commands,
                    pos - Vec2::X * 85.,
                    hud.workbench.clone(),
                );
                inv.add(ItemKind::WolfFur, 10);
                inv.add(ItemKind::SpiderWeb, 7);
                stats.hunger = 17.;
            }
        } else if recording.backpack_demo {
            *clock = WorldClock::default();
            inv.equip_backpack();
            inv.add(ItemKind::WolfFur, 3);
            inv.move_slot(0, 11);
        } else if recording.wolf_demo {
            *clock = WorldClock::default();
            inv.add(ItemKind::GoldenSword, 1);
            info!("Wolf playtest starts with a golden sword (8 hits from full health)");
        }
        next.set(GameState::Playing);
    } else if *warmed_up > 45 {
        error!("Playtest unexpectedly returned to the main menu");
        exit.write(AppExit::error());
    }
}

fn drive_player(
    mut commands: Commands,
    mut recording: ResMut<DuskRecording>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut window: Single<&mut Window>,
    player: Single<&Transform, With<Player>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    creatures: Query<&Transform, With<Creature>>,
    obstacles: Query<(&Transform, &Collider), (Without<Player>, Without<Creature>)>,
    lakes: Res<Lakes>,
    art: Res<CreatureArt>,
) {
    recording.tick += 1;
    if recording.camp_demo {
        return;
    }
    let seconds = recording.tick as f32 / SIMULATION_FPS as f32;
    if recording.wolf_demo {
        let start = player.translation.truncate();
        if recording.tick == WOLF_SPAWN_AT {
            let at = [218.0, 170.0, 140.0]
                .into_iter()
                .find_map(|distance| {
                    (0..16)
                        .map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0))
                        .map(|dir| start + dir * distance)
                        .find(|&at| {
                            (1..=12).all(|step| {
                                let p = start.lerp(at, step as f32 / 12.0);
                                !lakes.contains_with_margin(p, CREATURE_RADIUS)
                                    && obstacles.iter().all(|(transform, collider)| {
                                        p.distance(transform.translation.truncate())
                                            > collider.radius + CREATURE_RADIUS + 6.0
                                    })
                            })
                        })
                })
                .unwrap_or(start + Vec2::X * 150.0);
            spawn_wolf(&mut commands, &art, at, 21);
        }
        let target = creatures.iter().next();
        let delta = target.map_or(Vec2::ZERO, |target| target.translation.truncate() - start);
        let fighting = recording.tick >= WOLF_FIGHT_AT;
        let move_toward = fighting && delta.length() > 60.0;
        for (key, active) in [
            (KeyCode::KeyD, move_toward && delta.x > 8.0),
            (KeyCode::KeyA, move_toward && delta.x < -8.0),
            (KeyCode::KeyW, move_toward && delta.y > 8.0),
            (KeyCode::KeyS, move_toward && delta.y < -8.0),
        ] {
            if active {
                keys.press(key);
            } else {
                keys.release(key);
            }
        }
        if fighting && !creatures.is_empty() {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
        let (view, transform) = *camera;
        let aim = if recording.tick < WOLF_SPAWN_AT {
            // Verify that the v2 blade stays in the grip at three actual mouse directions.
            let pose = recording.tick.saturating_sub(START_AT) / 18;
            let angle = [0.0, std::f32::consts::FRAC_PI_2, -2.40][pose.min(2) as usize];
            Some((start + Vec2::from_angle(angle) * 112.0).extend(0.0))
        } else {
            target.map(|target| target.translation)
        };
        if let Some(aim) = aim {
            if let Ok(screen) = view.world_to_viewport(transform, aim) {
                window.set_cursor_position(Some(screen));
            }
        }
        return;
    }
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
    mut recording: ResMut<DuskRecording>,
    clock: Res<WorldClock>,
    stats: Res<Stats>,
    player: Single<&Transform, With<Player>>,
    screenshots: Query<(), With<Screenshot>>,
    creatures: Query<(&Creature, &Transform)>,
    inventory: Res<Inventory>,
    mut last_battle: Local<Option<(Option<u8>, u64, u64)>>,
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
    let (meat, fur) = (
        inventory.count(ItemKind::RawMeat),
        inventory.count(ItemKind::WolfFur),
    );
    if recording.wolf_demo {
        let sample = creatures.iter().next();
        let snapshot = (sample.map(|(wolf, _)| wolf.health()), meat, fur);
        if let Some((_, wolf_transform)) = sample {
            let wolf_pos = wolf_transform.translation.truncate();
            let player_pos = player.translation.truncate();
            let gap = wolf_pos.distance(player_pos);
            if gap < recording.closest_wolf {
                recording.closest_wolf = gap;
            }
            if gap < 13.0 && tick <= WOLF_FIGHT_AT && tick % FRAME_STRIDE == 0 {
                let frame = (tick - START_AT) / FRAME_STRIDE;
                info!(
                    "Wolf pounce frame {frame:04}: wolf center {wolf_pos:?}; player center {player_pos:?}; gap {gap:.2}",
                );
            }
        }
        if *last_battle != Some(snapshot) {
            info!("Wolf playtest tick {tick}: wolf HP {:?}, raw meat {meat}, fur {fur}, player HP {:.1}", snapshot.0, stats.health);
            *last_battle = Some(snapshot);
        }
    }
    let stride = if recording.backpack_demo || recording.camp_demo {
        200
    } else {
        FRAME_STRIDE
    };
    if (START_AT..FINISH_AT).contains(&tick) && (tick - START_AT) % stride == 0 {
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
        if recording.wolf_demo {
            info!(
                "Closest measured wolf/player centers: {:.3} world units",
                recording.closest_wolf
            );
        }
        if recording.wolf_demo
            && (meat != 2 || fur != 1 || !creatures.is_empty() || recording.closest_wolf > 1.5)
        {
            error!("Wolf playtest did not establish body overlap, finish the battle, and collect the loot");
            exit.write(AppExit::error());
        } else {
            exit.write(AppExit::Success);
        }
    } else if tick > FINISH_AT + 5 * SIMULATION_FPS {
        error!("Preview timed out finishing frame capture");
        exit.write(AppExit::error());
    }
}
