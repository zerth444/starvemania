use bevy::prelude::*;
use std::time::Duration;

use crate::inventory::Inventory;
use crate::world::ResourceKind;

pub(crate) const MAX_BERRIES: usize = 5;
const GROWTH_INTERVAL: Duration = Duration::from_secs(20);

#[derive(Component)]
pub(crate) struct BerryBush {
    ripe: usize,
    growth: Timer,
}

impl Default for BerryBush {
    fn default() -> Self {
        Self {
            ripe: MAX_BERRIES,
            growth: Timer::new(GROWTH_INTERVAL, TimerMode::Repeating),
        }
    }
}

impl BerryBush {
    pub(crate) fn has_berries(&self) -> bool {
        self.ripe > 0
    }

    pub(crate) fn harvest(&mut self, inventory: &mut Inventory) -> bool {
        if self.ripe == 0 || !inventory.add(ResourceKind::Berry, 1) {
            return false;
        }
        self.ripe -= 1;
        true
    }

    fn regrow(&mut self, delta: Duration) {
        if self.ripe == MAX_BERRIES {
            return;
        }
        self.growth.tick(delta);
        self.ripe += (self.growth.times_finished_this_tick() as usize).min(MAX_BERRIES - self.ripe);
        if self.ripe == MAX_BERRIES {
            self.growth.reset();
        }
    }
}

#[derive(Component)]
pub(crate) struct BushBerry(pub(crate) usize);

pub(crate) fn update_berry_bushes(
    time: Res<Time>,
    mut bushes: Query<(&mut BerryBush, &Children)>,
    mut berries: Query<(&BushBerry, &mut Visibility)>,
) {
    for (mut bush, children) in &mut bushes {
        bush.regrow(time.delta());
        for child in children.iter() {
            if let Ok((berry, mut visibility)) = berries.get_mut(child) {
                let next = if berry.0 < bush.ripe {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                visibility.set_if_neq(next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{Stack, HOTBAR_SLOTS};

    #[test]
    fn harvested_berries_disappear_and_regrow_to_five() {
        let mut world = World::new();
        world.insert_resource(Time::<()>::default());
        let bush = world
            .spawn(BerryBush::default())
            .with_children(|children| {
                for i in 0..MAX_BERRIES {
                    children.spawn((BushBerry(i), Visibility::Inherited));
                }
            })
            .id();
        let visible_berries = |world: &World| {
            world
                .get::<Children>(bush)
                .unwrap()
                .iter()
                .filter(|&entity| world.get::<Visibility>(entity) == Some(&Visibility::Inherited))
                .count()
        };
        let mut inventory = Inventory {
            slots: vec![
                Some(Stack {
                    kind: ResourceKind::Tree.into(),
                    n: 1,
                });
                HOTBAR_SLOTS
            ],
            ..default()
        };
        assert!(!world
            .get_mut::<BerryBush>(bush)
            .unwrap()
            .harvest(&mut inventory));
        assert_eq!(visible_berries(&world), MAX_BERRIES);
        inventory.slots[0] = None;
        for _ in 0..MAX_BERRIES {
            assert!(world
                .get_mut::<BerryBush>(bush)
                .unwrap()
                .harvest(&mut inventory));
        }
        assert!(!world
            .get_mut::<BerryBush>(bush)
            .unwrap()
            .harvest(&mut inventory));
        assert_eq!(inventory.slots[0].unwrap().n, MAX_BERRIES as u32);
        world.run_system_cached(update_berry_bushes).unwrap();
        assert_eq!(visible_berries(&world), 0);

        world.resource_mut::<Time>().advance_by(GROWTH_INTERVAL);
        world.run_system_cached(update_berry_bushes).unwrap();
        assert_eq!(visible_berries(&world), 1);
        world
            .resource_mut::<Time>()
            .advance_by(GROWTH_INTERVAL * 10);
        world.run_system_cached(update_berry_bushes).unwrap();
        assert_eq!(visible_berries(&world), MAX_BERRIES);
    }
}
