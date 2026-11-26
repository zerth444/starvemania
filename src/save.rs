use bevy::prelude::*;

use crate::inventory::{Inventory, Stack, HOTBAR_SLOTS};
use crate::world::ResourceKind;

const SAVE_FILE: &str = "starvemania_save.txt";

fn kind_name(k: ResourceKind) -> &'static str {
    match k {
        ResourceKind::Tree => "wood",
        ResourceKind::Rock => "stone",
    }
}

fn kind_from(name: &str) -> Option<ResourceKind> {
    match name {
        "wood" => Some(ResourceKind::Tree),
        "stone" => Some(ResourceKind::Rock),
        _ => None,
    }
}

pub(crate) fn save_game(inv: &Inventory, pos: Vec2) -> std::io::Result<()> {
    let mut out = format!("x={:.1}\ny={:.1}\n", pos.x, pos.y);
    for (i, slot) in inv.slots.iter().enumerate() {
        if let Some(st) = slot {
            out.push_str(&format!("slot{}={}:{}\n", i, kind_name(st.kind), st.n));
        }
    }
    std::fs::write(SAVE_FILE, out)
}

pub(crate) fn load_game() -> Option<(Inventory, Vec2)> {
    let text = std::fs::read_to_string(SAVE_FILE).ok()?;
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
