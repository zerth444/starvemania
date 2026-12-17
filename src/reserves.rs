use crate::{inventory::Inventory, world::ResourceKind};
use bevy::prelude::*;
use std::{collections::HashMap, time::Duration};

// Track only partially harvested nodes. World positions are stable even when
// the border forest is unloaded and later regenerated with different entities.
#[derive(Resource, Default)]
pub(crate) struct Reserves {
    missing: HashMap<[u32; 2], Duration>,
}

const REFILL: Duration = Duration::from_secs(120);

impl Reserves {
    pub(crate) fn harvest(
        &mut self,
        pos: Vec2,
        kind: ResourceKind,
        requested: u32,
        inventory: &mut Inventory,
    ) -> Result<(u32, bool), ()> {
        let capacity = match kind {
            ResourceKind::Tree => 60,
            ResourceKind::Rock => 30,
            ResourceKind::Gold => 15,
            ResourceKind::Berry => unreachable!("berries grow on the bush timer"),
        };
        let key = pos.to_array().map(f32::to_bits);
        let unit = REFILL / capacity;
        let deficit = self.missing.get(&key).copied().unwrap_or_default();
        let available = (REFILL.saturating_sub(deficit).as_nanos() / unit.as_nanos()) as u32;
        let amount = available.min(requested);
        if amount > 0 {
            if !inventory.add(kind, amount) {
                return Err(());
            }
            self.missing.insert(key, deficit + unit * amount);
        }
        Ok((amount, amount == available))
    }

    fn replenish(&mut self, dt: Duration) {
        self.missing.retain(|_, deficit| {
            *deficit = deficit.saturating_sub(dt);
            !deficit.is_zero()
        });
    }

    pub(crate) fn write_save(&self, text: &mut String) {
        for ([x, y], duration) in &self.missing {
            text.push_str(&format!("reserve={x},{y},{}\n", duration.as_nanos()));
        }
    }

    pub(crate) fn load(text: &str) -> Self {
        let missing = text
            .lines()
            .filter_map(|line| {
                let mut fields = line.strip_prefix("reserve=")?.split(',');
                let key = [fields.next()?.parse().ok()?, fields.next()?.parse().ok()?];
                let duration = Duration::from_nanos(fields.next()?.parse().ok()?);
                Some((key, duration.min(REFILL)))
            })
            .collect();
        Self { missing }
    }
}

pub(crate) fn replenish(time: Res<Time>, mut reserves: ResMut<Reserves>) {
    reserves.replenish(time.delta());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_recovery_is_local_and_survives_saving() {
        for (kind, max, hit, seconds) in [
            (ResourceKind::Tree, 60, 6, 2),
            (ResourceKind::Rock, 30, 3, 4),
            (ResourceKind::Gold, 15, 2, 8),
        ] {
            let mut stocks = Reserves::default();
            let mut inv = Inventory::default();
            let p = Vec2::new(-22.5, 31.);
            assert_eq!(stocks.harvest(p, kind, 100, &mut inv), Ok((max, true)));
            assert_eq!(stocks.harvest(p, kind, hit, &mut inv), Ok((0, true)));
            assert_eq!(
                stocks.harvest(p + Vec2::X, kind, hit, &mut inv),
                Ok((hit, false))
            );
            stocks.replenish(Duration::from_secs(seconds - 1));
            let mut data = String::new();
            stocks.write_save(&mut data);
            let mut stocks = Reserves::load(&data);
            assert_eq!(stocks.harvest(p, kind, hit, &mut inv), Ok((0, true)));
            stocks.replenish(Duration::from_secs(1));
            assert_eq!(stocks.harvest(p, kind, hit, &mut inv), Ok((1, true)));
            assert_eq!(stocks.harvest(p, kind, hit, &mut inv), Ok((0, true)));
            stocks.replenish(REFILL);
            assert!(stocks.missing.is_empty());
            assert_eq!(stocks.harvest(p, kind, 100, &mut inv), Ok((max, true)));
        }
    }
}
