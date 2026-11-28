//! Настройки: оверлей с информацией (FPS и т.д.), ограничитель FPS, VSync,
//! фиксированная камера и расстояние до неё. Экран настроек открывается из главного меню.

use std::time::{Duration, Instant};

use bevy::ecs::observer::IntoEntityObserver;
use bevy::picking::events::{PointerOut, PointerOver};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource};
use bevy::ui_widgets::{
    Activate, Button as UiButton, Slider, SliderPrecision, SliderRange, SliderStep, SliderThumb,
    SliderValue, TrackClick, ValueChange,
};
use bevy::window::PresentMode;

use crate::camera::{CameraZoom, ZOOM_MAX, ZOOM_MIN};
use crate::player::Player;
use crate::visuals::{Hud, HUD_FONT};
use crate::GameState;

const SETTINGS_FILE: &str = "starvemania_settings.txt";

/// Ползунок FPS: от CAP_MIN до CAP_MAX; крайнее правое положение = без ограничения (0).
const CAP_MIN: f32 = 30.0;
const CAP_MAX: f32 = 250.0;
/// Шаг ползунка расстояния камеры.
const DIST_STEP: f32 = 0.05;
const SLIDER_W: f32 = 320.0;
const SLIDER_H: f32 = 30.0;
const THUMB_W: f32 = 18.0;
const OVERLAY_REFRESH: f32 = 0.25; // как часто пересчитывать FPS, сек

const BTN_NORMAL: Color = Color::srgba(1.0, 1.0, 1.0, 0.10);
const BTN_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);

/// Куда вернуться с экрана настроек: в главное меню или в паузу.
#[derive(Resource, Default)]
pub(crate) struct SettingsReturn(pub(crate) GameState);

#[derive(Resource, Clone, PartialEq)]
pub(crate) struct Settings {
    pub(crate) show_fps: bool,
    pub(crate) show_frame_ms: bool,
    pub(crate) show_coords: bool,
    pub(crate) show_zoom: bool,
    /// 0 = без ограничения.
    pub(crate) fps_cap: u32,
    pub(crate) vsync: bool,
    /// Жёстко привязанная к игроку камера (без плавного отставания), колесо зума отключено.
    pub(crate) fixed_camera: bool,
    /// Масштаб камеры: меньше = ближе, больше = дальше.
    pub(crate) camera_distance: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_fps: false,
            show_frame_ms: false,
            show_coords: false,
            show_zoom: false,
            fps_cap: 0,
            vsync: true,
            fixed_camera: false,
            camera_distance: 0.70,
        }
    }
}

impl Settings {
    pub(crate) fn load() -> Self {
        let mut s = Self::default();
        if let Ok(text) = std::fs::read_to_string(SETTINGS_FILE) {
            for line in text.lines() {
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                let (k, v) = (k.trim(), v.trim());
                let flag = v == "1";
                match k {
                    "show_fps" => s.show_fps = flag,
                    "show_frame_ms" => s.show_frame_ms = flag,
                    "show_coords" => s.show_coords = flag,
                    "show_zoom" => s.show_zoom = flag,
                    "vsync" => s.vsync = flag,
                    "fixed_camera" => s.fixed_camera = flag,
                    "fps_cap" => {
                        if let Ok(n) = v.parse::<u32>() {
                            s.fps_cap = n;
                        }
                    }
                    "camera_distance" => {
                        if let Ok(d) = v.parse::<f32>() {
                            s.camera_distance = d.clamp(ZOOM_MIN, ZOOM_MAX);
                        }
                    }
                    _ => {}
                }
            }
        }
        s
    }

    fn save(&self) {
        let b = |v: bool| if v { 1 } else { 0 };
        let out = format!(
            "show_fps={}\nshow_frame_ms={}\nshow_coords={}\nshow_zoom={}\nfps_cap={}\nvsync={}\nfixed_camera={}\ncamera_distance={:.2}\n",
            b(self.show_fps),
            b(self.show_frame_ms),
            b(self.show_coords),
            b(self.show_zoom),
            self.fps_cap,
            b(self.vsync),
            b(self.fixed_camera),
            self.camera_distance
        );
        let _ = std::fs::write(SETTINGS_FILE, out);
    }

    pub(crate) fn overlay_rows(&self) -> usize {
        [
            self.show_fps,
            self.show_frame_ms,
            self.show_coords,
            self.show_zoom,
        ]
        .into_iter()
        .filter(|enabled| *enabled)
        .count()
    }
}

// ---------------------------------------------------------------- ограничитель FPS

#[derive(Resource)]
pub(crate) struct FrameLimiter {
    last: Instant,
}

impl Default for FrameLimiter {
    fn default() -> Self {
        Self {
            last: Instant::now(),
        }
    }
}

/// Запускается в конце кадра (Last): если кадр вышел быстрее лимита — ждём остаток.
pub(crate) fn limit_frame_rate(settings: Res<Settings>, mut limiter: ResMut<FrameLimiter>) {
    if settings.fps_cap > 0 {
        let target = Duration::from_secs_f64(1.0 / settings.fps_cap as f64);
        let deadline = limiter.last + target;
        let now = Instant::now();
        if now < deadline {
            let left = deadline - now;
            // sleep неточный, поэтому последнюю миллисекунду дожидаемся активно
            if left > Duration::from_millis(2) {
                std::thread::sleep(left - Duration::from_millis(1));
            }
            while Instant::now() < deadline {
                std::hint::spin_loop();
            }
        }
    }
    limiter.last = Instant::now();
}

/// Применяет VSync к окну при изменении настроек.
pub(crate) fn apply_window_settings(settings: Res<Settings>, mut window: Single<&mut Window>) {
    let want = if settings.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    if window.present_mode != want {
        window.present_mode = want;
    }
}

// ---------------------------------------------------------------- оверлей

#[derive(Component)]
pub(crate) struct InfoOverlay;

#[derive(Resource, Default)]
pub(crate) struct FrameStats {
    acc: f32,
    frames: u32,
    fps: f32,
    ms: f32,
}

pub(crate) fn setup_overlay(mut commands: Commands, hud: Res<Hud>) {
    commands.spawn((
        InfoOverlay,
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            left: px(8),
            padding: UiRect::axes(px(10), px(6)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.40)),
        Text::new(""),
        TextFont {
            font: FontSource::Handle(hud.font.clone()),
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 1.0, 0.92)),
        Visibility::Hidden,
        GlobalZIndex(300),
        Pickable::IGNORE,
    ));
}

/// Работает во всех состояниях (меню, игра), чтобы счётчик был виден всегда.
pub(crate) fn update_overlay(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut stats: ResMut<FrameStats>,
    player: Query<&Transform, With<Player>>,
    camera: Query<&Projection, With<Camera2d>>,
    mut overlay: Query<(&mut Text, &mut Visibility), With<InfoOverlay>>,
) {
    stats.acc += time.delta_secs();
    stats.frames += 1;
    if stats.acc >= OVERLAY_REFRESH {
        stats.fps = stats.frames as f32 / stats.acc;
        stats.ms = stats.acc / stats.frames as f32 * 1000.0;
        stats.acc = 0.0;
        stats.frames = 0;
    }

    let mut lines: Vec<String> = Vec::new();
    if settings.show_fps {
        lines.push(format!("FPS: {:.0}", stats.fps));
    }
    if settings.show_frame_ms {
        lines.push(format!("Frame: {:.1} ms", stats.ms));
    }
    if settings.show_coords {
        if let Ok(tf) = player.single() {
            lines.push(format!(
                "X: {:.0}  Y: {:.0}",
                tf.translation.x, tf.translation.y
            ));
        }
    }
    if settings.show_zoom {
        if let Ok(Projection::Orthographic(projection)) = camera.single() {
            lines.push(format!("Zoom: {:.0}%", 100.0 / projection.scale));
        }
    }

    let Ok((mut text, mut vis)) = overlay.single_mut() else {
        return;
    };
    let want_vis = if lines.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    if *vis != want_vis {
        *vis = want_vis;
    }
    let s = lines.join("\n");
    if **text != s {
        **text = s;
    }
}

// ---------------------------------------------------------------- экран настроек

#[derive(Component, Clone, Copy)]
pub(crate) enum SettingLabel {
    Fps,
    FrameMs,
    Coords,
    Zoom,
    Cap,
    Vsync,
    Fixed,
    Distance,
}

fn on_off(v: bool) -> &'static str {
    if v {
        "On"
    } else {
        "Off"
    }
}

fn label_text(kind: SettingLabel, s: &Settings) -> String {
    match kind {
        SettingLabel::Fps => format!("Show FPS: {}", on_off(s.show_fps)),
        SettingLabel::FrameMs => format!("Show frame time: {}", on_off(s.show_frame_ms)),
        SettingLabel::Coords => format!("Show position: {}", on_off(s.show_coords)),
        SettingLabel::Zoom => format!("Show zoom: {}", on_off(s.show_zoom)),
        SettingLabel::Cap => {
            if s.fps_cap == 0 {
                "FPS limit: Unlimited".to_string()
            } else {
                format!("FPS limit: {}", s.fps_cap)
            }
        }
        SettingLabel::Vsync => format!("VSync: {}", on_off(s.vsync)),
        SettingLabel::Fixed => format!("Fixed camera: {}", on_off(s.fixed_camera)),
        SettingLabel::Distance => format!("Camera distance: {:.2}", s.camera_distance),
    }
}

pub(crate) fn spawn_settings_menu(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    settings: Res<Settings>,
) {
    let font = fonts.add(Font::from_bytes(HUD_FONT.to_vec()));
    commands
        .spawn((
            DespawnOnExit(GameState::Settings),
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
                row_gap: px(10),
                ..default()
            },
            BackgroundColor(Color::srgb(0.05, 0.11, 0.07)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("Settings"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(52.0),
                    ..default()
                },
                TextColor(Color::srgb(0.90, 0.97, 0.94)),
                Node {
                    margin: UiRect::bottom(px(14)),
                    ..default()
                },
            ));

            let s = &*settings;
            setting_button(p, SettingLabel::Fps, s, &font, 360.0, on_toggle_fps);
            setting_button(
                p,
                SettingLabel::FrameMs,
                s,
                &font,
                360.0,
                on_toggle_frame_ms,
            );
            p.spawn(Node {
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                setting_button(row, SettingLabel::Coords, s, &font, 176.0, on_toggle_coords);
                setting_button(row, SettingLabel::Zoom, s, &font, 176.0, on_toggle_zoom);
            });
            slider_group(p, SettingLabel::Cap, SliderKind::Cap, s, &font);
            setting_button(p, SettingLabel::Vsync, s, &font, 360.0, on_toggle_vsync);
            setting_button(p, SettingLabel::Fixed, s, &font, 360.0, on_toggle_fixed);

            slider_group(p, SettingLabel::Distance, SliderKind::Distance, s, &font);

            p.spawn(Node {
                margin: UiRect::top(px(10)),
                ..default()
            })
            .with_children(|row| {
                plain_button(row, "Back", &font, 240.0, on_back);
            });
        });
}

/// Подписи кнопок обновляются, когда меняются настройки.
pub(crate) fn refresh_setting_labels(
    settings: Res<Settings>,
    mut labels: Query<(&mut Text, &SettingLabel)>,
) {
    for (mut t, kind) in &mut labels {
        **t = label_text(*kind, &settings);
    }
}

fn button_node(width: f32) -> Node {
    Node {
        width: px(width),
        height: px(44),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(px(10)),
        ..default()
    }
}

fn setting_button<M>(
    parent: &mut ChildSpawnerCommands<'_>,
    kind: SettingLabel,
    settings: &Settings,
    font: &Handle<Font>,
    width: f32,
    on_click: impl IntoEntityObserver<M>,
) {
    parent
        .spawn((UiButton, button_node(width), BackgroundColor(BTN_NORMAL)))
        .observe(on_click)
        .observe(on_over)
        .observe(on_out)
        .with_children(|b| {
            b.spawn((
                Text::new(label_text(kind, settings)),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
                kind,
            ));
        });
}

fn plain_button<M>(
    parent: &mut ChildSpawnerCommands<'_>,
    label: &str,
    font: &Handle<Font>,
    width: f32,
    on_click: impl IntoEntityObserver<M>,
) {
    parent
        .spawn((UiButton, button_node(width), BackgroundColor(BTN_NORMAL)))
        .observe(on_click)
        .observe(on_over)
        .observe(on_out)
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
            ));
        });
}

fn on_over(over: On<PointerOver>, mut commands: Commands) {
    commands
        .entity(over.entity)
        .insert(BackgroundColor(BTN_HOVER));
}

fn on_out(out: On<PointerOut>, mut commands: Commands) {
    commands
        .entity(out.entity)
        .insert(BackgroundColor(BTN_NORMAL));
}

// ---- обработчики кнопок

fn on_toggle_fps(_: On<Activate>, mut s: ResMut<Settings>) {
    s.show_fps = !s.show_fps;
    s.save();
}

fn on_toggle_frame_ms(_: On<Activate>, mut s: ResMut<Settings>) {
    s.show_frame_ms = !s.show_frame_ms;
    s.save();
}

fn on_toggle_coords(_: On<Activate>, mut s: ResMut<Settings>) {
    s.show_coords = !s.show_coords;
    s.save();
}

fn on_toggle_zoom(_: On<Activate>, mut s: ResMut<Settings>) {
    s.show_zoom = !s.show_zoom;
    s.save();
}

fn on_toggle_vsync(_: On<Activate>, mut s: ResMut<Settings>) {
    s.vsync = !s.vsync;
    s.save();
}

fn on_toggle_fixed(_: On<Activate>, mut s: ResMut<Settings>) {
    s.fixed_camera = !s.fixed_camera;
    s.save();
}

fn on_cap_slider(change: On<ValueChange<f32>>, mut s: ResMut<Settings>) {
    let v = change.value.round();
    s.fps_cap = if v >= CAP_MAX {
        0
    } else {
        v.max(CAP_MIN) as u32
    };
}

fn on_dist_slider(
    change: On<ValueChange<f32>>,
    mut s: ResMut<Settings>,
    mut zoom: ResMut<CameraZoom>,
) {
    let d = ((change.value / DIST_STEP).round() * DIST_STEP).clamp(ZOOM_MIN, ZOOM_MAX);
    s.camera_distance = d;
    zoom.0 = d;
}

/// Сохраняем настройки при выходе с экрана (ползунки во время перетаскивания не пишут файл).
pub(crate) fn save_settings_on_exit(settings: Res<Settings>) {
    settings.save();
}

fn on_back(_: On<Activate>, back: Res<SettingsReturn>, mut next: ResMut<NextState<GameState>>) {
    next.set(back.0);
}

// ---- ползунки

#[derive(Component, Clone, Copy)]
pub(crate) enum SliderKind {
    Cap,
    Distance,
}

#[derive(Component)]
pub(crate) struct FillOf(SliderKind);
#[derive(Component)]
pub(crate) struct ThumbOf(SliderKind);

fn slider_range(kind: SliderKind) -> (f32, f32) {
    match kind {
        SliderKind::Cap => (CAP_MIN, CAP_MAX),
        SliderKind::Distance => (ZOOM_MIN, ZOOM_MAX),
    }
}

fn slider_value(kind: SliderKind, s: &Settings) -> f32 {
    match kind {
        SliderKind::Cap => {
            if s.fps_cap == 0 {
                CAP_MAX
            } else {
                (s.fps_cap as f32).clamp(CAP_MIN, CAP_MAX)
            }
        }
        SliderKind::Distance => s.camera_distance.clamp(ZOOM_MIN, ZOOM_MAX),
    }
}

/// Положение ползунка (px от левого края) с учётом ширины бегунка.
fn thumb_left(kind: SliderKind, s: &Settings) -> f32 {
    let (lo, hi) = slider_range(kind);
    let t = ((slider_value(kind, s) - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * (SLIDER_W - THUMB_W)
}

fn slider_group(
    parent: &mut ChildSpawnerCommands<'_>,
    label: SettingLabel,
    kind: SliderKind,
    s: &Settings,
    font: &Handle<Font>,
) {
    let (lo, hi) = slider_range(kind);
    let left = thumb_left(kind, s);
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(2),
            ..default()
        })
        .with_children(|g| {
            g.spawn((
                Text::new(label_text(label, s)),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
                label,
            ));

            let mut slider = g.spawn((
                Slider {
                    track_click: TrackClick::Snap,
                    ..default()
                },
                SliderValue(slider_value(kind, s)),
                SliderRange::new(lo, hi),
                match kind {
                    SliderKind::Cap => SliderStep(1.0),
                    SliderKind::Distance => SliderStep(DIST_STEP),
                },
                match kind {
                    SliderKind::Cap => SliderPrecision(0),
                    SliderKind::Distance => SliderPrecision(2),
                },
                kind,
                Node {
                    width: px(SLIDER_W),
                    height: px(SLIDER_H),
                    ..default()
                },
            ));
            slider.with_children(|t| {
                // рельса
                t.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(12),
                        width: px(SLIDER_W),
                        height: px(6),
                        border_radius: BorderRadius::all(px(3)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.18)),
                    Pickable::IGNORE,
                ));
                // заполненная часть
                t.spawn((
                    FillOf(kind),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(12),
                        width: px(left + THUMB_W * 0.5),
                        height: px(6),
                        border_radius: BorderRadius::all(px(3)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.30, 0.62, 0.64)),
                    Pickable::IGNORE,
                ));
                // бегунок
                t.spawn((
                    SliderThumb,
                    ThumbOf(kind),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(left),
                        top: px(2),
                        width: px(THUMB_W),
                        height: px(SLIDER_H - 4.0),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.90, 0.97, 0.94)),
                ));
            });
            match kind {
                SliderKind::Cap => slider.observe(on_cap_slider),
                SliderKind::Distance => slider.observe(on_dist_slider),
            };
        });
}

/// Двигает бегунок и заливку и обновляет SliderValue после изменения настроек.
pub(crate) fn refresh_sliders(
    settings: Res<Settings>,
    sliders: Query<(Entity, &SliderKind)>,
    mut fills: Query<(&FillOf, &mut Node), Without<ThumbOf>>,
    mut thumbs: Query<(&ThumbOf, &mut Node), Without<FillOf>>,
    mut commands: Commands,
) {
    for (e, kind) in &sliders {
        commands
            .entity(e)
            .insert(SliderValue(slider_value(*kind, &settings)));
    }
    for (f, mut n) in &mut fills {
        n.width = px(thumb_left(f.0, &settings) + THUMB_W * 0.5);
    }
    for (t, mut n) in &mut thumbs {
        n.left = px(thumb_left(t.0, &settings));
    }
}
