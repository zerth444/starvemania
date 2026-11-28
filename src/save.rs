use bevy::prelude::*;

use crate::inventory::{Inventory, ItemKind, Stack, HOTBAR_SLOTS};
use crate::survival::{Stats, MAX_STAT};
use crate::world::ResourceKind;

const SAVE_FILE: &str = "starvemania_save.txt";

fn kind_name(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Resource(ResourceKind::Tree) => "wood",
        ItemKind::Resource(ResourceKind::Rock) => "stone",
        ItemKind::Resource(ResourceKind::Gold) => "gold",
        ItemKind::Resource(ResourceKind::Berry) => "berry",
        ItemKind::WoodenPickaxe => "wooden_pickaxe",
    }
}

fn kind_from(name: &str) -> Option<ItemKind> {
    match name {
        "wood" => Some(ResourceKind::Tree.into()),
        "stone" => Some(ResourceKind::Rock.into()),
        "gold" => Some(ResourceKind::Gold.into()),
        "berry" => Some(ResourceKind::Berry.into()),
        "wooden_pickaxe" => Some(ItemKind::WoodenPickaxe),
        _ => None,
    }
}

pub(crate) fn save_game(inv: &Inventory, pos: Vec2, stats: &Stats) -> std::io::Result<()> {
    std::fs::write(SAVE_FILE, format_save(inv, pos, stats))
}

fn format_save(inv: &Inventory, pos: Vec2, stats: &Stats) -> String {
    let mut out = format!(
        "x={:.1}\ny={:.1}\nhealth={:.1}\nhunger={:.1}\ncold={:.1}\nthirst={:.1}\n",
        pos.x, pos.y, stats.health, stats.hunger, stats.cold, stats.thirst
    );
    for (i, slot) in inv.slots.iter().enumerate() {
        if let Some(st) = slot {
            out.push_str(&format!("slot{}={}:{}\n", i, kind_name(st.kind), st.n));
        }
    }
    out
}

pub(crate) fn load_game() -> Option<(Inventory, Vec2, Stats)> {
    let text = std::fs::read_to_string(SAVE_FILE).ok()?;
    parse_save(&text)
}

fn parse_save(text: &str) -> Option<(Inventory, Vec2, Stats)> {
    let mut inv = Inventory::default();
    let mut stats = Stats::default();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "x" => x = v.parse().ok()?,
            "y" => y = v.parse().ok()?,
            "health" => stats.health = v.parse().ok()?,
            "hunger" => stats.hunger = v.parse().ok()?,
            "cold" => stats.cold = v.parse().ok()?,
            "thirst" => stats.thirst = v.parse().ok()?,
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
                    if idx < HOTBAR_SLOTS && n > 0 {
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
    stats.health = stats.health.clamp(0.0, MAX_STAT);
    stats.hunger = stats.hunger.clamp(0.0, MAX_STAT);
    stats.cold = stats.cold.clamp(0.0, MAX_STAT);
    stats.thirst = stats.thirst.clamp(0.0, MAX_STAT);
    Some((inv, Vec2::new(x, y), stats))
}

#[cfg(test)]
mod tests {
    use super::*;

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
            hunger: 42.0,
            cold: 88.0,
            thirst: 61.0,
        };
        let saved = format_save(&inventory, position, &stats);
        assert!(saved.contains("slot3=berry:5"));
        assert!(saved.contains("slot0=gold:2"));
        let (loaded, loaded_position, loaded_stats) = parse_save(&saved).unwrap();
        assert!(loaded.slots == inventory.slots);
        assert_eq!(loaded_position, position);
        assert_eq!(loaded_stats, stats);

        let (legacy, _, legacy_stats) = parse_save("x=0\ny=0\nwood=2\nstone=1\n").unwrap();
        assert!(legacy.slots[0].unwrap().kind == ResourceKind::Tree.into());
        assert!(legacy.slots[1].unwrap().kind == ResourceKind::Rock.into());
        assert_eq!(legacy_stats, Stats::default());
    }
}
