//! Выживание: здоровье, голод, холод и жажда.
//! Голод и жажда постепенно убывают; в воде жажда восполняется, но холод уходит.
//! Когда любая из шкал опускается до нуля, здоровье начинает падать.

use bevy::prelude::*;

use crate::hud::Notice;
use crate::lakes::Lakes;
use crate::player::{Player, PlayerTerrain};

pub(crate) const MAX_STAT: f32 = 100.0;

const NEEDS_INTERVAL: f32 = 3.0;
const HUNGER_DRAIN: f32 = 0.15; // единиц в секунду
const THIRST_DRAIN: f32 = 0.22;
const COLD_DRAIN_WATER: f32 = 2.0;
const COLD_RECOVER: f32 = 2.0;
const HP_DRAIN_PER_EMPTY: f32 = 2.5;
const HP_REGEN: f32 = 1.0;
const BERRY_HUNGER: f32 = 12.0;
const DRINK_RATE: f32 = 4.0;
const REGEN_THRESHOLD: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StatKind {
    Health,
    Hunger,
    Cold,
    Thirst,
}

impl StatKind {
    pub(crate) const ALL: [StatKind; 4] = [
        StatKind::Health,
        StatKind::Hunger,
        StatKind::Cold,
        StatKind::Thirst,
    ];

    pub(crate) const fn index(self) -> usize {
        match self {
            StatKind::Health => 0,
            StatKind::Hunger => 1,
            StatKind::Cold => 2,
            StatKind::Thirst => 3,
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stats {
    pub(crate) health: f32,
    pub(crate) hunger: f32,
    pub(crate) cold: f32,
    pub(crate) thirst: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            health: MAX_STAT,
            hunger: MAX_STAT,
            cold: MAX_STAT,
            thirst: MAX_STAT,
        }
    }
}

impl Stats {
    pub(crate) fn get(&self, kind: StatKind) -> f32 {
        match kind {
            StatKind::Health => self.health,
            StatKind::Hunger => self.hunger,
            StatKind::Cold => self.cold,
            StatKind::Thirst => self.thirst,
        }
    }

    /// Съеденная ягода восполняет голод.
    pub(crate) fn eat_berry(&mut self) {
        self.hunger = (self.hunger + BERRY_HUNGER).min(MAX_STAT);
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Один шаг выживания. Возвращает `true`, если игрок погиб.
    pub(crate) fn advance(&mut self, dt: f32, water_time: f32) -> bool {
        if dt <= 0.0 {
            return false;
        }

        self.hunger = (self.hunger - HUNGER_DRAIN * dt).max(0.0);
        let land_time = dt - water_time;
        self.thirst =
            (self.thirst + DRINK_RATE * water_time - THIRST_DRAIN * land_time).clamp(0.0, MAX_STAT);
        self.cold = (self.cold + COLD_RECOVER * land_time - COLD_DRAIN_WATER * water_time)
            .clamp(0.0, MAX_STAT);

        let empty = [self.hunger <= 0.0, self.thirst <= 0.0, self.cold <= 0.0]
            .into_iter()
            .filter(|empty| *empty)
            .count() as f32;

        if empty > 0.0 {
            self.health = (self.health - HP_DRAIN_PER_EMPTY * empty * dt).max(0.0);
        } else if self.hunger > REGEN_THRESHOLD
            && self.thirst > REGEN_THRESHOLD
            && self.cold > REGEN_THRESHOLD
        {
            self.health = (self.health + HP_REGEN * dt).min(MAX_STAT);
        }

        if self.health <= 0.0 {
            self.reset();
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
pub(crate) struct SurvivalClock {
    elapsed: f32,
    water_time: f32,
}

pub(crate) fn update_survival(
    time: Res<Time>,
    lakes: Res<Lakes>,
    mut stats: ResMut<Stats>,
    mut notice: ResMut<Notice>,
    mut player: Single<&mut Transform, With<Player>>,
    terrain: PlayerTerrain,
    mut clock: Local<SurvivalClock>,
) {
    let in_water = lakes.contains(player.translation.truncate());
    let mut remaining = time.delta_secs();
    while remaining > 0.0 {
        let until_tick = NEEDS_INTERVAL - clock.elapsed;
        let step = remaining.min(until_tick);
        clock.elapsed += step;
        if in_water {
            clock.water_time += step;
        }
        remaining -= step;
        if step == until_tick {
            let died = stats.advance(NEEDS_INTERVAL, clock.water_time.min(NEEDS_INTERVAL));
            *clock = SurvivalClock::default();
            if died {
                player.translation = terrain.spawn_point(&lakes).extend(player.translation.z);
                notice.show("You died");
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn hunger_and_thirst_only_change_when_the_interval_elapses() {
        let mut world = World::new();
        world.init_resource::<Stats>();
        world.init_resource::<Lakes>();
        world.init_resource::<Notice>();
        world.insert_resource(Time::<()>::default());
        world.spawn((Player, Transform::default()));

        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(2));
        world.run_system_cached(update_survival).unwrap();
        assert_eq!(*world.resource::<Stats>(), Stats::default());

        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        world.run_system_cached(update_survival).unwrap();
        let stats = world.resource::<Stats>();
        assert_eq!(stats.hunger, MAX_STAT - HUNGER_DRAIN * NEEDS_INTERVAL);
        assert_eq!(stats.thirst, MAX_STAT - THIRST_DRAIN * NEEDS_INTERVAL);
    }

    #[test]
    fn needs_drain_and_water_restores_thirst_but_cools() {
        let mut stats = Stats::default();
        stats.advance(10.0, 0.0);
        assert!(stats.hunger < MAX_STAT);
        assert!(stats.thirst < MAX_STAT);
        assert_eq!(stats.cold, MAX_STAT);

        stats.thirst = 50.0;
        stats.cold = MAX_STAT;
        stats.advance(2.0, 2.0);
        assert!(stats.thirst > 50.0);
        assert_eq!(stats.cold, MAX_STAT - 4.0);

        // A brief dip must not count as three full seconds in water.
        stats.cold = MAX_STAT;
        stats.advance(3.0, 0.25);
        assert_eq!(stats.cold, MAX_STAT);
    }

    #[test]
    fn empty_need_damages_health_and_death_resets_stats() {
        let mut stats = Stats {
            health: 10.0,
            hunger: 0.0,
            thirst: 50.0,
            cold: 50.0,
        };
        assert!(!stats.advance(1.0, 0.0));
        assert!(stats.health < 10.0);

        let mut dying = Stats {
            health: 1.0,
            hunger: 0.0,
            thirst: 0.0,
            cold: 0.0,
        };
        assert!(dying.advance(1.0, 0.0));
        assert_eq!(dying, Stats::default());
    }
}
