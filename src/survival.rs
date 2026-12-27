//! Выживание: здоровье, голод, холод и жажда.
//! Голод и жажда постепенно убывают; вода утоляет жажду, но охлаждает.
//! Ночью холодно даже на суше, а у огня можно согреться.
//! Когда любая из шкал опускается до нуля, здоровье начинает падать.

use bevy::prelude::*;

use crate::berries::BerryBush;
use crate::campfire::{Campfire, Workbench};
use crate::crafting::Crafting;
use crate::creatures::{Creature, Population};
use crate::daylight::WorldClock;
use crate::hud::{Notice, SelectedSlot};
use crate::inventory::{Inventory, ItemKind};
use crate::lakes::{Droplet, Lakes, Ripple};
use crate::player::{AttackState, Player, PlayerTerrain};
use crate::save::RunSaves;
use crate::world::Feedback;
use crate::GameState;

pub(crate) const MAX_STAT: f32 = 100.0;

const NEEDS_INTERVAL: f32 = 3.0;
const HUNGER_DRAIN: f32 = 0.15; // единиц в секунду
const THIRST_DRAIN: f32 = 0.22;
const COLD_DRAIN_WATER: f32 = 2.0;
const COLD_RECOVER: f32 = 2.0;
// On dry ground outside firelight, full night drains 5.6 points per second.
const NIGHT_COOLING: f32 = 7.6;
const CAMPFIRE_WARMTH: f32 = 3.0;
const FIRE_DAMAGE_PER_SECOND: f32 = 10.0;
const HP_DRAIN_PER_EMPTY: f32 = 2.5;
const REGEN_DELAY: f32 = 10.0;
const HP_REGEN: f32 = 1.0;
const DRINK_RATE: f32 = 4.0;
const REGEN_THRESHOLD: f32 = MAX_STAT * 0.8;
const FULL_REGEN_MULTIPLIER: f32 = 1.3;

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
    pub(crate) since_damage: f32,
    pub(crate) hunger: f32,
    pub(crate) cold: f32,
    pub(crate) thirst: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            health: MAX_STAT,
            since_damage: REGEN_DELAY + NEEDS_INTERVAL,
            hunger: MAX_STAT,
            cold: MAX_STAT,
            thirst: MAX_STAT,
        }
    }
}

// Advance only in live gameplay, before this frame's hits and survival tick.
pub(crate) fn advance_damage_timer(time: Res<Time>, mut stats: ResMut<Stats>) {
    stats.since_damage = (stats.since_damage + time.delta_secs()).min(REGEN_DELAY + NEEDS_INTERVAL);
}

impl Stats {
    pub(crate) fn take_damage(&mut self, amount: f32) {
        self.health = (self.health - amount).max(0.0);
        self.since_damage = 0.0;
    }

    pub(crate) fn get(&self, kind: StatKind) -> f32 {
        match kind {
            StatKind::Health => self.health,
            StatKind::Hunger => self.hunger,
            StatKind::Cold => self.cold,
            StatKind::Thirst => self.thirst,
        }
    }

    pub(crate) fn eat_food(&mut self, item: ItemKind) -> bool {
        let Some(restoration) = item.hunger_restore() else {
            return false;
        };
        self.hunger = (self.hunger + restoration).min(MAX_STAT);
        if item == ItemKind::RawMeat {
            self.take_damage(5.0);
        }
        self.health <= 0.0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Один шаг выживания. Возвращает `true`, если игрок погиб.
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        water_time: f32,
        exposed_night_time: f32,
        warm_time: f32,
        burn_time: f32,
    ) -> bool {
        if dt <= 0.0 {
            return false;
        }

        self.hunger = (self.hunger - HUNGER_DRAIN * dt).max(0.0);
        let land_time = dt - water_time;
        self.thirst =
            (self.thirst + DRINK_RATE * water_time - THIRST_DRAIN * land_time).clamp(0.0, MAX_STAT);
        self.cold = (self.cold + COLD_RECOVER * land_time
            - COLD_DRAIN_WATER * water_time
            - NIGHT_COOLING * exposed_night_time
            + CAMPFIRE_WARMTH * warm_time)
            .clamp(0.0, MAX_STAT);

        let needs = [self.hunger, self.thirst, self.cold];
        let empty = needs.into_iter().filter(|value| *value <= 0.0).count() as f32;

        let damage = HP_DRAIN_PER_EMPTY * empty * dt + FIRE_DAMAGE_PER_SECOND * burn_time;
        if damage > 0.0 {
            self.take_damage(damage);
        } else if self.health > 0.0 {
            let ready = needs
                .into_iter()
                .filter(|value| *value >= REGEN_THRESHOLD)
                .count();
            let multiplier = match ready {
                3 => FULL_REGEN_MULTIPLIER,
                2 => 1.0,
                _ => 0.0,
            };
            // The first three-second tick after a hit only pays for time outside the lockout.
            let eligible = (self.since_damage - REGEN_DELAY).clamp(0.0, dt);
            self.health = (self.health + HP_REGEN * multiplier * eligible).min(MAX_STAT);
        }
        self.health <= 0.0
    }
}

#[derive(Resource, Default)]
pub(crate) struct SurvivalClock {
    elapsed: f32,
    water_time: f32,
    exposed_night_time: f32,
    warm_time: f32,
    burn_time: f32,
}

#[derive(Resource, Default)]
pub(crate) struct RunEnded {
    pub(crate) save_error: bool,
}

pub(crate) fn update_survival(
    mut commands: Commands,
    time: Res<Time>,
    lakes: Res<Lakes>,
    mut stats: ResMut<Stats>,
    player: Single<&Transform, With<Player>>,
    mut next: ResMut<NextState<GameState>>,
    fires: Query<(&Transform, &Campfire), Without<Player>>,
    mut clock: ResMut<SurvivalClock>,
    inv: Option<Res<Inventory>>,
    mut daylight: ResMut<WorldClock>,
) {
    let position = player.translation.truncate();
    let in_water = lakes.contains(position);
    let near_fire = fires
        .iter()
        .any(|(tf, fire)| fire.warms(tf.translation.truncate(), position));
    let in_flames = near_fire
        && fires
            .iter()
            .any(|(tf, fire)| fire.burns(tf.translation.truncate(), position));
    let mut remaining = time.delta_secs();
    while remaining > 0.0 {
        let until_tick = NEEDS_INTERVAL - clock.elapsed;
        let step = remaining.min(until_tick);
        clock.elapsed += step;
        let night_exposure = daylight.advance(step);
        if !near_fire {
            clock.exposed_night_time += night_exposure
                * if inv.as_ref().is_some_and(|i| i.hat) {
                    0.5
                } else {
                    1.
                };
        }
        if in_water {
            clock.water_time += step;
        }
        if near_fire {
            clock.warm_time += step;
        }
        if in_flames {
            clock.burn_time += step;
        }
        remaining -= step;
        if step == until_tick {
            let died = stats.advance(
                NEEDS_INTERVAL,
                clock.water_time.min(NEEDS_INTERVAL),
                clock.exposed_night_time.min(NEEDS_INTERVAL),
                clock.warm_time.min(NEEDS_INTERVAL),
                clock.burn_time.min(NEEDS_INTERVAL),
            );
            *clock = SurvivalClock::default();
            if died {
                commands.init_resource::<RunEnded>();
                next.set(GameState::MainMenu);
                break;
            }
        }
    }
}

pub(crate) fn finish_dead_run(
    mut commands: Commands,
    mut ended: ResMut<RunEnded>,
    mut saves: ResMut<RunSaves>,
    mut stats: ResMut<Stats>,
    mut inventory: ResMut<Inventory>,
    mut crafting: ResMut<Crafting>,
    mut selected: ResMut<SelectedSlot>,
    mut notice: ResMut<Notice>,
    player: Single<(&mut Transform, &mut AttackState), With<Player>>,
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Player>)>,
    terrain: PlayerTerrain,
    lakes: Res<Lakes>,
    transient: Query<
        Entity,
        Or<(
            With<Campfire>,
            With<Workbench>,
            With<crate::shelter::Building>,
            With<Ripple>,
            With<Droplet>,
            With<Creature>,
            With<crate::bags::Bag>,
            With<crate::spiders::Web>,
        )>,
    >,
    mut bushes: Query<&mut BerryBush>,
    reset: (
        ResMut<WorldClock>,
        ResMut<SurvivalClock>,
        ResMut<Population>,
        ResMut<crate::reserves::Reserves>,
    ),
    mut feedback: Query<&mut Feedback>,
) {
    if let Err(error) = saves.end_run() {
        ended.save_error = true;
        error!("Could not mark the dead run's save as ended: {error}");
    }
    let (mut daylight, mut survival_clock, mut creatures, mut reserves) = reset;
    *reserves = Default::default();
    *creatures = Population::default();
    *daylight = WorldClock::default();
    *survival_clock = SurvivalClock::default();
    *inventory = Inventory::default();
    stats.reset();
    *crafting = Crafting::default();
    *selected = SelectedSlot::default();
    *notice = Notice::default();
    for entity in &transient {
        commands.entity(entity).despawn();
    }
    for mut bush in &mut bushes {
        *bush = BerryBush::default();
    }
    for mut feedback in &mut feedback {
        feedback.shake = 0.0;
        feedback.pulse = 0.0;
    }
    let pos = terrain.spawn_point(&lakes);
    let (mut transform, mut attack) = player.into_inner();
    *transform = Transform::from_translation(pos.extend(10.0 - pos.y * 0.001));
    *attack = AttackState::default();
    camera.translation = pos.extend(camera.translation.z);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn raw_meat_costs_five_health_once_and_only_half_as_much_hunger_as_cooked() {
        let mut stats = Stats {
            hunger: 60.0,
            health: 50.0,
            ..default()
        };
        assert!(!stats.eat_food(ItemKind::RawMeat));
        assert_eq!((stats.hunger, stats.health), (70.0, 45.0));
        assert!(!stats.eat_food(ItemKind::CookedMeat));
        assert_eq!((stats.hunger, stats.health), (90.0, 45.0));
        assert!(!stats.eat_food(ItemKind::CookedMeat));
        assert_eq!((stats.hunger, stats.health), (100.0, 45.0));
        stats.health = 2.0;
        assert!(stats.eat_food(ItemKind::RawMeat));
        assert_eq!((stats.hunger, stats.health), (100.0, 0.0));
    }

    #[test]
    fn fatal_damage_returns_to_main_menu_without_respawning() {
        let mut world = World::new();
        world.init_resource::<Lakes>();
        world.init_resource::<WorldClock>();
        world.init_resource::<SurvivalClock>();
        world.init_resource::<NextState<GameState>>();
        world.insert_resource(Stats {
            health: 1.0,
            hunger: 0.0,
            ..default()
        });
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs_f32(NEEDS_INTERVAL));
        world.insert_resource(time);
        let start = Vec3::new(35.0, 60.0, 10.0);
        let player = world
            .spawn((Player, Transform::from_translation(start)))
            .id();

        world.run_system_cached(update_survival).unwrap();
        assert!(matches!(
            world.resource::<NextState<GameState>>(),
            NextState::Pending(GameState::MainMenu)
                | NextState::PendingIfDifferent(GameState::MainMenu)
        ));
        assert!(world.contains_resource::<RunEnded>());
        assert_eq!(world.get::<Transform>(player).unwrap().translation, start);
    }

    #[test]
    fn hunger_and_thirst_only_change_when_the_interval_elapses() {
        let mut world = World::new();
        world.init_resource::<Stats>();
        world.init_resource::<Lakes>();
        world.init_resource::<WorldClock>();
        world.init_resource::<SurvivalClock>();
        world.init_resource::<Notice>();
        world.init_resource::<NextState<GameState>>();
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
        stats.advance(10.0, 0.0, 0.0, 0.0, 0.0);
        assert!(stats.hunger < MAX_STAT);
        assert!(stats.thirst < MAX_STAT);
        assert_eq!(stats.cold, MAX_STAT);

        stats.thirst = 50.0;
        stats.cold = MAX_STAT;
        stats.advance(2.0, 2.0, 0.0, 0.0, 0.0);
        assert!(stats.thirst > 50.0);
        assert_eq!(stats.cold, MAX_STAT - 4.0);

        // A brief dip must not count as three full seconds in water.
        stats.cold = MAX_STAT;
        stats.advance(3.0, 0.25, 0.0, 0.0, 0.0);
        assert_eq!(stats.cold, MAX_STAT);
    }

    #[test]
    fn empty_need_damages_health_and_death_resets_stats() {
        let mut stats = Stats {
            health: 10.0,
            hunger: 0.0,
            thirst: 50.0,
            cold: 50.0,
            ..default()
        };
        assert!(!stats.advance(1.0, 0.0, 0.0, 0.0, 0.0));
        assert!(stats.health < 10.0);

        let mut dying = Stats {
            health: 1.0,
            hunger: 0.0,
            thirst: 0.0,
            cold: 0.0,
            ..default()
        };
        assert!(dying.advance(1.0, 0.0, 0.0, 0.0, 0.0));
        assert_eq!(dying.health, 0.0);
    }

    #[test]
    fn taking_damage_restarts_ten_seconds_without_regeneration() {
        let mut world = World::new();
        world.init_resource::<Stats>();
        world.init_resource::<Time>();
        let step = |world: &mut World, seconds: u64| {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs(seconds));
            world.run_system_cached(advance_damage_timer).unwrap();
            let mut stats = world.resource_mut::<Stats>();
            stats.advance(3., 0., 0., 0., 0.);
            stats.health
        };
        world.resource_mut::<Stats>().take_damage(9.);
        assert_eq!(step(&mut world, 9), 91.);
        world.resource_mut::<Stats>().eat_food(ItemKind::RawMeat);
        assert_eq!(step(&mut world, 1), 86.);
        assert_eq!(step(&mut world, 9), 86.);
        assert!((step(&mut world, 1) - 87.3).abs() < 0.001);
    }

    #[test]
    fn health_regeneration_depends_on_how_many_needs_are_above_threshold() {
        for (thirst, cold, recovered) in [(79.0, 70.0, 0.0), (82.0, 70.0, 1.0), (82.0, 82.0, 1.3)] {
            let mut stats = Stats {
                health: 50.0,
                hunger: 82.0,
                thirst,
                cold,
                ..default()
            };
            assert!(!stats.advance(1.0, 0.0, 0.0, 0.0, 0.0));
            assert!((stats.health - (50.0 + recovered)).abs() < 0.001);
        }
    }

    #[test]
    fn night_cools_the_player_on_land_but_campfire_provides_warmth() {
        let start = Stats {
            cold: 75.0,
            ..default()
        };
        let mut day = start;
        let mut night = start;
        let mut by_fire = start;
        day.advance(5.0, 0.0, 0.0, 0.0, 0.0);
        night.advance(5.0, 0.0, 5.0, 0.0, 0.0);
        by_fire.advance(5.0, 0.0, 0.0, 5.0, 0.0);
        assert!(day.cold > start.cold);
        assert!(night.cold < start.cold);
        assert!(by_fire.cold > start.cold);
    }

    #[test]
    fn the_running_clock_passes_night_exposure_to_survival() {
        let mut world = World::new();
        world.init_resource::<Lakes>();
        world.init_resource::<NextState<GameState>>();
        world.init_resource::<SurvivalClock>();
        world.init_resource::<Stats>();
        // Reach complete night using the same clock that controls the visual tint.
        let mut clock = WorldClock::preview_dusk();
        clock.advance(17.0);
        world.insert_resource(clock);
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs_f32(NEEDS_INTERVAL));
        world.insert_resource(time);
        world.spawn((Player, Transform::default()));

        world.run_system_cached(update_survival).unwrap();
        assert!(world.resource::<Stats>().cold < MAX_STAT);
        assert_eq!(
            world.resource::<WorldClock>().elapsed(),
            clock.elapsed() + NEEDS_INTERVAL
        );
    }

    #[test]
    fn full_night_drains_in_eighteen_seconds_unless_the_player_finds_fire() {
        fn night(cold: f32, fire_distance: Option<f32>) -> World {
            let mut world = World::new();
            world.init_resource::<Lakes>();
            world.init_resource::<NextState<GameState>>();
            world.init_resource::<SurvivalClock>();
            world.insert_resource(Stats { cold, ..default() });
            let mut daylight = WorldClock::preview_dusk();
            daylight.advance(17.0);
            world.insert_resource(daylight);
            world.insert_resource(Time::<()>::default());
            world.spawn((Player, Transform::default()));
            if let Some(distance) = fire_distance {
                world.spawn((Campfire::lit(), Transform::from_xyz(distance, 0.0, 0.0)));
            }
            world
        }

        // Exercise the real Bevy survival system on dry land: out of range vs. within
        // the warming ring but safely outside the flame's damage radius.
        let mut outside = night(MAX_STAT, Some(crate::campfire::HEAT_RADIUS + 1.0));
        let mut on_firelight = night(MAX_STAT, Some(100.0));
        let mut recovering = night(25.0, Some(100.0));
        let mut unprotected = night(MAX_STAT, None);
        let mut nearby_trace = Vec::new();
        let mut exposed_trace = Vec::new();

        for _ in 0..6 {
            for world in [
                &mut outside,
                &mut on_firelight,
                &mut recovering,
                &mut unprotected,
            ] {
                world
                    .resource_mut::<Time>()
                    .advance_by(Duration::from_secs_f32(NEEDS_INTERVAL));
                world.run_system_cached(update_survival).unwrap();
            }
            exposed_trace.push(unprotected.resource::<Stats>().cold);
            nearby_trace.push(on_firelight.resource::<Stats>().cold);
            assert_eq!(
                unprotected.resource::<Stats>().cold,
                outside.resource::<Stats>().cold
            );
        }

        assert!(exposed_trace[4] > 15.0 && exposed_trace[4] < 17.0);
        assert_eq!(exposed_trace[5], 0.0);
        assert!(unprotected.resource::<Stats>().health < MAX_STAT);
        assert_eq!(nearby_trace, vec![MAX_STAT; 6]);
        assert_eq!(recovering.resource::<Stats>().cold, MAX_STAT);
        assert_eq!(on_firelight.resource::<Stats>().health, MAX_STAT);
        eprintln!("Night calibration at 3/6/9/12/15/18s: open ground {exposed_trace:?}; in campfire warmth {nearby_trace:?}. Already-cold player (25) reheated to 100.");
    }

    #[test]
    fn campfire_damage_only_counts_time_in_the_flames() {
        let mut stats = Stats::default();
        assert!(!stats.advance(3.0, 0.0, 0.0, 3.0, 0.0));
        assert_eq!(stats.health, MAX_STAT);
        assert!(!stats.advance(3.0, 0.0, 0.0, 3.0, 0.5));
        assert_eq!(stats.health, MAX_STAT - 5.0);
    }
}
