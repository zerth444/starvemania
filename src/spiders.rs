use crate::{
    hud::DAMAGE_FLASH_COLOR,
    player::Player,
    visuals::{rgb, sd_capsule, sprite_polygon, Canvas, Hud},
};
use bevy::prelude::*;

const ROOT_SECONDS: f32 = 1.5;

#[derive(Component)]
pub(crate) struct Web(f32);

pub(crate) fn bind_player(commands: &mut Commands, hud: &Hud, player: &Transform) {
    commands.spawn((
        Web(ROOT_SECONDS),
        Sprite {
            image: hud.web.clone(),
            custom_size: Some(Vec2::splat(87.)),
            ..default()
        },
        Transform::from_translation(player.translation + Vec3::Z * 0.08)
            .with_scale(Vec3::splat(0.55)),
    ));
}

pub(crate) fn update_webs(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<&Transform, With<Player>>,
    mut webs: Query<(Entity, &mut Web, &mut Transform, &mut Sprite), Without<Player>>,
) {
    for (entity, mut web, mut tf, mut sprite) in &mut webs {
        web.0 -= time.delta_secs();
        if web.0 <= 0. {
            commands.entity(entity).despawn();
            continue;
        }
        tf.translation = player.translation + Vec3::Z * 0.08;
        let progress = ((ROOT_SECONDS - web.0) / 0.12).min(1.);
        tf.scale = Vec3::splat(0.55 + 0.45 * progress);
        sprite.color = Color::srgba(1., 1., 1., 0.88 * (web.0 / 0.25).min(1.));
    }
}

pub(crate) fn web_image() -> Image {
    let mut art = Canvas::new(96);
    // Fold into a half-sector. Each strand bows inward between two spokes.
    let net = |p: Vec2| {
        let q = (p - Vec2::splat(48.)).abs();
        let q = Vec2::new(q.x.max(q.y), q.x.min(q.y));
        let b = Vec2::from_angle(std::f32::consts::FRAC_PI_4);
        let mut d = sd_capsule(q, Vec2::ZERO, Vec2::X * 44., 0.).min(sd_capsule(
            q,
            Vec2::ZERO,
            b * 44.,
            0.,
        ));
        for r in [15., 27., 39.] {
            let mid = Vec2::from_angle(std::f32::consts::FRAC_PI_8) * (r * 0.81);
            d = d
                .min(sd_capsule(q, Vec2::X * r, mid, 0.))
                .min(sd_capsule(q, mid, b * r, 0.));
        }
        d
    };
    art.paint(rgb(0x243849, 0.74), |p| net(p) - 2.5);
    art.paint(rgb(0xD6EBF3, 1.), |p| net(p) - 1.5);
    art.into_image()
}

pub(crate) fn spider_image(flash: f32) -> Image {
    let mut art = Canvas::new(108);
    let center = Vec2::splat(54.);
    let mirror = |p: Vec2| {
        let q = p - center;
        Vec2::new(q.x, q.y.abs())
    };
    let tint = |hex| {
        let [r, g, b, _] = rgb(hex, 1.);
        let c = Color::srgb(r, g, b)
            .mix(&DAMAGE_FLASH_COLOR, flash)
            .to_srgba();
        [c.red, c.green, c.blue, 1.]
    };
    let legs = |p| {
        let q = mirror(p);
        let mut d = f32::MAX;
        for (root, knee, tip) in [
            (-7., (-24., 23.), (-39., 33.)),
            (0., (-10., 30.), (-12., 43.)),
            (7., (12., 30.), (17., 44.)),
            (14., (29., 21.), (42., 26.)),
        ] {
            let joint = Vec2::from(knee);
            d = d
                .min(sd_capsule(q, Vec2::new(root, 6.), joint, 3.8))
                .min(sd_capsule(q, joint, Vec2::from(tip), 3.1));
        }
        d
    };
    art.paint(rgb(0x180F21, 1.), |p| legs(p) - 1.8);
    art.paint(tint(0x49314D), legs);
    for (x, r, color) in [(-9., 24., 0x302339), (18., 15., 0x39283F)] {
        let circle = |p: Vec2| (p - center - Vec2::X * x).length() - r;
        art.paint(rgb(0x170F20, 1.), |p| circle(p) - 2.5);
        art.paint(tint(color), circle);
    }
    art.paint(tint(0xDC4057), |p| {
        sprite_polygon(
            mirror(p),
            &[(-21., 8.), (-8., 3.), (1., 9.), (1., 0.), (-21., 0.)],
        )
    });
    art.paint(rgb(0xEBDBC9, 1.), |p| {
        sprite_polygon(mirror(p), &[(30., 4.), (31., 10.), (39., 4.)])
    });
    for (x, y, r) in [(23., 5.5, 4.), (16., 10., 2.2)] {
        art.paint(rgb(0xFF5266, 1.), |p| {
            mirror(p).distance(Vec2::new(x, y)) - r
        });
        art.paint(rgb(0xFFF0E1, 1.), |p| {
            mirror(p).distance(Vec2::new(x + 0.7, y)) - r * 0.44
        });
    }
    art.into_image()
}
