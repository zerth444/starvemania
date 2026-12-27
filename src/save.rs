use bevy::prelude::*;
use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};

use crate::bags::Bag;
use crate::daylight::WorldClock;
use crate::inventory::{Inventory, ItemKind, Stack};
use crate::survival::{Stats, MAX_STAT};
use crate::world::{ResourceKind, WORLD_HALF};

const SAVE_FILE: &str = "starvemania_save.txt";

pub(crate) struct SavedGame {
    pub shelter: String,
    pub(crate) inventory: Inventory,
    pub(crate) reserves: crate::reserves::Reserves,
    pub(crate) player_position: Vec2,
    pub(crate) stats: Stats,
    pub(crate) clock: WorldClock,
    pub(crate) workbenches: Vec<Vec2>,
    pub(crate) bags: Vec<(Vec2, Bag)>,
}

#[derive(Resource)]
pub(crate) struct RunSaves {
    current: u64,
    ended: HashSet<u64>,
}

impl Default for RunSaves {
    fn default() -> Self {
        Self {
            current: new_run_id(),
            ended: HashSet::new(),
        }
    }
}

impl RunSaves {
    pub(crate) fn end_run(&mut self) -> io::Result<()> {
        let ended = self.current;
        self.ended.insert(ended);
        self.current = new_run_id();
        let text = match std::fs::read_to_string(SAVE_FILE) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        if saved_run_id(&text) == ended {
            let mut file = std::fs::OpenOptions::new().append(true).open(SAVE_FILE)?;
            file.write_all(b"\nended=1\n")?;
            file.sync_data()?;
        }
        Ok(())
    }

    pub(crate) fn save<'a>(
        &self,
        inv: &Inventory,
        reserves: &crate::reserves::Reserves,
        pos: Vec2,
        stats: &Stats,
        clock: WorldClock,
        shelter: String,
        workbenches: impl Iterator<Item = Vec2>,
        bags: impl Iterator<Item = (Vec2, &'a Bag)>,
    ) -> io::Result<()> {
        let mut text = format!("run={}\n", self.current);
        text.push_str(&format_save(inv, pos, stats, clock));
        text.push_str(&shelter);
        reserves.write_save(&mut text);
        for bench in workbenches {
            text.push_str(&format!("bench={},{}\n", bench.x, bench.y));
        }
        for (pos, bag) in bags {
            text.push_str(&format_bag(pos, bag));
        }
        std::fs::write(SAVE_FILE, text)
    }

    pub(crate) fn load(&mut self) -> Option<SavedGame> {
        let text = std::fs::read_to_string(SAVE_FILE).ok()?;
        let id = saved_run_id(&text);
        if self.ended.contains(&id) {
            return None;
        }
        let (inventory, player_position, stats, clock) = parse_save(&text)?;
        self.current = id;
        let workbenches = text
            .lines()
            .filter_map(|line| {
                let (x, y) = line.strip_prefix("bench=")?.split_once(',')?;
                let pos = Vec2::new(x.parse().ok()?, y.parse().ok()?);
                (pos.is_finite() && pos.abs().max_element() <= WORLD_HALF).then_some(pos)
            })
            .collect();
        Some(SavedGame {
            shelter: text
                .lines()
                .filter(|l| l.starts_with("build=") || l.starts_with("fire="))
                .collect::<Vec<_>>()
                .join("\n"),
            inventory,
            reserves: crate::reserves::Reserves::load(&text),
            player_position,
            stats,
            clock,
            workbenches,
            bags: text.lines().filter_map(parse_bag).collect(),
        })
    }
}

fn format_bag(pos: Vec2, bag: &Bag) -> String {
    let mut line = format!(
        "bag={},{},{},ms={}",
        pos.x,
        pos.y,
        bag.hits,
        bag.remaining.as_millis()
    );
    for stack in &bag.items {
        line.push_str(&format!(",{}:{}", kind_name(stack.kind), stack.n));
    }
    line.push('\n');
    line
}

fn parse_bag(line: &str) -> Option<(Vec2, Bag)> {
    let mut fields = line.strip_prefix("bag=")?.split(',');
    let pos = Vec2::new(fields.next()?.parse().ok()?, fields.next()?.parse().ok()?);
    if !pos.is_finite() || pos.abs().max_element() > WORLD_HALF {
        return None;
    }
    let hits = fields.next()?.parse::<u8>().ok()?.min(3);
    let mut items = Vec::new();
    let mut remaining = crate::bags::LIFETIME;
    for field in fields {
        if let Some(ms) = field.strip_prefix("ms=") {
            remaining =
                std::time::Duration::from_millis(ms.parse().ok()?).min(crate::bags::LIFETIME);
            continue;
        }
        let (name, count) = field.split_once(':')?;
        let kind = kind_from(name)?;
        let n = count.parse().ok()?;
        if n == 0 || (!kind.stackable() && n != 1) {
            return None;
        }
        items.push(Stack { kind, n });
    }
    (!items.is_empty() && !remaining.is_zero()).then_some((
        pos,
        Bag {
            items,
            hits,
            remaining,
        },
    ))
}

fn new_run_id() -> u64 {
    RandomState::new().hash_one(0_u8).max(1)
}

fn saved_run_id(text: &str) -> u64 {
    text.lines()
        .find_map(|line| line.strip_prefix("run=")?.parse().ok())
        .unwrap_or(0)
}

pub(crate) fn kind_name(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Resource(ResourceKind::Tree) => "wood",
        ItemKind::Resource(ResourceKind::Rock) => "stone",
        ItemKind::Resource(ResourceKind::Gold) => "gold",
        ItemKind::Resource(ResourceKind::Berry) => "berry",
        ItemKind::WoodenPickaxe => "wooden_pickaxe",
        ItemKind::StonePickaxe => "stone_pickaxe",
        ItemKind::GoldenPickaxe => "golden_pickaxe",
        ItemKind::WoodenSword => "wooden_sword",
        ItemKind::StoneSword => "stone_sword",
        ItemKind::GoldenSword => "golden_sword",
        ItemKind::RawMeat => "raw_meat",
        ItemKind::CookedMeat => "cooked_meat",
        ItemKind::SpiderWeb => "spider_web",
        ItemKind::WolfFur => "wolf_fur",
        ItemKind::Campfire => "campfire",
        ItemKind::Workbench => "workbench",
        ItemKind::WoodenSpear => "WoodenSpear",
        ItemKind::StoneSpear => "StoneSpear",
        ItemKind::GoldenSpear => "GoldenSpear",
        ItemKind::WoodWall => "WoodWall",
        ItemKind::StoneWall => "StoneWall",
        ItemKind::Door => "Door",
        ItemKind::Spikes => "Spikes",
        ItemKind::Chest => "Chest",
        ItemKind::LargeFire => "LargeFire",
    }
}

pub(crate) fn kind_from(name: &str) -> Option<ItemKind> {
    match name {
        "wood" => Some(ResourceKind::Tree.into()),
        "stone" => Some(ResourceKind::Rock.into()),
        "gold" => Some(ResourceKind::Gold.into()),
        "berry" => Some(ResourceKind::Berry.into()),
        "wooden_pickaxe" => Some(ItemKind::WoodenPickaxe),
        "stone_pickaxe" => Some(ItemKind::StonePickaxe),
        "golden_pickaxe" => Some(ItemKind::GoldenPickaxe),
        "wooden_sword" => Some(ItemKind::WoodenSword),
        "stone_sword" => Some(ItemKind::StoneSword),
        "golden_sword" => Some(ItemKind::GoldenSword),
        "raw_meat" => Some(ItemKind::RawMeat),
        "cooked_meat" => Some(ItemKind::CookedMeat),
        "spider_web" => Some(ItemKind::SpiderWeb),
        "wolf_fur" => Some(ItemKind::WolfFur),
        "campfire" => Some(ItemKind::Campfire),
        "workbench" => Some(ItemKind::Workbench),
        "WoodenSpear" => Some(ItemKind::WoodenSpear),
        "StoneSpear" => Some(ItemKind::StoneSpear),
        "GoldenSpear" => Some(ItemKind::GoldenSpear),
        "WoodWall" => Some(ItemKind::WoodWall),
        "StoneWall" => Some(ItemKind::StoneWall),
        "Door" => Some(ItemKind::Door),
        "Spikes" => Some(ItemKind::Spikes),
        "Chest" => Some(ItemKind::Chest),
        "LargeFire" => Some(ItemKind::LargeFire),
        _ => None,
    }
}

fn format_save(inv: &Inventory, pos: Vec2, stats: &Stats, clock: WorldClock) -> String {
    let mut out =
        format!(
        "x={:.1}\ny={:.1}\nhealth={:.1}\nhunger={:.1}\ncold={:.1}\nthirst={:.1}\nworld_time={}\nsince_damage={}\n",
        pos.x, pos.y, stats.health, stats.hunger, stats.cold, stats.thirst, clock.saved_time(), stats.since_damage
    );
    if inv.hat {
        out.push_str("hat=1\n");
    }
    if inv.has_backpack() {
        out.push_str("backpack=1\n");
    }
    for (i, slot) in inv.slots.iter().chain(&inv.legacy).enumerate() {
        if let Some(st) = slot {
            out.push_str(&format!("slot{}={}:{}\n", i, kind_name(st.kind), st.n));
        }
    }
    out
}

fn parse_save(text: &str) -> Option<(Inventory, Vec2, Stats, WorldClock)> {
    let mut inv = Inventory::default();
    inv.hat = text.lines().any(|l| l == "hat=1");
    if text.lines().any(|line| line.trim() == "backpack=1") {
        inv.equip_backpack();
    }
    let mut stats = Stats::default();
    let mut clock = WorldClock::default();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "ended" if v == "1" => return None,
            "x" => x = v.parse().ok()?,
            "y" => y = v.parse().ok()?,
            "since_damage" => stats.since_damage = v.parse::<f32>().ok()?.max(0.0),
            "health" => stats.health = v.parse().ok()?,
            "hunger" => stats.hunger = v.parse().ok()?,
            "cold" => stats.cold = v.parse().ok()?,
            "thirst" => stats.thirst = v.parse().ok()?,
            "world_time" => clock = WorldClock::from_saved_time(v.parse().unwrap_or_default()),
            // старый формат сохранений
            "wood" => {
                let n: u32 = v.parse().ok()?;
                if n > 0 {
                    inv.add(ResourceKind::Tree, n);
                }
            }
            "stone" => {
                let n: u32 = v.parse().ok()?;
                if n > 0 {
                    inv.add(ResourceKind::Rock, n);
                }
            }
            _ if k.starts_with("slot") => {
                let idx: usize = k[4..].parse().ok()?;
                let (name, n) = v.split_once(':')?;
                if let (Some(kind), Ok(n)) = (kind_from(name), n.parse::<u32>()) {
                    if idx >= inv.slots.len() && n > 0 {
                        let offset = idx - inv.slots.len();
                        if let Some(slot) = inv.legacy.get_mut(offset) {
                            *slot = Some(Stack {
                                kind,
                                n: if kind.stackable() { n } else { 1 },
                            });
                        }
                    } else if n > 0 {
                        if kind.stackable() {
                            inv.slots[idx] = Some(Stack { kind, n });
                        } else if !inv.slots.iter().flatten().any(|stack| stack.kind == kind) {
                            inv.slots[idx] = Some(Stack { kind, n: 1 });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    inv.restore_legacy();
    stats.health = stats.health.clamp(0.0, MAX_STAT);
    stats.hunger = stats.hunger.clamp(0.0, MAX_STAT);
    stats.cold = stats.cold.clamp(0.0, MAX_STAT);
    stats.thirst = stats.thirst.clamp(0.0, MAX_STAT);
    Some((inv, Vec2::new(x, y), stats, clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backpack_and_last_slot_survive_load() {
        let mut inv = Inventory::default();
        inv.equip_backpack();
        inv.add(ItemKind::GoldenSword, 1);
        inv.move_slot(0, 11);
        let text = format_save(&inv, Vec2::ZERO, &Stats::default(), WorldClock::default());
        let (loaded, _, _, _) = parse_save(&text).unwrap();
        assert!(loaded.has_backpack() && inv.slots == loaded.slots);
    }

    #[test]
    fn legacy_inventory_recovers_items_as_space_opens() {
        let data = "slot9=wood:3\nslot8=wolf_fur:2\nslot0=wood:4\nslot1=stone:1\nslot2=gold:1\nslot3=berry:1\nslot4=campfire:1\nslot5=workbench:1\nslot6=wooden_sword:1\nslot7=stone_pickaxe:1";
        let (inv, pos, stats, clock) = parse_save(data).unwrap();
        assert_eq!(inv.count(ResourceKind::Tree.into()), 7);
        let (mut inv, _, _, _) = parse_save(&format_save(&inv, pos, &stats, clock)).unwrap();
        inv.take_one(3);
        inv.restore_legacy();
        assert_eq!(inv.count(ItemKind::WolfFur), 2);
        assert!(inv.legacy.iter().all(Option::is_none));
    }

    #[test]
    fn bag_preserves_contents_position_and_strikes() {
        let text = "bag=42,-11,2,ms=27123,raw_meat:2,wolf_fur:1";
        let (pos, bag) = parse_bag(text).unwrap();
        assert_eq!(format_bag(pos, &bag).trim(), text);
    }

    #[test]
    fn ended_save_cannot_be_loaded() {
        let data = "run=42\nx=1\ny=2\nhealth=80\n";
        assert_eq!(saved_run_id(data), 42);
        assert!(parse_save(data).is_some());
        assert!(parse_save(&format!("{data}ended=1\n")).is_none());
    }

    #[test]
    fn swords_and_wolf_loot_survive_save_round_trip() {
        let mut inventory = Inventory::default();
        for (item, count) in [
            (ItemKind::WoodenSword, 1),
            (ItemKind::StoneSword, 1),
            (ItemKind::GoldenSword, 1),
            (ItemKind::RawMeat, 2),
            (ItemKind::CookedMeat, 3),
            (ItemKind::WolfFur, 4),
            (ItemKind::SpiderWeb, 7),
        ] {
            assert!(inventory.add(item, count));
        }
        let saved = format_save(
            &inventory,
            Vec2::ZERO,
            &Stats::default(),
            WorldClock::default(),
        );
        let (loaded, _, _, _) = parse_save(&saved).unwrap();
        assert!(loaded.slots == inventory.slots);
    }

    #[test]
    fn an_existing_midnight_save_stays_at_midnight() {
        let (inventory, position, stats, clock) =
            parse_save("x=12\ny=15\nworld_time=192.5\n").unwrap();
        assert_eq!(clock.minute_of_day(), 0);
        assert!(format_save(&inventory, position, &stats, clock).contains("world_time=192.5"));
    }

    #[test]
    fn berry_and_gold_stacks_round_trip_and_legacy_saves_still_load() {
        let mut inventory = Inventory::default();
        assert!(inventory.add(ResourceKind::Berry, 5));
        inventory.move_slot(0, 3);
        assert!(inventory.add(ResourceKind::Gold, 2));
        assert!(inventory.add(ItemKind::WoodenPickaxe, 1));
        let position = Vec2::new(12.0, -3.5);
        let stats = Stats {
            health: 73.0,
            since_damage: 4.25,
            hunger: 42.0,
            cold: 88.0,
            thirst: 61.0,
        };
        let clock = WorldClock::preview_dusk();
        let saved = format_save(&inventory, position, &stats, clock);
        assert!(saved.contains("slot3=berry:5"));
        assert!(saved.contains("slot0=gold:2"));
        let (loaded, loaded_position, loaded_stats, loaded_clock) = parse_save(&saved).unwrap();
        assert!((loaded_clock.elapsed() - clock.elapsed()).abs() < 0.001);
        assert!(loaded.slots == inventory.slots);
        assert_eq!(loaded_position, position);
        assert_eq!(loaded_stats, stats);

        let (legacy, _, legacy_stats, legacy_clock) =
            parse_save("x=0\ny=0\nwood=2\nstone=1\n").unwrap();
        assert_eq!(legacy_clock.elapsed(), 0.0);
        assert!(legacy.slots[0].unwrap().kind == ResourceKind::Tree.into());
        assert!(legacy.slots[1].unwrap().kind == ResourceKind::Rock.into());
        assert_eq!(legacy_stats, Stats::default());
    }
}
