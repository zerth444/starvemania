use bevy::ecs::observer::IntoEntityObserver;
use bevy::picking::events::{PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource};
use bevy::ui_widgets::{Activate, Button as UiButton};

use crate::bags::Bag;
use crate::campfire::Workbench;
use crate::daylight::WorldClock;
use crate::inventory::Inventory;
use crate::player::{Player, PLAYER_R};
use crate::save::RunSaves;
use crate::settings::SettingsReturn;
use crate::survival::{RunEnded, Stats, SurvivalClock};
use crate::visuals::{Hud, HUD_FONT};
use crate::world::WORLD_HALF;
use crate::GameState;

const BTN_NORMAL: Color = Color::srgba(1.0, 1.0, 1.0, 0.10);
const BTN_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);

#[derive(Component)]
struct MenuStatus;

pub(crate) fn toggle_menu(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    back: Res<SettingsReturn>,
    mut next: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(match state.get() {
            GameState::Playing => GameState::Menu,
            GameState::Menu => GameState::Playing,
            GameState::MainMenu => GameState::MainMenu,
            // Esc на экране настроек — назад туда, откуда пришли (главное меню или пауза)
            GameState::Settings => back.0,
        });
    }
}

pub(crate) fn spawn_menu(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    // OnEnter начального состояния выполняется до Startup, ресурса Hud ещё нет —
    // поэтому шрифт создаём здесь напрямую из встроенных байтов.
    let font = fonts.add(Font::from_bytes(HUD_FONT.to_vec()));
    commands
        .spawn((
            DespawnOnExit(GameState::Menu),
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(12),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.09, 0.05, 0.78)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("STARVEMANIA"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(40.0),
                    ..default()
                },
                TextColor(Color::srgb(0.96, 0.96, 0.97)),
            ));

            menu_button(p, "Resume", &font, on_resume);
            menu_button(p, "Save game", &font, on_save);
            menu_button(p, "Load game", &font, on_load);
            menu_button(p, "Settings", &font, on_settings_from_pause);
            menu_button(p, "Main menu", &font, on_to_main_menu);
            menu_button(p, "Quit", &font, on_quit);

            p.spawn((
                Text::new(""),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.87, 0.45, 1.0)),
                MenuStatus,
            ));
        });
}

pub(crate) fn spawn_main_menu(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    ended: Option<Res<RunEnded>>,
) {
    let status = match ended.as_deref() {
        Some(ended) if ended.save_error => "You died. Run ended. Could not update the save file.",
        Some(_) => "You died. Run ended.",
        None => "",
    };
    commands.remove_resource::<RunEnded>();
    let font = fonts.add(Font::from_bytes(HUD_FONT.to_vec()));
    commands
        .spawn((
            DespawnOnExit(GameState::MainMenu),
            GlobalZIndex(200),
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(14),
                ..default()
            },
            BackgroundColor(Color::srgb(0.05, 0.11, 0.07)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("STARVEMANIA"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(72.0),
                    ..default()
                },
                TextColor(Color::srgb(0.90, 0.97, 0.94)),
                Node {
                    margin: UiRect::bottom(px(28)),
                    ..default()
                },
            ));
            menu_button(p, "Play", &font, on_resume);
            menu_button(p, "Load game", &font, on_main_load);
            menu_button(p, "Settings", &font, on_settings);
            menu_button(p, "Quit", &font, on_quit);
            p.spawn((
                Text::new(status),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.87, 0.45, 1.0)),
                MenuStatus,
            ));
        });
}

fn menu_button<M>(
    parent: &mut ChildSpawnerCommands<'_>,
    label: &str,
    font: &Handle<Font>,
    on_click: impl IntoEntityObserver<M>,
) {
    parent
        .spawn((
            UiButton,
            Node {
                width: px(240),
                height: px(48),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(BTN_NORMAL),
        ))
        .observe(on_click)
        .observe(|over: On<PointerOver>, mut commands: Commands| {
            commands
                .entity(over.entity)
                .insert(BackgroundColor(BTN_HOVER));
        })
        .observe(|out: On<PointerOut>, mut commands: Commands| {
            commands
                .entity(out.entity)
                .insert(BackgroundColor(BTN_NORMAL));
        })
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(19.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
            ));
        });
}

fn on_resume(_: On<Activate>, mut next: ResMut<NextState<GameState>>) {
    next.set(GameState::Playing);
}

fn on_settings(
    _: On<Activate>,
    mut back: ResMut<SettingsReturn>,
    mut next: ResMut<NextState<GameState>>,
) {
    back.0 = GameState::MainMenu;
    next.set(GameState::Settings);
}

fn on_settings_from_pause(
    _: On<Activate>,
    mut back: ResMut<SettingsReturn>,
    mut next: ResMut<NextState<GameState>>,
) {
    back.0 = GameState::Menu;
    next.set(GameState::Settings);
}

fn on_to_main_menu(_: On<Activate>, mut next: ResMut<NextState<GameState>>) {
    next.set(GameState::MainMenu);
}

/// «Load game» в главном меню: загрузить сохранение и сразу начать игру.
fn on_main_load(
    _: On<Activate>,
    mut commands: Commands,
    mut inv: ResMut<Inventory>,
    mut crafting: ResMut<crate::crafting::Crafting>,
    mut stats: ResMut<Stats>,
    clocks: (ResMut<WorldClock>, ResMut<SurvivalClock>),
    mut reserves: ResMut<crate::reserves::Reserves>,
    mut saves: ResMut<RunSaves>,
    mut player: Single<&mut Transform, With<Player>>,
    mut next: ResMut<NextState<GameState>>,
    mut status: Query<&mut Text, With<MenuStatus>>,
    shelter: crate::shelter::Scene,
    benches: Query<Entity, With<Workbench>>,
    bags: Query<Entity, With<Bag>>,
    hud: Res<Hud>,
) {
    match saves.load() {
        Some(loaded) => {
            *inv = loaded.inventory;
            *reserves = loaded.reserves;
            *crafting = Default::default();
            *stats = loaded.stats;
            let (mut clock, mut survival_clock) = clocks;
            *clock = loaded.clock;
            *survival_clock = SurvivalClock::default();
            let lim = WORLD_HALF - PLAYER_R - 8.0;
            let p = loaded
                .player_position
                .clamp(Vec2::splat(-lim), Vec2::splat(lim));
            player.translation.x = p.x;
            player.translation.y = p.y;
            shelter.restore(&mut commands, &hud, &loaded.shelter);
            restore_workbenches(&mut commands, &benches, &hud, loaded.workbenches);
            restore_bags(&mut commands, &bags, &hud, loaded.bags);
            next.set(GameState::Playing);
        }
        None => {
            if let Ok(mut t) = status.single_mut() {
                **t = "No save found".to_string();
            }
        }
    }
}

fn on_save(
    _: On<Activate>,
    inv: Res<Inventory>,
    stats: Res<Stats>,
    clock: Res<WorldClock>,
    saves: Res<RunSaves>,
    reserves: Res<crate::reserves::Reserves>,
    player: Single<&Transform, With<Player>>,
    shelter: crate::shelter::Scene,
    benches: Query<&Transform, With<Workbench>>,
    bags: Query<(&Transform, &Bag)>,
    mut status: Query<&mut Text, With<MenuStatus>>,
) {
    let msg = match saves.save(
        &inv,
        &reserves,
        player.translation.truncate(),
        &stats,
        *clock,
        shelter.save(),
        benches.iter().map(|bench| bench.translation.truncate()),
        bags.iter()
            .map(|(tf, bag)| (tf.translation.truncate(), bag)),
    ) {
        Ok(_) => "Saved!",
        Err(_) => "Save failed (IO error)",
    };
    if let Ok(mut t) = status.single_mut() {
        **t = msg.to_string();
    }
}

fn on_load(
    _: On<Activate>,
    mut commands: Commands,
    mut inv: ResMut<Inventory>,
    mut crafting: ResMut<crate::crafting::Crafting>,
    mut stats: ResMut<Stats>,
    clocks: (ResMut<WorldClock>, ResMut<SurvivalClock>),
    mut reserves: ResMut<crate::reserves::Reserves>,
    mut saves: ResMut<RunSaves>,
    mut player: Single<&mut Transform, With<Player>>,
    mut status: Query<&mut Text, With<MenuStatus>>,
    shelter: crate::shelter::Scene,
    benches: Query<Entity, With<Workbench>>,
    bags: Query<Entity, With<Bag>>,
    hud: Res<Hud>,
) {
    match saves.load() {
        Some(loaded) => {
            *inv = loaded.inventory;
            *reserves = loaded.reserves;
            *crafting = Default::default();
            *stats = loaded.stats;
            let (mut clock, mut survival_clock) = clocks;
            *clock = loaded.clock;
            *survival_clock = SurvivalClock::default();
            let lim = WORLD_HALF - PLAYER_R - 8.0;
            let p = loaded
                .player_position
                .clamp(Vec2::splat(-lim), Vec2::splat(lim));
            player.translation.x = p.x;
            player.translation.y = p.y;
            shelter.restore(&mut commands, &hud, &loaded.shelter);
            restore_workbenches(&mut commands, &benches, &hud, loaded.workbenches);
            restore_bags(&mut commands, &bags, &hud, loaded.bags);
            if let Ok(mut t) = status.single_mut() {
                **t = "Loaded!".to_string();
            }
        }
        None => {
            if let Ok(mut t) = status.single_mut() {
                **t = "No save found".to_string();
            }
        }
    }
}

fn restore_bags(
    commands: &mut Commands,
    existing: &Query<Entity, With<Bag>>,
    hud: &Hud,
    saved: Vec<(Vec2, Bag)>,
) {
    for entity in existing {
        commands.entity(entity).despawn();
    }
    for (pos, bag) in saved {
        bag.spawn(commands, hud, pos);
    }
}

fn restore_workbenches(
    commands: &mut Commands,
    benches: &Query<Entity, With<Workbench>>,
    hud: &Hud,
    positions: Vec<Vec2>,
) {
    for entity in benches {
        commands.entity(entity).despawn();
    }
    for position in positions {
        Workbench::spawn(commands, position, hud.workbench.clone());
    }
}

fn on_quit(_: On<Activate>, mut commands: Commands) {
    commands.write_message(AppExit::Success);
}
