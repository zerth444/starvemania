use bevy::prelude::*;

use crate::world::ResourceKind;

pub(crate) const HOTBAR_SLOTS: usize = 10;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Stack {
    pub(crate) kind: ResourceKind,
    pub(crate) n: u32,
}

/// Хотбар: каждый слот либо пуст, либо содержит стопку одного типа.
#[derive(Resource, Default, Clone)]
pub(crate) struct Inventory {
    pub(crate) slots: [Option<Stack>; HOTBAR_SLOTS],
}

impl Inventory {
    /// Добавляет в существующую стопку этого типа, иначе в первый свободный слот.
    pub(crate) fn add(&mut self, kind: ResourceKind, n: u32) -> bool {
        if let Some(st) = self.slots.iter_mut().flatten().find(|st| st.kind == kind) {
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
    pub(crate) fn take_one(&mut self, slot: usize) -> Option<ResourceKind> {
        let stack = self.slots.get_mut(slot)?.as_mut()?;
        let kind = stack.kind;
        stack.n -= 1;
        if stack.n == 0 {
            self.slots[slot] = None;
        }
        Some(kind)
    }

    /// Перенос между слотами: пустой — перемещает, тот же тип — сливает, иначе меняет местами.
    pub(crate) fn move_slot(&mut self, from: usize, to: usize) {
        if from == to || from >= HOTBAR_SLOTS || to >= HOTBAR_SLOTS {
            return;
        }
        match (self.slots[from], self.slots[to]) {
            (Some(a), Some(b)) if a.kind == b.kind => {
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
