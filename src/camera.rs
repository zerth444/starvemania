use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::player::Player;
use crate::settings::Settings;

const CAMERA_LAG: f32 = 3.0;

pub(crate) const ZOOM_MIN: f32 = 0.55; // масштаб проекции: меньше = ближе
pub(crate) const ZOOM_MAX: f32 = 1.6; // больше = дальше
const ZOOM_STEP: f32 = 0.12; // сила одного щелчка колеса
const ZOOM_SMOOTH: f32 = 9.0; // скорость плавного перехода
const DEFAULT_ZOOM_SCALE: f32 = 0.70;

/// Целевой масштаб камеры (1.0 = обычный).
#[derive(Resource, PartialEq)]
pub(crate) struct CameraZoom(pub(crate) f32);

impl Default for CameraZoom {
    fn default() -> Self {
        Self(DEFAULT_ZOOM_SCALE)
    }
}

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
) {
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
/// При блокировке сохраняется текущий масштаб проекции.
pub(crate) fn camera_zoom(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    mut zoom: ResMut<CameraZoom>,
    settings: Res<Settings>,
    time: Res<Time>,
    proj: Single<&mut Projection, With<Camera2d>>,
) {
    let mut projection = proj.into_inner();
    let Projection::Orthographic(camera) = &mut *projection else {
        return;
    };
    if settings.lock_zoom {
        wheel.clear();
        zoom.set_if_neq(CameraZoom(camera.scale));
        return;
    }
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    for ev in wheel.read() {
        if !ctrl {
            continue;
        }
        let step = match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y / 40.0,
        };
        // колесо вверх — приблизить, вниз — отдалить
        zoom.0 = (zoom.0 * (-step * ZOOM_STEP).exp()).clamp(ZOOM_MIN, ZOOM_MAX);
    }
    if (camera.scale - zoom.0).abs() > 0.0005 {
        let k = 1.0 - (-ZOOM_SMOOTH * time.delta_secs()).exp();
        camera.scale += (zoom.0 - camera.scale) * k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::touch::TouchPhase;
    use std::time::Duration;

    #[test]
    fn zoom_lock_freezes_current_scale_and_discards_wheel_input() {
        let mut world = World::new();
        world.init_resource::<Messages<MouseWheel>>();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::ControlLeft);
        world.insert_resource(keys);
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_millis(100));
        world.insert_resource(time);
        let camera = world
            .spawn((
                Camera2d,
                Projection::Orthographic(OrthographicProjection {
                    scale: CameraZoom::default().0,
                    ..OrthographicProjection::default_2d()
                }),
            ))
            .id();
        world.insert_resource(CameraZoom(1.0));
        world.insert_resource(Settings {
            lock_zoom: true,
            ..default()
        });
        let scroll = MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: 1.0,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        };
        world.write_message(scroll);
        world.run_system_cached(camera_zoom).unwrap();
        assert_eq!(world.resource::<CameraZoom>().0, CameraZoom::default().0);

        world.resource_mut::<Settings>().lock_zoom = false;
        world.run_system_cached(camera_zoom).unwrap();
        assert_eq!(world.resource::<CameraZoom>().0, CameraZoom::default().0);
        world.write_message(scroll);
        world.run_system_cached(camera_zoom).unwrap();
        let Projection::Orthographic(projection) = world.get::<Projection>(camera).unwrap() else {
            panic!("Expected an orthographic camera");
        };
        assert!(projection.scale < CameraZoom::default().0);
    }
}
