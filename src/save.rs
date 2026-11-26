use bevy::prelude::*;

use crate::inventory::{Inventory, Stack, HOTBAR_SLOTS};
use crate::world::ResourceKind;

const SAVE_FILE: &str = "starvemania_save.txt";

fn kind_name(k: ResourceKind) -> &'static str {
    match k {
        ResourceKind::Tree => "wood",
        ResourceKind::Rock => "stone",
        ResourceKind::Berry => "berry",
    }
}

fn kind_from(name: &str) -> Option<ResourceKind> {
    match name {
        "wood" => Some(ResourceKind::Tree),
        "stone" => Some(ResourceKind::Rock),
        "berry" => Some(ResourceKind::Berry),
        _ => None,
    }
}

pub(crate) fn save_game(inv: &Inventory, pos: Vec2) -> std::io::Result<()> {
    std::fs::write(SAVE_FILE, format_save(inv, pos))
}

fn format_save(inv: &Inventory, pos: Vec2) -> String {
    let mut out = format!("x={:.1}\ny={:.1}\n", pos.x, pos.y);
    for (i, slot) in inv.slots.iter().enumerate() {
        if let Some(st) = slot {
            out.push_str(&format!("slot{}={}:{}\n", i, kind_name(st.kind), st.n));
        }
    }
    out
}

pub(crate) fn load_game() -> Option<(Inventory, Vec2)> {
    let text = std::fs::read_to_string(SAVE_FILE).ok()?;
    parse_save(&text)
}

fn parse_save(text: &str) -> Option<(Inventory, Vec2)> {
    let mut inv = Inventory::default();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "x" => x = v.parse().ok()?,
            "y" => y = v.parse().ok()?,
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
                        inv.slots[idx] = Some(Stack { kind, n });
                    }
                }
            }
            _ => {}
        }
    }
    Some((inv, Vec2::new(x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn berry_stack_round_trips_and_legacy_saves_still_load() {
        let mut inventory = Inventory::default();
        assert!(inventory.add(ResourceKind::Berry, 5));
        inventory.move_slot(0, 3);
        let position = Vec2::new(12.0, -3.5);
        let saved = format_save(&inventory, position);
        assert!(saved.contains("slot3=berry:5"));
        let (loaded, loaded_position) = parse_save(&saved).unwrap();
        assert!(loaded.slots == inventory.slots);
        assert_eq!(loaded_position, position);

        let (legacy, _) = parse_save("x=0\ny=0\nwood=2\nstone=1\n").unwrap();
        assert!(legacy.slots[0].unwrap().kind == ResourceKind::Tree);
        assert!(legacy.slots[1].unwrap().kind == ResourceKind::Rock);
    }
}
