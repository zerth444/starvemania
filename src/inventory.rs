use bevy::prelude::*;

use crate::world::ResourceKind;

pub(crate) const HOTBAR_SLOTS: usize = 8;
pub(crate) const MAX_SLOTS: usize = HOTBAR_SLOTS + 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemKind {
    Resource(ResourceKind),
    WoodenPickaxe,
    StonePickaxe,
    GoldenPickaxe,
    WoodenSword,
    StoneSword,
    GoldenSword,
    WoodenSpear,
    StoneSpear,
    GoldenSpear,
    WoodWall,
    StoneWall,
    Door,
    Spikes,
    Chest,
    LargeFire,
    RawMeat,
    CookedMeat,
    WolfFur,
    SpiderWeb,
    Campfire,
    Workbench,
}

impl From<ResourceKind> for ItemKind {
    fn from(kind: ResourceKind) -> Self {
        Self::Resource(kind)
    }
}

impl ItemKind {
    pub(crate) fn stackable(self) -> bool {
        matches!(
            self,
            Self::Resource(_)
                | Self::WoodWall
                | Self::StoneWall
                | Self::Door
                | Self::Spikes
                | Self::Chest
                | Self::LargeFire
                | Self::Campfire
                | Self::Workbench
                | Self::RawMeat
                | Self::CookedMeat
                | Self::WolfFur
                | Self::SpiderWeb
        )
    }

    pub(crate) fn is_material(self) -> bool {
        matches!(
            self,
            Self::Resource(_) | Self::RawMeat | Self::CookedMeat | Self::WolfFur | Self::SpiderWeb
        )
    }

    pub(crate) fn hunger_restore(self) -> Option<f32> {
        match self {
            Self::Resource(ResourceKind::Berry) => Some(12.0),
            Self::RawMeat => Some(10.0),
            Self::CookedMeat => Some(20.0),
            _ => None,
        }
    }

    pub(crate) fn spear_rank(self) -> Option<usize> {
        match self {
            Self::WoodenSpear => Some(0),
            Self::StoneSpear => Some(1),
            Self::GoldenSpear => Some(2),
            _ => None,
        }
    }
    pub(crate) fn weapon(self) -> bool {
        self.sword_rank().is_some() || self.spear_rank().is_some()
    }
    pub(crate) fn sword_rank(self) -> Option<usize> {
        match self {
            Self::WoodenSword => Some(0),
            Self::StoneSword => Some(1),
            Self::GoldenSword => Some(2),
            _ => None,
        }
    }

    pub(crate) fn is_placeable(self) -> bool {
        matches!(
            self,
            Self::Campfire
                | Self::Workbench
                | Self::LargeFire
                | Self::WoodWall
                | Self::StoneWall
                | Self::Door
                | Self::Spikes
                | Self::Chest
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Stack {
    pub(crate) kind: ItemKind,
    pub(crate) n: u32,
}

/// Хотбар: каждый слот либо пуст, либо содержит стопку одного типа.
#[derive(Resource, Clone)]
pub(crate) struct Inventory {
    pub(crate) hat: bool,
    pub(crate) slots: Vec<Option<Stack>>,
    // Only populated when loading a ten-slot save. Never accepts new loot.
    pub(crate) legacy: [Option<Stack>; 2],
}

pub(crate) fn restore_old_slots(mut inventory: ResMut<Inventory>) {
    if inventory.is_changed() && inventory.legacy.iter().any(Option::is_some) {
        inventory.restore_legacy();
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            hat: false,
            slots: vec![None; HOTBAR_SLOTS],
            legacy: [None; 2],
        }
    }
}

impl Inventory {
    pub(crate) fn has_backpack(&self) -> bool {
        self.slots.len() == MAX_SLOTS
    }

    pub(crate) fn equip_backpack(&mut self) {
        self.slots.resize(MAX_SLOTS, None);
        self.restore_legacy();
    }

    pub(crate) fn restore_legacy(&mut self) {
        for (i, pending) in self.legacy.into_iter().enumerate() {
            if let Some(stack) = pending {
                if self.add(stack.kind, stack.n)
                    || (!stack.kind.stackable() && self.count(stack.kind) > 0)
                {
                    self.legacy[i] = None;
                }
            }
        }
    }

    /// Добавляет в существующую стопку этого типа, иначе в первый свободный слот.
    pub(crate) fn add(&mut self, kind: impl Into<ItemKind>, n: u32) -> bool {
        let kind = kind.into();
        if n == 0 || (!kind.stackable() && n != 1) {
            return false;
        }
        if let Some(st) = self.slots.iter_mut().flatten().find(|st| st.kind == kind) {
            if !kind.stackable() {
                return false;
            }
            st.n += n;
            return true;
        }
        if let Some(slot) = self.slots.iter_mut().find(|sl| sl.is_none()) {
            *slot = Some(Stack { kind, n });
            return true;
        }
        false
    }

    /// Забирает один предмет из слота. Возвращает тип предмета, если слот не пуст.
    pub(crate) fn take_one(&mut self, slot: usize) -> Option<ItemKind> {
        let stack = self.slots.get_mut(slot)?.as_mut()?;
        let kind = stack.kind;
        stack.n -= 1;
        if stack.n == 0 {
            self.slots[slot] = None;
        }
        Some(kind)
    }

    pub(crate) fn count(&self, kind: ItemKind) -> u64 {
        self.slots
            .iter()
            .flatten()
            .filter(|stack| stack.kind == kind)
            .map(|stack| u64::from(stack.n))
            .sum()
    }

    pub(crate) fn take(&mut self, kind: ItemKind, mut amount: u32) -> bool {
        if self.count(kind) < u64::from(amount) {
            return false;
        }
        for slot in &mut self.slots {
            if let Some(stack) = slot.as_mut().filter(|stack| stack.kind == kind) {
                let taken = stack.n.min(amount);
                stack.n -= taken;
                amount -= taken;
                if stack.n == 0 {
                    *slot = None;
                }
                if amount == 0 {
                    break;
                }
            }
        }
        true
    }

    /// Перенос между слотами: пустой — перемещает, тот же тип — сливает, иначе меняет местами.
    pub(crate) fn move_slot(&mut self, from: usize, to: usize) {
        if from == to || from >= self.slots.len() || to >= self.slots.len() {
            return;
        }
        match (self.slots[from], self.slots[to]) {
            (Some(a), Some(b)) if a.kind == b.kind && a.kind.stackable() => {
                self.slots[to] = Some(Stack {
                    kind: a.kind,
                    n: a.n + b.n,
                });
                self.slots[from] = None;
            }
            _ => self.slots.swap(from, to),
        }
    }
}
