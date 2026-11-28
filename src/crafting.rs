use bevy::picking::{events::PointerClick, pointer::PointerButton, Pickable};
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};

use crate::inventory::{Inventory, ItemKind};
use crate::settings::Settings;
use crate::visuals::Hud;
use crate::world::ResourceKind;
use crate::GameState;

const SLOT_LEFT: f32 = 8.0;
const SLOT_SIZE: f32 = 56.0;

struct Recipe {
    result: ItemKind,
    ingredients: &'static [(ItemKind, u32)],
    seconds: f32,
}

const WOODEN_PICKAXE: Recipe = Recipe {
    result: ItemKind::WoodenPickaxe,
    ingredients: &[(ItemKind::Resource(ResourceKind::Tree), 20)],
    seconds: 2.0,
};

impl Recipe {
    fn output(&self, inventory: &Inventory) -> Option<Inventory> {
        let mut updated = inventory.clone();
        for &(ingredient, amount) in self.ingredients {
            if !updated.take(ingredient, amount) {
                return None;
            }
        }
        updated.add(self.result, 1).then_some(updated)
    }
}

#[derive(Resource, Default)]
pub(crate) struct Crafting {
    timer: Option<Timer>,
}

impl Crafting {
    pub(crate) fn blocks_attack(
        &self,
        window: &Window,
        inventory: &Inventory,
        settings: &Settings,
    ) -> bool {
        let Some(cursor) = window.cursor_position() else {
            return false;
        };
        let top = slot_top(settings);
        (SLOT_LEFT..SLOT_LEFT + SLOT_SIZE).contains(&cursor.x)
            && (top..top + SLOT_SIZE).contains(&cursor.y)
            && (self.timer.is_some() || WOODEN_PICKAXE.output(inventory).is_some())
    }

    fn start(&mut self, inventory: &Inventory) {
        if self.timer.is_none() && WOODEN_PICKAXE.output(inventory).is_some() {
            self.timer = Some(Timer::from_seconds(WOODEN_PICKAXE.seconds, TimerMode::Once));
        }
    }

    fn tick(&mut self, dt: std::time::Duration, inventory: &mut Inventory) {
        let Some(timer) = &mut self.timer else { return };
        if timer.tick(dt).is_finished() {
            // Applying the recipe in one operation keeps saves and a full hotbar safe.
            if let Some(updated) = WOODEN_PICKAXE.output(inventory) {
                *inventory = updated;
            }
            self.timer = None;
        }
    }
}

fn slot_top(settings: &Settings) -> f32 {
    if settings.show_fps || settings.show_frame_ms || settings.show_coords {
        88.0
    } else {
        8.0
    }
}

#[derive(Component)]
pub(crate) struct CraftSlot;

#[derive(Component)]
pub(crate) struct CraftProgress;

pub(crate) fn setup_crafting(mut commands: Commands, hud: Res<Hud>) {
    commands
        .spawn((
            CraftSlot,
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                left: px(SLOT_LEFT),
                width: px(SLOT_SIZE),
                height: px(SLOT_SIZE),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(9)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.15, 0.32, 0.25, 0.94)),
            BorderColor::all(Color::srgb(0.37, 0.56, 0.43)),
            GlobalZIndex(6),
            Visibility::Hidden,
        ))
        .observe(on_craft_click)
        .with_children(|slot| {
            slot.spawn((
                Node {
                    width: px(43),
                    height: px(43),
                    ..default()
                },
                ImageNode::new(hud.wooden_pickaxe.clone()),
                Pickable::IGNORE,
            ));
            slot.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(4),
                    right: px(5),
                    ..default()
                },
                Text::new(WOODEN_PICKAXE.ingredients[0].1.to_string()),
                TextFont {
                    font: FontSource::Handle(hud.font.clone()),
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.96, 0.86, 0.67)),
                Pickable::IGNORE,
            ));
            slot.spawn((
                CraftProgress,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    bottom: px(0),
                    height: px(3),
                    width: px(0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.72, 0.84, 0.50)),
                Pickable::IGNORE,
            ));
        });
}

fn on_craft_click(
    click: On<PointerClick>,
    state: Res<State<GameState>>,
    inventory: Res<Inventory>,
    mut crafting: ResMut<Crafting>,
) {
    if click.button == PointerButton::Primary && *state.get() == GameState::Playing {
        crafting.start(&inventory);
    }
}

pub(crate) fn advance_crafting(
    time: Res<Time>,
    mut inventory: ResMut<Inventory>,
    mut crafting: ResMut<Crafting>,
) {
    if crafting.timer.is_some() {
        crafting.tick(time.delta(), &mut inventory);
    }
}

pub(crate) fn update_craft_slot(
    state: Res<State<GameState>>,
    settings: Res<Settings>,
    inventory: Res<Inventory>,
    crafting: Res<Crafting>,
    slot: Single<(&mut Node, &mut Visibility), With<CraftSlot>>,
    progress: Single<&mut Node, (With<CraftProgress>, Without<CraftSlot>)>,
) {
    let (mut slot, mut visibility) = slot.into_inner();
    let visible = *state.get() == GameState::Playing
        && (crafting.timer.is_some() || WOODEN_PICKAXE.output(&inventory).is_some());
    visibility.set_if_neq(if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if !visible {
        return;
    }
    let top = px(slot_top(&settings));
    if slot.top != top {
        slot.top = top;
    }
    let width = percent(crafting.timer.as_ref().map_or(0.0, Timer::fraction) * 100.0);
    let mut progress = progress.into_inner();
    if progress.width != width {
        progress.width = width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Stack;
    use std::time::Duration;

    #[test]
    fn crafting_combines_wood_stacks_and_yields_only_one_pickaxe_after_the_timer() {
        let mut inventory = Inventory::default();
        let mut crafting = Crafting::default();
        assert!(inventory.add(ResourceKind::Tree, 12));
        crafting.start(&inventory);
        assert!(crafting.timer.is_none());

        inventory.slots[1] = Some(Stack {
            kind: ResourceKind::Tree.into(),
            n: 8,
        });
        crafting.start(&inventory);
        crafting.tick(Duration::from_secs(1), &mut inventory);
        crafting.start(&inventory);
        assert_eq!(
            inventory
                .slots
                .iter()
                .flatten()
                .map(|stack| stack.n)
                .sum::<u32>(),
            20
        );

        crafting.tick(Duration::from_secs(1), &mut inventory);
        assert!(crafting.timer.is_none());
        let stacks: Vec<_> = inventory.slots.iter().flatten().collect();
        assert_eq!(stacks.len(), 1);
        assert!(stacks[0].kind == ItemKind::WoodenPickaxe && stacks[0].n == 1);

        assert!(inventory.add(ResourceKind::Tree, 20));
        crafting.start(&inventory);
        assert!(crafting.timer.is_none());
        assert!(!inventory.add(ItemKind::WoodenPickaxe, 1));
    }
}
