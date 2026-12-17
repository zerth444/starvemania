use crate::{
    hud::Notice,
    inventory::{Inventory, Stack},
    visuals::{rgb, sd_capsule, sprite_polygon, Canvas, Hud},
};
use bevy::prelude::*;
use std::time::Duration;
pub(crate) const LIFETIME: Duration = Duration::from_secs(300);

pub(crate) const FULL: &str = "No space in inventory for loot";
pub(crate) const RADIUS: f32 = 16.0;

#[derive(Component)]
pub(crate) struct Bag {
    pub(crate) items: Vec<Stack>,
    pub(crate) hits: u8,
    pub(crate) remaining: Duration,
}

impl Bag {
    pub(crate) fn new(items: Vec<Stack>) -> Self {
        Self {
            items,
            hits: 0,
            remaining: LIFETIME,
        }
    }

    pub(crate) fn spawn(self, commands: &mut Commands, hud: &Hud, pos: Vec2) {
        commands.spawn((
            Sprite {
                image: hud.bag.clone(),
                custom_size: Some(Vec2::splat(40.)),
                ..default()
            },
            Transform::from_translation(pos.extend(9.8 - pos.y * 0.001)),
            self,
        ));
    }

    // Keep an opened bag available for retry when only part of its loot fit.
    pub(crate) fn strike(&mut self, inventory: &mut Inventory, notice: &mut Notice) -> bool {
        self.hits = (self.hits + 1).min(3);
        if self.hits < 3 {
            return false;
        }
        self.items
            .retain(|stack| !inventory.add(stack.kind, stack.n));
        if !self.items.is_empty() {
            notice.show(FULL);
        }
        self.items.is_empty()
    }
}

fn opacity(seconds: f32) -> f32 {
    let fade = 0.4 + 0.6 * (seconds / 30.).clamp(0., 1.);
    if seconds < 5. {
        fade * (0.5 - 0.5 * (seconds * std::f32::consts::TAU * 2.).cos())
    } else {
        fade
    }
}

pub(crate) fn expire(
    mut commands: Commands,
    time: Res<Time>,
    mut bags: Query<(Entity, &mut Bag, &mut Sprite)>,
) {
    for (id, mut bag, mut sprite) in &mut bags {
        // Only strikes should trigger the impact animation.
        let bag = bag.bypass_change_detection();
        bag.remaining = bag.remaining.saturating_sub(time.delta());
        if bag.remaining.is_zero() {
            commands.entity(id).despawn();
        } else if bag.remaining <= Duration::from_secs(30) {
            sprite.color = Color::srgba(1., 1., 1., opacity(bag.remaining.as_secs_f32()));
        }
    }
}

// Short squash on impact, without shifting the ground position or hitbox.
pub(crate) fn feedback(time: Res<Time>, mut bags: Query<(Ref<Bag>, &mut Transform)>) {
    for (bag, mut tf) in &mut bags {
        if bag.is_changed() && !bag.is_added() {
            tf.scale = Vec3::new(1.13, 0.84, 1.);
        } else if tf.scale != Vec3::ONE {
            let scale = tf
                .scale
                .lerp(Vec3::ONE, 1. - (-18. * time.delta_secs()).exp());
            tf.scale = if scale.distance_squared(Vec3::ONE) < 0.000001 {
                Vec3::ONE
            } else {
                scale
            };
        }
    }
}

pub(crate) fn image() -> Image {
    let mut art = Canvas::new(96);
    let shape = |p| {
        sprite_polygon(
            p,
            &[
                (29., 9.),
                (41., 12.),
                (51., 7.),
                (65., 10.),
                (59., 28.),
                (74., 43.),
                (82., 61.),
                (79., 74.),
                (69., 82.),
                (50., 86.),
                (29., 83.),
                (17., 76.),
                (14., 62.),
                (21., 45.),
                (36., 28.),
            ],
        )
    };
    art.paint(rgb(0x482F25, 1.), |p| shape(p) - 3.);
    art.paint(rgb(0xA66438, 1.), shape);
    art.paint(rgb(0xD59453, 1.), |p| {
        shape(p).max(((p - Vec2::new(44., 44.)) / Vec2::new(31., 32.)).length() * 31. - 31.)
    });
    art.paint(rgb(0xEFB56B, 1.), |p| {
        sd_capsule(p, Vec2::new(29., 56.), Vec2::new(36., 45.), 4.)
    });
    for (a, b) in [
        ((39., 28.), (34., 38.)),
        ((54., 27.), (58., 38.)),
        ((45., 24.), (43., 16.)),
    ] {
        art.paint(rgb(0x884A2F, 1.), |p| sd_capsule(p, a.into(), b.into(), 2.));
    }
    for (radius, color) in [(5.8, 0x563323), (3., 0xFFCE73)] {
        for (a, b) in [((58., 28.), (71., 36.)), ((35., 29.), (60., 27.))] {
            art.paint(rgb(color, 1.), |p| {
                sd_capsule(p, a.into(), b.into(), radius)
            });
        }
    }
    art.into_image()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bags_fade_blink_and_expire_in_game_time() {
        let mut world = World::new();
        world.init_resource::<Time>();
        let id = world.spawn((Bag::new(vec![]), Sprite::default())).id();
        let step = |world: &mut World, ms| {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(ms));
            world.run_system_cached(expire).unwrap();
            world.get::<Sprite>(id).map(|sprite| sprite.color.alpha())
        };
        assert_eq!(step(&mut world, 270000), Some(1.));
        assert!((step(&mut world, 15000).unwrap() - 0.7).abs() < 0.001);
        assert!(step(&mut world, 10250).unwrap() > 0.4);
        assert!(step(&mut world, 250).unwrap() < 0.01);
        assert!(step(&mut world, 250).unwrap() > 0.4);
        assert_eq!(step(&mut world, 4250), None);
    }
}
