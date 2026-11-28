use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::player::Player;
use crate::settings::Settings;

const CAMERA_LAG: f32 = 3.0;

pub(crate) const ZOOM_MIN: f32 = 0.55; // масштаб проекции: меньше = ближе
pub(crate) const ZOOM_MAX: f32 = 1.6; // больше = дальше
const ZOOM_STEP: f32 = 0.12; // сила одного щелчка колеса
const ZOOM_SMOOTH: f32 = 9.0; // скорость плавного перехода

/// Целевой масштаб камеры (1.0 = обычный).
#[derive(Resource)]
pub(crate) struct CameraZoom(pub(crate) f32);

pub(crate) fn setup_camera(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    zoom: Res<CameraZoom>,
) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scale: zoom.0,
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_translation(player.translation.truncate().extend(0.0)),
    ));
}

pub(crate) fn camera_follow(
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Player>)>,
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
    time: Res<Time>,
    settings: Res<Settings>,
) {
    if settings.fixed_camera {
        // фиксированная камера: жёстко привязана к игроку, без отставания
        camera.translation.x = player.translation.x;
        camera.translation.y = player.translation.y;
        return;
    }
    let target = Vec3::new(
        player.translation.x,
        player.translation.y,
        camera.translation.z,
    );
    camera
        .translation
        .smooth_nudge(&target, CAMERA_LAG, time.delta_secs());
}

/// Ctrl + колесо мыши: плавный зум камеры в пределах ZOOM_MIN..ZOOM_MAX.
/// При фиксированной камере колесо отключено, расстояние берётся из настроек.
pub(crate) fn camera_zoom(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    mut zoom: ResMut<CameraZoom>,
    mut settings: ResMut<Settings>,
    time: Res<Time>,
    proj: Single<&mut Projection, With<Camera2d>>,
) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let fixed = settings.fixed_camera;
    let mut wheel_used = false;
    for ev in wheel.read() {
        if !ctrl || fixed {
            continue;
        }
        let step = match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y / 40.0,
        };
        // колесо вверх — приблизить, вниз — отдалить
        zoom.0 = (zoom.0 * (-step * ZOOM_STEP).exp()).clamp(ZOOM_MIN, ZOOM_MAX);
        wheel_used = true;
    }
    if fixed {
        let d = settings.camera_distance.clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom.0 - d).abs() > f32::EPSILON {
            zoom.0 = d;
        }
    } else if wheel_used {
        // запоминаем расстояние, выставленное колесом, чтобы оно было видно в настройках
        settings.camera_distance = zoom.0;
    }
    let mut proj = proj.into_inner();
    if let Projection::Orthographic(o) = &mut *proj {
        if (o.scale - zoom.0).abs() > 0.0005 {
            let k = 1.0 - (-ZOOM_SMOOTH * time.delta_secs()).exp();
            o.scale += (zoom.0 - o.scale) * k;
        }
    }
}
