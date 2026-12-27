//! STARVEMANIA — прототип v0.11 (Bevy 0.20)
//! Главное меню -> игра. WASD — движение, мышь — поворот, ЛКМ — удар (зажать = серия), Esc — пауза.
//! Древесину и ягоды можно собирать руками.

mod bags;
mod berries;
mod camera;
mod campfire;
mod clock_widget;
mod crafting;
mod creatures;
mod daylight;
mod hud;
mod inventory;
mod lakes;
mod menu;
mod minimap;
mod player;
mod recording;
mod reserves;
mod save;
mod settings;
mod shelter;
mod spiders;
mod survival;
mod visuals;
mod world;

use bevy::prelude::*;
use bevy::window::{ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use std::path::PathBuf;

use berries::update_berry_bushes;
use camera::{camera_follow, camera_zoom, setup_camera, CameraZoom};
use campfire::{place_structure, setup_campfire, update_campfires};
use clock_widget::{setup_clock, update_clock};
use crafting::{
    advance_crafting, setup_crafting, update_craft_slot, update_crafting_progress, Crafting,
};
use creatures::{populate_creatures, setup_creature_art, update_creatures, Population};
use daylight::{setup_daylight, update_daylight, WorldClock};
use hud::{
    drag_ghost, reset_drag, select_slot, setup_ui, sync_health_bar, update_notice,
    update_slot_highlight, update_stat_bars, update_ui, DragState, Notice, SelectedSlot,
};
use inventory::Inventory;
use lakes::{setup_lakes, update_splashes, water_trail};
use menu::{spawn_main_menu, spawn_menu, toggle_menu};
use minimap::{setup_minimap, update_minimap};
use player::{advance_swing, aim_player, animate_hands, attack_input, move_player, setup_player};
use save::RunSaves;
use settings::{
    apply_window_settings, limit_frame_rate, refresh_setting_labels, refresh_sliders,
    save_settings_on_exit, setup_overlay, spawn_settings_menu, update_overlay, FrameLimiter,
    FrameStats, Settings, SettingsReturn,
};
use survival::{finish_dead_run, update_survival, RunEnded, Stats, SurvivalClock};
use visuals::setup_shared;
use world::{extend_forest, resource_feedback, setup_world, y_sort, Rng};

const MOVEMENT_SCALE: f32 = 0.8;
const WORLD_SEED: u64 = 0x5A9E_7C31_0B26_2026;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
enum GameState {
    #[default]
    MainMenu,
    Playing,
    Menu,
    Settings,
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut preview_dusk = false;
    let mut recording_directory = None;
    while let Some(arg) = args.next() {
        if arg == "--preview-dusk" {
            preview_dusk = true;
        } else if arg == "--record-dusk" {
            // Require a freshly prepared destination to avoid overwriting any files.
            let folder = args.next().map(PathBuf::from);
            if !folder.as_deref().is_some_and(|path| {
                std::fs::read_dir(path).is_ok_and(|mut contents| contents.next().is_none())
            }) {
                eprintln!("--record-dusk requires an existing empty frame directory.");
                std::process::exit(2);
            }
            recording_directory = folder;
            preview_dusk = true;
        }
    }

    let offscreen = recording_directory.is_some();
    let screen = if offscreen {
        recording::frame_size()
    } else {
        UVec2::new(1280, 720)
    };
    let settings = if offscreen {
        Settings::default()
    } else {
        Settings::load()
    };
    let clock = if preview_dusk {
        WorldClock::preview_dusk()
    } else {
        WorldClock::default()
    };
    let plugins = DefaultPlugins.set(WindowPlugin {
        // In recording mode this is ECS input/layout state only. Winit is not installed.
        primary_window: Some(Window {
            title: "Starvemania — prototype v0.11".into(),
            resolution: WindowResolution::new(screen.x, screen.y),
            visible: !offscreen,
            ..default()
        }),
        exit_condition: if offscreen {
            ExitCondition::DontExit
        } else {
            ExitCondition::OnAllClosed
        },
        ..default()
    });
    let mut app = App::new();
    if let Some(directory) = recording_directory {
        app.add_plugins(plugins.disable::<WinitPlugin>());
        recording::setup(&mut app, directory, screen);
    } else {
        app.add_plugins(plugins);
    }
    app.insert_resource(ClearColor(Color::srgb(0.08, 0.14, 0.09)))
        .insert_resource(Rng(WORLD_SEED))
        .init_resource::<Inventory>()
        .init_resource::<reserves::Reserves>()
        .init_resource::<Crafting>()
        .init_resource::<Stats>()
        .init_resource::<SurvivalClock>()
        .init_resource::<Population>()
        .insert_resource(clock)
        .init_resource::<RunSaves>()
        .init_resource::<SelectedSlot>()
        .init_resource::<DragState>()
        .init_resource::<CameraZoom>()
        .insert_resource(settings)
        .init_resource::<SettingsReturn>()
        .init_resource::<FrameStats>()
        .init_resource::<FrameLimiter>()
        .init_resource::<Notice>()
        .init_state::<GameState>()
        .add_systems(
            Startup,
            (
                setup_shared,
                setup_creature_art,
                setup_campfire,
                setup_lakes,
                setup_world,
                setup_player,
                setup_camera,
                setup_ui,
                shelter::setup,
                setup_crafting,
                setup_minimap,
                setup_daylight,
                setup_clock,
                setup_overlay,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                aim_player,
                (
                    survival::advance_damage_timer,
                    spiders::update_webs,
                    bags::expire,
                    reserves::replenish,
                    advance_crafting,
                    attack_input,
                    move_player,
                    advance_swing,
                    populate_creatures,
                    shelter::spike_damage,
                    update_creatures,
                    update_survival,
                    update_campfires,
                )
                    .chain(),
                (shelter::interact, place_structure).chain(),
                update_berry_bushes,
                (animate_hands, player::update_backpack).chain(),
                (resource_feedback, bags::feedback).chain(),
                y_sort,
                camera_follow,
                camera_zoom,
                update_notice,
                inventory::restore_old_slots,
                update_ui,
                update_stat_bars,
                select_slot,
                update_slot_highlight,
            )
                .chain()
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            PostUpdate,
            (
                shelter::panel,
                update_minimap,
                update_craft_slot,
                update_daylight,
                update_clock,
            )
                .before(bevy::ui::UiSystems::Layout),
        )
        .add_systems(
            PostUpdate,
            (extend_forest, update_crafting_progress)
                .before(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(
            Update,
            (
                toggle_menu.before(survival::advance_damage_timer),
                drag_ghost,
                update_overlay.after(camera_zoom),
                apply_window_settings,
            ),
        )
        .add_systems(
            Update,
            (refresh_setting_labels, refresh_sliders)
                .run_if(in_state(GameState::Settings))
                .run_if(resource_changed::<Settings>),
        )
        .add_systems(
            Update,
            (water_trail, update_splashes)
                .chain()
                .after(update_creatures)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(Last, limit_frame_rate)
        .add_systems(
            OnEnter(GameState::MainMenu),
            (
                finish_dead_run.run_if(resource_exists::<RunEnded>),
                spawn_main_menu,
                reset_drag,
            )
                .chain(),
        )
        .add_systems(OnEnter(GameState::Menu), (spawn_menu, reset_drag))
        .add_systems(OnEnter(GameState::Playing), sync_health_bar)
        .add_systems(OnEnter(GameState::Settings), spawn_settings_menu)
        .add_systems(OnExit(GameState::Settings), save_settings_on_exit)
        .run();
}
