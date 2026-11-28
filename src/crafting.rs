use bevy::picking::{events::PointerClick, pointer::PointerButton, Pickable};
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::campfire::{Workbench, WORKBENCH_REACH};
use crate::hud::icon_for;
use crate::inventory::{Inventory, ItemKind};
use crate::player::Player;
use crate::settings::Settings;
use crate::visuals::Hud;
use crate::world::ResourceKind;
use crate::GameState;

const SLOT_LEFT: f32 = 8.0;
const SLOT_SIZE: f32 = 56.0;
const SLOT_STEP: f32 = SLOT_SIZE + 6.0;
const PROGRESS_RADIUS: f32 = 12.0;
const PROGRESS_INNER_RADIUS: f32 = 8.5;
const PROGRESS_SEGMENTS: u32 = 48;

struct Recipe {
    result: ItemKind,
    ingredients: &'static [(ItemKind, u32)],
    seconds: f32,
    requires_workbench: bool,
    upgrade_from: Option<ItemKind>,
}

const WOODEN_PICKAXE: Recipe = Recipe {
    result: ItemKind::WoodenPickaxe,
    ingredients: &[(ItemKind::Resource(ResourceKind::Tree), 20)],
    seconds: 2.0,
    requires_workbench: false,
    upgrade_from: None,
};
const CAMPFIRE: Recipe = Recipe {
    result: ItemKind::Campfire,
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 15),
        (ItemKind::Resource(ResourceKind::Rock), 5),
    ],
    seconds: 2.0,
    requires_workbench: false,
    upgrade_from: None,
};
const WORKBENCH: Recipe = Recipe {
    result: ItemKind::Workbench,
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 40),
        (ItemKind::Resource(ResourceKind::Rock), 10),
    ],
    seconds: 5.0,
    requires_workbench: false,
    upgrade_from: None,
};
const STONE_PICKAXE: Recipe = Recipe {
    result: ItemKind::StonePickaxe,
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 40),
        (ItemKind::Resource(ResourceKind::Rock), 20),
    ],
    seconds: 8.0,
    requires_workbench: true,
    upgrade_from: Some(ItemKind::WoodenPickaxe),
};
const GOLDEN_PICKAXE: Recipe = Recipe {
    result: ItemKind::GoldenPickaxe,
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 60),
        (ItemKind::Resource(ResourceKind::Rock), 40),
        (ItemKind::Resource(ResourceKind::Gold), 20),
    ],
    seconds: 11.0,
    requires_workbench: true,
    upgrade_from: Some(ItemKind::StonePickaxe),
};
const RECIPES: [Recipe; 5] = [
    WOODEN_PICKAXE,
    CAMPFIRE,
    WORKBENCH,
    STONE_PICKAXE,
    GOLDEN_PICKAXE,
];

impl Recipe {
    fn already_owned(&self, inventory: &Inventory) -> bool {
        !self.result.stackable()
            && inventory.slots.iter().flatten().any(|stack| {
                stack.kind == self.result
                    || matches!(
                        (self.result, stack.kind),
                        (
                            ItemKind::WoodenPickaxe,
                            ItemKind::StonePickaxe | ItemKind::GoldenPickaxe
                        ) | (ItemKind::StonePickaxe, ItemKind::GoldenPickaxe)
                    )
            })
    }

    fn output(&self, inventory: &Inventory) -> Option<Inventory> {
        if self.already_owned(inventory) {
            return None;
        }
        let mut updated = inventory.clone();
        for &(ingredient, amount) in self.ingredients {
            if !updated.take(ingredient, amount) {
                return None;
            }
        }
        if let Some(previous) = self.upgrade_from {
            let pickaxe = updated
                .slots
                .iter_mut()
                .flatten()
                .find(|stack| stack.kind == previous)?;
            pickaxe.kind = self.result;
            return Some(updated);
        }
        updated.add(self.result, 1).then_some(updated)
    }
}

#[derive(Resource, Default)]
pub(crate) struct Crafting {
    timer: Option<(usize, Timer)>,
    near_workbench: bool,
}

impl Crafting {
    pub(crate) fn is_active(&self) -> bool {
        self.timer.is_some()
    }

    fn slot_visible(&self, recipe: usize, inventory: &Inventory) -> bool {
        if RECIPES[recipe].requires_workbench && !self.near_workbench {
            return false;
        }
        RECIPES[recipe].already_owned(inventory)
            || self
                .timer
                .as_ref()
                .is_some_and(|(active, _)| *active == recipe)
            || RECIPES[recipe].output(inventory).is_some()
    }

    pub(crate) fn blocks_attack(
        &self,
        window: &Window,
        inventory: &Inventory,
        settings: &Settings,
    ) -> bool {
        let Some(cursor) = window.cursor_position() else {
            return false;
        };
        (SLOT_LEFT..SLOT_LEFT + SLOT_SIZE).contains(&cursor.x)
            && RECIPES.iter().enumerate().any(|(recipe, _)| {
                let top = slot_top(settings, recipe);
                (top..top + SLOT_SIZE).contains(&cursor.y) && self.slot_visible(recipe, inventory)
            })
    }

    fn start(&mut self, index: usize, inventory: &Inventory) {
        let recipe = &RECIPES[index];
        if self.timer.is_none()
            && (!recipe.requires_workbench || self.near_workbench)
            && recipe.output(inventory).is_some()
        {
            self.timer = Some((index, Timer::from_seconds(recipe.seconds, TimerMode::Once)));
        }
    }

    fn tick(&mut self, dt: std::time::Duration, inventory: &mut Inventory) {
        let Some((index, timer)) = &mut self.timer else {
            return;
        };
        if timer.tick(dt).is_finished() {
            // Applying the recipe in one operation keeps saves and a full hotbar safe.
            if let Some(updated) = RECIPES[*index].output(inventory) {
                *inventory = updated;
            }
            self.timer = None;
        }
    }
}

fn slot_top(settings: &Settings, recipe: usize) -> f32 {
    let start = match settings.overlay_rows() {
        0 => 8.0,
        4 => 110.0,
        _ => 88.0,
    };
    start + recipe as f32 * SLOT_STEP
}

#[derive(Component)]
pub(crate) struct CraftSlot(usize);

#[derive(Component)]
pub(crate) struct CraftProgress(Handle<Mesh>);

#[derive(Component)]
pub(crate) struct CraftIcon(usize);

pub(crate) fn setup_crafting(
    mut commands: Commands,
    hud: Res<Hud>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (index, recipe) in RECIPES.iter().enumerate() {
        let icon = icon_for(&hud, recipe.result);
        commands
            .spawn((
                CraftSlot(index),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(8.0 + index as f32 * SLOT_STEP),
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
                Pickable::default(),
            ))
            .observe(on_craft_click)
            .with_children(|slot| {
                slot.spawn((
                    CraftIcon(index),
                    Node {
                        width: px(43),
                        height: px(43),
                        ..default()
                    },
                    ImageNode::new(icon),
                    Pickable::IGNORE,
                ));
                if index == 0 {
                    slot.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            bottom: px(4),
                            right: px(5),
                            ..default()
                        },
                        Text::new("20"),
                        TextFont {
                            font: FontSource::Handle(hud.font.clone()),
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.86, 0.67)),
                        Pickable::IGNORE,
                    ));
                }
            });
    }
    let ring = Annulus::new(PROGRESS_INNER_RADIUS, PROGRESS_RADIUS)
        .mesh()
        .resolution(PROGRESS_SEGMENTS)
        .build();
    let fill = meshes.add(ring.clone());
    commands
        .spawn((
            CraftProgress(fill.clone()),
            Mesh2d(meshes.add(ring)),
            MeshMaterial2d(materials.add(Color::srgba(0.04, 0.12, 0.10, 0.8))),
            Transform::default(),
            Visibility::Hidden,
        ))
        .with_children(|indicator| {
            indicator.spawn((
                Mesh2d(fill),
                MeshMaterial2d(materials.add(Color::srgb(0.82, 0.94, 0.58))),
                Transform::from_xyz(0.0, 0.0, 0.01),
            ));
        });
}

fn on_craft_click(
    click: On<PointerClick>,
    state: Res<State<GameState>>,
    inventory: Res<Inventory>,
    mut crafting: ResMut<Crafting>,
    slots: Query<&CraftSlot>,
) {
    if click.button != PointerButton::Primary || *state.get() != GameState::Playing {
        return;
    }
    if let Ok(slot) = slots.get(click.entity) {
        crafting.start(slot.0, &inventory);
    }
}

pub(crate) fn advance_crafting(
    time: Res<Time>,
    mut inventory: ResMut<Inventory>,
    mut crafting: ResMut<Crafting>,
    player: Single<&Transform, With<Player>>,
    benches: Query<&Transform, With<Workbench>>,
) {
    let pos = player.translation.truncate();
    crafting.near_workbench = benches.iter().any(|bench| {
        pos.distance_squared(bench.translation.truncate()) <= WORKBENCH_REACH * WORKBENCH_REACH
    });
    if crafting.timer.is_some() {
        crafting.tick(time.delta(), &mut inventory);
    }
}

pub(crate) fn update_craft_slot(
    state: Res<State<GameState>>,
    settings: Res<Settings>,
    inventory: Res<Inventory>,
    crafting: Res<Crafting>,
    mut slots: Query<(
        &CraftSlot,
        &mut Node,
        &mut Visibility,
        &mut BackgroundColor,
        &mut Pickable,
    )>,
    mut icons: Query<(&CraftIcon, &mut ImageNode)>,
) {
    for (recipe, mut slot, mut visibility, mut background, mut pickable) in &mut slots {
        let visible =
            *state.get() == GameState::Playing && crafting.slot_visible(recipe.0, &inventory);
        visibility.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let top = px(slot_top(&settings, recipe.0));
        if slot.top != top {
            slot.top = top;
        }
        let owned = RECIPES[recipe.0].already_owned(&inventory);
        background.set_if_neq(BackgroundColor(if owned {
            Color::srgba(0.08, 0.14, 0.12, 0.84)
        } else {
            Color::srgba(0.15, 0.32, 0.25, 0.94)
        }));
        pickable.set_if_neq(if owned {
            Pickable::IGNORE
        } else {
            Pickable::default()
        });
    }
    for (recipe, mut icon) in &mut icons {
        icon.color = if RECIPES[recipe.0].already_owned(&inventory) {
            Color::srgba(0.62, 0.65, 0.62, 0.48)
        } else {
            Color::WHITE
        };
    }
}

pub(crate) fn update_crafting_progress(
    state: Res<State<GameState>>,
    crafting: Res<Crafting>,
    player: Single<&Transform, With<Player>>,
    indicator: Single<(&CraftProgress, &mut Transform, &mut Visibility), Without<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (progress, mut transform, mut visibility) = indicator.into_inner();
    let Some((_, timer)) = crafting
        .timer
        .as_ref()
        .filter(|_| *state.get() == GameState::Playing)
    else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    transform.translation = (player.translation.truncate() + Vec2::Y * 62.0).extend(20.0);
    visibility.set_if_neq(Visibility::Visible);

    if let Some(mut mesh) = meshes.get_mut(&progress.0) {
        // Reuse the annulus indices and wind the filled arc clockwise from twelve o'clock.
        let sweep = timer.fraction() * TAU;
        let positions: Vec<[f32; 3]> = (0..=PROGRESS_SEGMENTS)
            .flat_map(|index| {
                let angle = FRAC_PI_2 - sweep * (1.0 - index as f32 / PROGRESS_SEGMENTS as f32);
                let direction = Vec2::from_angle(angle);
                [PROGRESS_INNER_RADIUS, PROGRESS_RADIUS]
                    .map(|radius| (direction * radius).extend(0.0).to_array())
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Stack;
    use std::time::Duration;

    #[test]
    fn craft_started_at_a_workbench_finishes_after_leaving() {
        let mut inventory = Inventory::default();
        assert!(inventory.add(ResourceKind::Tree, 40));
        assert!(inventory.add(ResourceKind::Rock, 20));
        assert!(STONE_PICKAXE.output(&inventory).is_none());
        inventory.slots[7] = Some(Stack {
            kind: ItemKind::WoodenPickaxe,
            n: 1,
        });
        let mut crafting = Crafting::default();
        let recipe = 3;
        assert!(!crafting.slot_visible(recipe, &inventory));
        crafting.start(recipe, &inventory);
        assert!(crafting.timer.is_none());

        crafting.near_workbench = true;
        assert!(crafting.slot_visible(recipe, &inventory));
        crafting.start(recipe, &inventory);
        crafting.tick(Duration::from_secs(5), &mut inventory);
        assert!(crafting.timer.is_some());
        assert!(inventory.slots[7].is_some_and(|stack| stack.kind == ItemKind::WoodenPickaxe));
        crafting.near_workbench = false;
        crafting.tick(Duration::from_secs(3), &mut inventory);
        assert!(crafting.timer.is_none());
        let stacks: Vec<_> = inventory.slots.iter().flatten().collect();
        assert_eq!(stacks.len(), 1);
        assert!(stacks[0].kind == ItemKind::StonePickaxe && stacks[0].n == 1);
        assert!(inventory.slots[7].is_some_and(|stack| stack.kind == ItemKind::StonePickaxe));
        assert!(inventory.add(ResourceKind::Tree, 20));
        assert!(WOODEN_PICKAXE.output(&inventory).is_none());
    }

    #[test]
    fn golden_pickaxe_uses_all_three_materials() {
        let mut inventory = Inventory::default();
        assert!(inventory.add(ResourceKind::Tree, 60));
        assert!(inventory.add(ResourceKind::Rock, 40));
        assert!(inventory.add(ResourceKind::Gold, 19));
        inventory.slots[8] = Some(Stack {
            kind: ItemKind::StonePickaxe,
            n: 1,
        });
        assert!(GOLDEN_PICKAXE.output(&inventory).is_none());
        assert!(inventory.add(ResourceKind::Gold, 1));
        let crafted = GOLDEN_PICKAXE.output(&inventory).unwrap();
        let stacks: Vec<_> = crafted.slots.iter().flatten().collect();
        assert_eq!(stacks.len(), 1);
        assert!(stacks[0].kind == ItemKind::GoldenPickaxe && stacks[0].n == 1);
        assert!(crafted.slots[8].is_some_and(|stack| stack.kind == ItemKind::GoldenPickaxe));
    }

    #[test]
    fn campfire_consumes_both_ingredients_and_stacks() {
        let mut inventory = Inventory::default();
        let mut crafting = Crafting::default();
        assert!(inventory.add(ResourceKind::Tree, 30));
        assert!(inventory.add(ResourceKind::Rock, 4));
        crafting.start(1, &inventory);
        assert!(crafting.timer.is_none());
        assert!(inventory.add(ResourceKind::Rock, 6));
        for _ in 0..2 {
            crafting.start(1, &inventory);
            crafting.tick(Duration::from_secs(2), &mut inventory);
        }
        let stacks: Vec<_> = inventory.slots.iter().flatten().collect();
        assert_eq!(stacks.len(), 1);
        assert!(stacks[0].kind == ItemKind::Campfire && stacks[0].n == 2);
    }

    #[test]
    fn crafting_combines_wood_stacks_and_yields_only_one_pickaxe_after_the_timer() {
        let mut inventory = Inventory::default();
        let mut crafting = Crafting::default();
        assert!(inventory.add(ResourceKind::Tree, 12));
        crafting.start(0, &inventory);
        assert!(crafting.timer.is_none());

        inventory.slots[1] = Some(Stack {
            kind: ResourceKind::Tree.into(),
            n: 8,
        });
        crafting.start(0, &inventory);
        crafting.tick(Duration::from_secs(1), &mut inventory);
        crafting.start(0, &inventory);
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
        assert!(crafting.slot_visible(0, &inventory));

        assert!(inventory.add(ResourceKind::Tree, 20));
        crafting.start(0, &inventory);
        assert!(crafting.timer.is_none());
        assert!(!inventory.add(ItemKind::WoodenPickaxe, 1));
    }
}
