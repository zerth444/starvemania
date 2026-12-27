use bevy::picking::{events::PointerClick, pointer::PointerButton, Pickable};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::campfire::{Campfire, Workbench, WORKBENCH_REACH};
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Station {
    None,
    Workbench,
    Fire,
}

#[derive(Clone, Copy)]
enum Product {
    Item(ItemKind),
    Backpack,
    Hat,
}

struct Recipe {
    result: Product,
    ingredients: &'static [(ItemKind, u32)],
    seconds: f32,
    station: Station,
    upgrade_from: Option<ItemKind>,
}

const WOODEN_PICKAXE: Recipe = Recipe {
    result: Product::Item(ItemKind::WoodenPickaxe),
    ingredients: &[(ItemKind::Resource(ResourceKind::Tree), 20)],
    seconds: 2.0,
    station: Station::None,
    upgrade_from: None,
};
const CAMPFIRE: Recipe = Recipe {
    result: Product::Item(ItemKind::Campfire),
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 15),
        (ItemKind::Resource(ResourceKind::Rock), 5),
    ],
    seconds: 2.0,
    station: Station::None,
    upgrade_from: None,
};
const WORKBENCH: Recipe = Recipe {
    result: Product::Item(ItemKind::Workbench),
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 40),
        (ItemKind::Resource(ResourceKind::Rock), 10),
    ],
    seconds: 5.0,
    station: Station::None,
    upgrade_from: None,
};
const STONE_PICKAXE: Recipe = Recipe {
    result: Product::Item(ItemKind::StonePickaxe),
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 40),
        (ItemKind::Resource(ResourceKind::Rock), 20),
    ],
    seconds: 8.0,
    station: Station::Workbench,
    upgrade_from: Some(ItemKind::WoodenPickaxe),
};
const GOLDEN_PICKAXE: Recipe = Recipe {
    result: Product::Item(ItemKind::GoldenPickaxe),
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 60),
        (ItemKind::Resource(ResourceKind::Rock), 40),
        (ItemKind::Resource(ResourceKind::Gold), 20),
    ],
    seconds: 11.0,
    station: Station::Workbench,
    upgrade_from: Some(ItemKind::StonePickaxe),
};
const WOODEN_SWORD: Recipe = Recipe {
    result: Product::Item(ItemKind::WoodenSword),
    ingredients: &[(ItemKind::Resource(ResourceKind::Tree), 30)],
    seconds: 3.0,
    station: Station::None,
    upgrade_from: None,
};
const STONE_SWORD: Recipe = Recipe {
    result: Product::Item(ItemKind::StoneSword),
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 40),
        (ItemKind::Resource(ResourceKind::Rock), 30),
    ],
    seconds: 8.0,
    station: Station::Workbench,
    upgrade_from: Some(ItemKind::WoodenSword),
};
const GOLDEN_SWORD: Recipe = Recipe {
    result: Product::Item(ItemKind::GoldenSword),
    ingredients: &[
        (ItemKind::Resource(ResourceKind::Tree), 60),
        (ItemKind::Resource(ResourceKind::Rock), 45),
        (ItemKind::Resource(ResourceKind::Gold), 30),
    ],
    seconds: 11.0,
    station: Station::Workbench,
    upgrade_from: Some(ItemKind::StoneSword),
};
const COOK_MEAT: Recipe = Recipe {
    result: Product::Item(ItemKind::CookedMeat),
    ingredients: &[(ItemKind::RawMeat, 1)],
    seconds: 3.0,
    station: Station::Fire,
    upgrade_from: None,
};
const BACKPACK: Recipe = Recipe {
    result: Product::Backpack,
    ingredients: &[(ItemKind::WolfFur, 10), (ItemKind::SpiderWeb, 7)],
    seconds: 30.,
    station: Station::Workbench,
    upgrade_from: None,
};
const RECIPES: [Recipe; 20] = [
    WOODEN_PICKAXE,
    CAMPFIRE,
    WORKBENCH,
    STONE_PICKAXE,
    GOLDEN_PICKAXE,
    WOODEN_SWORD,
    STONE_SWORD,
    GOLDEN_SWORD,
    COOK_MEAT,
    BACKPACK,
    Recipe {
        result: Product::Item(ItemKind::WoodenSpear),
        ..WOODEN_SWORD
    },
    Recipe {
        result: Product::Item(ItemKind::StoneSpear),
        upgrade_from: Some(ItemKind::WoodenSpear),
        ..STONE_SWORD
    },
    Recipe {
        result: Product::Item(ItemKind::GoldenSpear),
        upgrade_from: Some(ItemKind::StoneSpear),
        ..GOLDEN_SWORD
    },
    Recipe {
        result: Product::Hat,
        ingredients: &[(ItemKind::WolfFur, 6), (ItemKind::SpiderWeb, 2)],
        seconds: 8.,
        station: Station::Workbench,
        upgrade_from: None,
    },
    Recipe {
        result: Product::Item(ItemKind::WoodWall),
        ingredients: &[(ItemKind::Resource(ResourceKind::Tree), 12)],
        seconds: 1.,
        station: Station::None,
        upgrade_from: None,
    },
    Recipe {
        result: Product::Item(ItemKind::StoneWall),
        ingredients: &[(ItemKind::Resource(ResourceKind::Rock), 12)],
        seconds: 2.,
        station: Station::Workbench,
        upgrade_from: None,
    },
    Recipe {
        result: Product::Item(ItemKind::Door),
        ingredients: &[(ItemKind::Resource(ResourceKind::Tree), 18)],
        seconds: 2.,
        station: Station::None,
        upgrade_from: None,
    },
    Recipe {
        result: Product::Item(ItemKind::Spikes),
        ingredients: &[
            (ItemKind::Resource(ResourceKind::Tree), 15),
            (ItemKind::Resource(ResourceKind::Rock), 5),
        ],
        seconds: 2.,
        station: Station::None,
        upgrade_from: None,
    },
    Recipe {
        result: Product::Item(ItemKind::Chest),
        ingredients: &[
            (ItemKind::Resource(ResourceKind::Tree), 25),
            (ItemKind::Resource(ResourceKind::Rock), 5),
        ],
        seconds: 4.,
        station: Station::Workbench,
        upgrade_from: None,
    },
    Recipe {
        result: Product::Item(ItemKind::LargeFire),
        ingredients: &[
            (ItemKind::Resource(ResourceKind::Tree), 35),
            (ItemKind::Resource(ResourceKind::Rock), 15),
        ],
        seconds: 5.,
        station: Station::Workbench,
        upgrade_from: None,
    },
];

impl Recipe {
    fn already_owned(&self, inventory: &Inventory) -> bool {
        let Product::Item(result) = self.result else {
            return if matches!(self.result, Product::Hat) {
                inventory.hat
            } else {
                inventory.has_backpack()
            };
        };
        !result.stackable()
            && inventory.slots.iter().flatten().any(|stack| {
                stack.kind == result
                    || result
                        .spear_rank()
                        .zip(stack.kind.spear_rank())
                        .is_some_and(|(desired, owned)| owned > desired)
                    || result
                        .sword_rank()
                        .zip(stack.kind.sword_rank())
                        .is_some_and(|(desired, owned)| owned > desired)
                    || matches!(
                        (result, stack.kind),
                        (
                            ItemKind::WoodenPickaxe,
                            ItemKind::StonePickaxe | ItemKind::GoldenPickaxe
                        ) | (ItemKind::StonePickaxe, ItemKind::GoldenPickaxe)
                    )
            })
    }

    fn has_inputs(&self, inventory: &Inventory) -> bool {
        self.upgrade_from
            .is_none_or(|kind| inventory.count(kind) > 0)
            && self
                .ingredients
                .iter()
                .all(|&(kind, n)| inventory.count(kind) >= u64::from(n))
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
        let Product::Item(result) = self.result else {
            if matches!(self.result, Product::Hat) {
                updated.hat = true
            } else {
                updated.equip_backpack();
            }
            return Some(updated);
        };
        if let Some(previous) = self.upgrade_from {
            let tool = updated
                .slots
                .iter_mut()
                .flatten()
                .find(|stack| stack.kind == previous)?;
            tool.kind = result;
            return Some(updated);
        }
        updated.add(result, 1).then_some(updated)
    }
}

#[derive(Resource, Default)]
pub(crate) struct Crafting {
    timer: Option<(usize, Timer)>,
    near_workbench: bool,
    near_fire: bool,
    no_space: bool,
}

impl Crafting {
    pub(crate) fn is_active(&self) -> bool {
        self.timer.is_some()
    }

    fn station_available(&self, station: Station) -> bool {
        match station {
            Station::None => true,
            Station::Workbench => self.near_workbench,
            Station::Fire => self.near_fire,
        }
    }

    fn slot_visible(&self, recipe: usize, inventory: &Inventory) -> bool {
        if !self.station_available(RECIPES[recipe].station) {
            return false;
        }
        RECIPES[recipe].already_owned(inventory)
            || self
                .timer
                .as_ref()
                .is_some_and(|(active, _)| *active == recipe)
            || RECIPES[recipe].has_inputs(inventory)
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
        RECIPES.iter().enumerate().any(|(recipe, _)| {
            let position = slot_position(settings, recipe, window.height());
            (position.x..position.x + SLOT_SIZE).contains(&cursor.x)
                && (position.y..position.y + SLOT_SIZE).contains(&cursor.y)
                && self.slot_visible(recipe, inventory)
        })
    }

    fn start(&mut self, index: usize, inventory: &Inventory) {
        let recipe = &RECIPES[index];
        if self.timer.is_some()
            || !self.station_available(recipe.station)
            || recipe.already_owned(inventory)
            || !recipe.has_inputs(inventory)
        {
            return;
        }
        if recipe.output(inventory).is_none() {
            self.no_space = true;
            return;
        }
        self.timer = Some((index, Timer::from_seconds(recipe.seconds, TimerMode::Once)));
    }

    fn tick(&mut self, dt: std::time::Duration, inventory: &mut Inventory) {
        if self
            .timer
            .as_ref()
            .is_some_and(|(index, _)| RECIPES[*index].station == Station::Fire)
            && !self.near_fire
        {
            // Leaving the heat (or letting the fire go out) cancels without spending meat.
            self.timer = None;
            return;
        }
        let Some((index, timer)) = &mut self.timer else {
            return;
        };
        if timer.tick(dt).is_finished() {
            // Applying the recipe in one operation keeps saves and a full hotbar safe.
            if let Some(updated) = RECIPES[*index].output(inventory) {
                *inventory = updated;
            } else if RECIPES[*index].has_inputs(inventory)
                && !RECIPES[*index].already_owned(inventory)
            {
                self.no_space = true;
            }
            self.timer = None;
        }
    }
}

fn slot_position(settings: &Settings, recipe: usize, height: f32) -> Vec2 {
    let start = match settings.overlay_rows() {
        0 => 8.0,
        4 => 110.0,
        _ => 88.0,
    };
    let rows = if height < 650.0 { 3 } else { 5 };
    Vec2::new(
        SLOT_LEFT + (recipe / rows) as f32 * SLOT_STEP,
        start + (recipe % rows) as f32 * SLOT_STEP,
    )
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
        let icon = match recipe.result {
            Product::Item(kind) => icon_for(&hud, kind),
            Product::Backpack => hud.backpack.clone(),
            Product::Hat => hud.hat.clone(),
        };
        commands
            .spawn((
                CraftSlot(index),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(8.0 + (index % 5) as f32 * SLOT_STEP),
                    left: px(SLOT_LEFT + (index / 5) as f32 * SLOT_STEP),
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
    mut notice: ResMut<crate::hud::Notice>,
    time: Res<Time>,
    mut inventory: ResMut<Inventory>,
    mut crafting: ResMut<Crafting>,
    player: Single<&Transform, With<Player>>,
    benches: Query<&Transform, With<Workbench>>,
    fires: Query<(&Transform, &Campfire)>,
) {
    let pos = player.translation.truncate();
    crafting.near_workbench = benches.iter().any(|bench| {
        pos.distance_squared(bench.translation.truncate()) <= WORKBENCH_REACH * WORKBENCH_REACH
    });
    crafting.near_fire = fires
        .iter()
        .any(|(transform, fire)| fire.warms(transform.translation.truncate(), pos));
    if crafting.timer.is_some() {
        crafting.tick(time.delta(), &mut inventory);
    }
    if crafting.no_space {
        notice.show("Not enough inventory space");
        crafting.no_space = false;
    }
}

pub(crate) fn update_craft_slot(
    state: Res<State<GameState>>,
    settings: Res<Settings>,
    inventory: Res<Inventory>,
    crafting: Res<Crafting>,
    window: Single<&Window>,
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
        let position = slot_position(&settings, recipe.0, window.height());
        let (left, top) = (px(position.x), px(position.y));
        if slot.top != top || slot.left != left {
            slot.top = top;
            slot.left = left;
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
    fn full_inventory_keeps_recipes_visible_without_spending_materials() {
        let mut inv = Inventory::default();
        inv.slots.fill(Some(Stack {
            kind: ResourceKind::Tree.into(),
            n: 50,
        }));
        let mut craft = Crafting::default();
        assert!(craft.slot_visible(0, &inv));
        craft.start(0, &inv);
        assert!(craft.no_space && !craft.is_active());
        assert_eq!(inv.count(ResourceKind::Tree.into()), 400);
        inv.slots[0].as_mut().unwrap().n = 20;
        craft.start(0, &inv);
        assert!(craft.is_active());
    }

    #[test]
    fn backpack_equips_once_without_a_free_slot() {
        let mut inv = Inventory::default();
        inv.add(ItemKind::WolfFur, 10);
        inv.add(ItemKind::SpiderWeb, 6);
        for kind in [
            ItemKind::RawMeat,
            ItemKind::CookedMeat,
            ItemKind::Campfire,
            ItemKind::Workbench,
            ItemKind::GoldenPickaxe,
            ItemKind::GoldenSword,
        ] {
            assert!(inv.add(kind, 1));
        }
        let mut craft = Crafting::default();
        let index = RECIPES
            .iter()
            .position(|r| matches!(r.result, Product::Backpack))
            .unwrap();
        assert!(BACKPACK.output(&inv).is_none());
        inv.add(ItemKind::SpiderWeb, 1);
        assert!(inv.slots.iter().all(Option::is_some));
        craft.start(index, &inv);
        assert!(!craft.is_active());
        craft.near_workbench = true;
        assert!(craft.slot_visible(index, &inv));
        craft.start(index, &inv);
        craft.near_workbench = false;
        craft.tick(Duration::from_secs(29), &mut inv);
        assert!(!inv.has_backpack());
        craft.tick(Duration::from_secs(1), &mut inv);
        assert!(inv.has_backpack());
        assert_eq!(inv.slots.len(), 12);
        assert_eq!(inv.slots.iter().flatten().count(), 6);
        assert_eq!(
            inv.count(ItemKind::WolfFur) + inv.count(ItemKind::SpiderWeb),
            0
        );
        inv.add(ItemKind::WolfFur, 10);
        inv.add(ItemKind::SpiderWeb, 7);
        assert!(BACKPACK.output(&inv).is_none());
    }

    #[test]
    fn spear_upgrades_keep_slot_and_do_not_replace_sword() {
        let mut inv = Inventory::default();
        inv.add(ItemKind::GoldenSword, 1);
        inv.add(ResourceKind::Tree, 130);
        inv.add(ResourceKind::Rock, 75);
        inv.add(ResourceKind::Gold, 30);
        let mut craft = Crafting::default();
        for (index, kind) in [
            (10, ItemKind::WoodenSpear),
            (11, ItemKind::StoneSpear),
            (12, ItemKind::GoldenSpear),
        ] {
            if index > 10 {
                craft.start(index, &inv);
                assert!(!craft.is_active());
            }
            craft.near_workbench = true;
            craft.start(index, &inv);
            craft.near_workbench = false;
            craft.tick(Duration::from_secs(12), &mut inv);
            assert!(inv.slots[4].is_some_and(|s| s.kind == kind));
            assert_eq!(inv.count(ItemKind::GoldenSword), 1);
        }
    }
    #[test]
    fn sword_upgrades_preserve_the_slot_and_charge_approved_costs() {
        let mut inventory = Inventory::default();
        for (kind, amount) in [
            (ResourceKind::Tree, 130),
            (ResourceKind::Rock, 75),
            (ResourceKind::Gold, 30),
        ] {
            assert!(inventory.add(kind, amount));
        }
        let mut craft = Crafting::default();
        assert!(craft.slot_visible(5, &inventory));
        craft.start(5, &inventory);
        craft.tick(Duration::from_secs(3), &mut inventory);
        let sword_slot = inventory
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.kind == ItemKind::WoodenSword))
            .unwrap();
        assert_eq!(inventory.count(ResourceKind::Tree.into()), 100);
        assert!(!craft.slot_visible(6, &inventory));
        craft.start(6, &inventory);
        assert!(!craft.is_active());
        craft.near_workbench = true;
        assert!(craft.slot_visible(6, &inventory));
        assert!(GOLDEN_SWORD.output(&inventory).is_none());
        assert!(WOODEN_SWORD.output(&inventory).is_none());
        craft.start(6, &inventory);
        craft.near_workbench = false;
        craft.tick(Duration::from_secs(8), &mut inventory);
        assert!(inventory.slots[sword_slot].is_some_and(|s| s.kind == ItemKind::StoneSword));
        assert_eq!(inventory.count(ResourceKind::Rock.into()), 45);
        assert!(!craft.slot_visible(7, &inventory));
        craft.near_workbench = true;
        assert!(craft.slot_visible(7, &inventory));
        craft.start(7, &inventory);
        craft.near_workbench = false;
        craft.tick(Duration::from_secs(11), &mut inventory);
        assert!(inventory.slots[sword_slot].is_some_and(|s| s.kind == ItemKind::GoldenSword));
        for kind in [ResourceKind::Tree, ResourceKind::Rock, ResourceKind::Gold] {
            assert_eq!(inventory.count(kind.into()), 0);
        }
    }

    #[test]
    fn cooking_requires_an_active_fire_and_cancels_without_consuming_raw_meat() {
        let mut inventory = Inventory::default();
        assert!(inventory.add(ItemKind::RawMeat, 2));
        let mut craft = Crafting::default();
        craft.start(8, &inventory);
        assert!(!craft.is_active());
        craft.near_fire = true;
        craft.start(8, &inventory);
        craft.tick(Duration::from_secs(2), &mut inventory);
        craft.near_fire = false;
        craft.tick(Duration::from_secs(1), &mut inventory);
        assert!(!craft.is_active());
        assert_eq!(inventory.count(ItemKind::RawMeat), 2);
        assert_eq!(inventory.count(ItemKind::CookedMeat), 0);
        craft.near_fire = true;
        craft.start(8, &inventory);
        craft.tick(Duration::from_secs(3), &mut inventory);
        assert_eq!(inventory.count(ItemKind::RawMeat), 1);
        assert_eq!(inventory.count(ItemKind::CookedMeat), 1);
        assert_eq!(
            ItemKind::RawMeat.hunger_restore().unwrap() * 2.0,
            ItemKind::CookedMeat.hunger_restore().unwrap()
        );
    }

    #[test]
    fn native_cooking_uses_the_same_radius_that_keeps_players_warm() {
        let mut world = World::new();
        world.init_resource::<Crafting>();
        world.init_resource::<crate::hud::Notice>();
        world.init_resource::<Time>();
        let mut inventory = Inventory::default();
        assert!(inventory.add(ItemKind::RawMeat, 1));
        world.insert_resource(inventory);
        let player = world.spawn((Player, Transform::default())).id();
        let fire = crate::campfire::HEAT_RADIUS;
        world.spawn((Campfire::lit(), Transform::from_xyz(fire - 1.0, 0.0, 0.0)));
        world.run_system_cached(advance_crafting).unwrap();
        assert!(world.resource::<Crafting>().near_fire);
        world.resource_scope(|world, mut crafting: Mut<Crafting>| {
            crafting.start(8, world.resource::<Inventory>());
        });
        world.get_mut::<Transform>(player).unwrap().translation.x = -3.0;
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(3));
        world.run_system_cached(advance_crafting).unwrap();
        assert!(!world.resource::<Crafting>().is_active());
        assert_eq!(world.resource::<Inventory>().count(ItemKind::RawMeat), 1);
        assert_eq!(world.resource::<Inventory>().count(ItemKind::CookedMeat), 0);
    }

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
        inventory.slots[7] = Some(Stack {
            kind: ItemKind::StonePickaxe,
            n: 1,
        });
        assert!(GOLDEN_PICKAXE.output(&inventory).is_none());
        assert!(inventory.add(ResourceKind::Gold, 1));
        let crafted = GOLDEN_PICKAXE.output(&inventory).unwrap();
        let stacks: Vec<_> = crafted.slots.iter().flatten().collect();
        assert_eq!(stacks.len(), 1);
        assert!(stacks[0].kind == ItemKind::GoldenPickaxe && stacks[0].n == 1);
        assert!(crafted.slots[7].is_some_and(|stack| stack.kind == ItemKind::GoldenPickaxe));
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
