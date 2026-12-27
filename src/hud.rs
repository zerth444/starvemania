use bevy::color::Mix;
use bevy::input::mouse::MouseWheel;
use bevy::picking::events::{PointerClick, PointerDragDrop, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource};

use crate::campfire::PlacementPreview;
use crate::inventory::{Inventory, ItemKind, HOTBAR_SLOTS, MAX_SLOTS};
use crate::survival::{RunEnded, StatKind, Stats};
use crate::visuals::{
    Hud, Shared, StatArt, COL_BODY, STAT_BAR_H, STAT_BAR_W, STAT_FILL_H, STAT_FILL_LEFT,
    STAT_FILL_TOP, STAT_ICON_SIZE, STAT_TRACK_LEFT,
};
use crate::world::ResourceKind;
use crate::GameState;

const NOTICE_IN: f32 = 0.18; // появление, сек
const NOTICE_HOLD: f32 = 1.8; // показ, сек
const NOTICE_OUT: f32 = 0.45; // исчезновение, сек

const SLOT_SIZE: f32 = 64.0;
const SLOT_GAP: f32 = 4.0;
pub(crate) fn hotbar_width(slots: usize) -> f32 {
    slots as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP
}
pub(crate) const HOTBAR_TOP: f32 = SLOT_SIZE + 8.0;

// Шкалы выживания над хотбаром
const STATS_BAR_WIDTH: f32 = STAT_BAR_W;
const STATS_BAR_HEIGHT: f32 = STAT_ICON_SIZE;
const STATS_GAP: f32 = 6.0;
const STATS_BOTTOM: f32 = HOTBAR_TOP + 6.0;
pub(crate) const STATS_TOP: f32 = STATS_BOTTOM + STATS_BAR_HEIGHT;
pub(crate) const STATS_TOTAL_WIDTH: f32 = 4.0 * STATS_BAR_WIDTH + 3.0 * STATS_GAP;
const NOTICE_BOTTOM: f32 = STATS_TOP + 12.0;
const STATS_TRACK_TOP: f32 = (STATS_BAR_HEIGHT - STAT_BAR_H) * 0.5;
const STAT_LEVELS: f32 = 12.0;
const STAT_ANIMATION_SECS: f32 = 0.90;
pub(crate) const HEALTH_FLASH_SECS: f32 = STAT_ANIMATION_SECS;
pub(crate) const DAMAGE_FLASH_COLOR: Color = Color::srgb(1.0, 0.24, 0.22);
pub(crate) const HEALTH_FLASH_PEAK: f32 = 0.85;

pub(crate) fn health_flash_strength(elapsed: f32) -> f32 {
    if !(0.0..HEALTH_FLASH_SECS).contains(&elapsed) {
        return 0.0;
    }
    ((elapsed / HEALTH_FLASH_SECS) * std::f32::consts::PI).sin() * HEALTH_FLASH_PEAK
}

const SLOT_BG: Color = Color::srgba(0.13, 0.36, 0.37, 0.50);
const SLOT_EDGE: Color = Color::srgba(0.30, 0.58, 0.60, 0.30);
const SLOT_BG_SEL: Color = Color::srgba(0.19, 0.44, 0.48, 0.54);
const SLOT_EDGE_SEL: Color = Color::srgba(0.48, 0.72, 0.75, 0.44);
const SLOT_INDEX: Color = Color::srgba(0.82, 0.94, 0.93, 0.80);
const SLOT_COUNT: Color = Color::srgb(1.0, 1.0, 1.0);

#[derive(Component)]
pub(crate) struct Slot(usize);
#[derive(Component)]
pub(crate) struct SlotIcon(usize);
#[derive(Component)]
pub(crate) struct SlotCount(usize);
#[derive(Component)]
pub(crate) struct StatPart(StatKind);

#[derive(Component)]
pub(crate) struct StatFill {
    kind: StatKind,
    losing_health: bool,
    start: f32,
    target: f32,
    elapsed: f32,
}

impl StatFill {
    fn new(kind: StatKind) -> Self {
        Self {
            kind,
            losing_health: false,
            start: 100.0,
            target: 100.0,
            elapsed: STAT_ANIMATION_SECS,
        }
    }

    fn advance(&mut self, value: f32, dt: f32) -> f32 {
        let target = if self.kind == StatKind::Health {
            value
        } else {
            stat_display_level(value)
        };
        if target != self.target {
            self.losing_health = target < self.target;
            self.start = self.displayed();
            self.target = target;
            self.elapsed = 0.0;
        }
        self.elapsed = (self.elapsed + dt).min(STAT_ANIMATION_SECS);
        self.displayed()
    }

    fn displayed(&self) -> f32 {
        let t = self.elapsed / STAT_ANIMATION_SECS;
        let eased = t * t * t * (t * (6.0 * t - 15.0) + 10.0);
        self.start + (self.target - self.start) * eased
    }

    fn health_tint(&self) -> Color {
        if self.elapsed >= STAT_ANIMATION_SECS || self.start == self.target {
            return COL_BODY;
        }
        let color = if self.losing_health {
            DAMAGE_FLASH_COLOR
        } else {
            Color::srgb(0.35, 0.94, 0.43)
        };
        COL_BODY.mix(&color, health_flash_strength(self.elapsed))
    }
}

fn stat_display_level(value: f32) -> f32 {
    let value = value.clamp(0.0, 100.0);
    let level = (value * STAT_LEVELS / 100.0).round();
    let level = if value > 0.0 { level.max(1.0) } else { 0.0 };
    level * 100.0 / STAT_LEVELS
}
#[derive(Component)]
pub(crate) struct DragGhost;
#[derive(Component)]
pub(crate) struct NoticeRoot;
#[derive(Component)]
pub(crate) struct NoticePill;
#[derive(Component)]
pub(crate) struct NoticeText;

#[derive(Resource, Default)]
pub(crate) struct DragState {
    pub(crate) from: Option<usize>,
    kind: Option<ItemKind>,
}

/// Уведомление над хотбаром (например, «нельзя добыть руками»).
#[derive(Resource, Default)]
pub(crate) struct Notice {
    text: String,
    age: f32,
    active: bool,
}

impl Notice {
    pub(crate) fn show(&mut self, text: &str) {
        if !self.active || self.text != text {
            self.text = text.to_string();
            self.age = 0.0;
        } else if self.age > NOTICE_IN {
            // повторный триггер — продлеваем показ, не проигрывая появление заново
            self.age = NOTICE_IN;
        }
        self.active = true;
    }
}

#[derive(Resource)]
pub(crate) struct SelectedSlot {
    active: Option<usize>,
    before_placement: Option<usize>,
}

impl Default for SelectedSlot {
    fn default() -> Self {
        Self {
            active: Some(0),
            before_placement: None,
        }
    }
}

impl SelectedSlot {
    fn can_select(index: usize, inventory: &Inventory) -> bool {
        index < inventory.slots.len()
            && !inventory.slots[index].is_some_and(|stack| stack.kind.is_material())
    }

    fn select(&mut self, index: usize, inventory: &Inventory) {
        if self.active == Some(index) || !Self::can_select(index, inventory) {
            return;
        }
        let placing = inventory.slots[index].is_some_and(|stack| stack.kind.is_placeable());
        if !placing {
            self.before_placement = None;
        } else if !self.item(inventory).is_some_and(ItemKind::is_placeable) {
            self.before_placement = self.active;
        }
        self.active = Some(index);
    }

    pub(crate) fn item(&self, inventory: &Inventory) -> Option<ItemKind> {
        let index = self
            .active
            .filter(|&index| Self::can_select(index, inventory))?;
        inventory.slots[index].map(|stack| stack.kind)
    }

    pub(crate) fn finish_placement(&mut self, inventory: &Inventory) {
        self.active = self
            .before_placement
            .take()
            .filter(|&index| Self::can_select(index, inventory));
    }

    pub(crate) fn take_placement(&mut self, inventory: &mut Inventory) {
        if let Some(index) = self.active {
            inventory.take_one(index);
        }
        self.finish_placement(inventory);
    }

    pub(crate) fn tool(&self, inventory: &Inventory) -> Option<ItemKind> {
        self.item(inventory)
            .filter(|item| item.weapon())
            .or_else(|| self.pickaxe(inventory))
    }

    pub(crate) fn pickaxe(&self, inventory: &Inventory) -> Option<ItemKind> {
        self.item(inventory).filter(|kind| {
            matches!(
                kind,
                ItemKind::WoodenPickaxe | ItemKind::StonePickaxe | ItemKind::GoldenPickaxe
            )
        })
    }
}

pub(crate) fn icon_for(hud: &Hud, kind: ItemKind) -> Handle<Image> {
    match kind {
        ItemKind::Resource(ResourceKind::Tree) => hud.wood.clone(),
        ItemKind::Resource(ResourceKind::Rock) => hud.stone.clone(),
        ItemKind::Resource(ResourceKind::Gold) => hud.gold.clone(),
        ItemKind::Resource(ResourceKind::Berry) => hud.berry.clone(),
        ItemKind::WoodenPickaxe => hud.wooden_pickaxe.clone(),
        ItemKind::StonePickaxe => hud.stone_pickaxe.clone(),
        ItemKind::GoldenPickaxe => hud.golden_pickaxe.clone(),
        ItemKind::WoodenSword => hud.sword_icons[0].clone(),
        ItemKind::StoneSword => hud.sword_icons[1].clone(),
        ItemKind::GoldenSword => hud.sword_icons[2].clone(),
        ItemKind::RawMeat => hud.raw_meat.clone(),
        ItemKind::CookedMeat => hud.cooked_meat.clone(),
        ItemKind::SpiderWeb => hud.web.clone(),
        ItemKind::WolfFur => hud.wolf_fur.clone(),
        ItemKind::Campfire => hud.campfire.clone(),
        ItemKind::Workbench => hud.workbench.clone(),
        ItemKind::WoodenSpear => hud.shelter[0].clone(),
        ItemKind::StoneSpear => hud.shelter[1].clone(),
        ItemKind::GoldenSpear => hud.shelter[2].clone(),
        ItemKind::WoodWall => hud.shelter[3].clone(),
        ItemKind::StoneWall => hud.shelter[4].clone(),
        ItemKind::Door => hud.shelter[5].clone(),
        ItemKind::Spikes => hud.shelter[6].clone(),
        ItemKind::Chest => hud.shelter[7].clone(),
        ItemKind::LargeFire => hud.shelter[8].clone(),
    }
}

/// Число количества: белое, с тёмной обводкой (8 копий текста со смещением). Пока слот пуст — текст пустой.
fn count_text(slot: &mut ChildSpawnerCommands<'_>, idx: usize, font: &Handle<Font>) {
    let outline = Color::srgb(0.03, 0.13, 0.14);
    let offsets: [(f32, f32); 8] = [
        (-1.3, 0.0),
        (1.3, 0.0),
        (0.0, -1.3),
        (0.0, 1.3),
        (-1.0, -1.0),
        (1.0, -1.0),
        (-1.0, 1.0),
        (1.0, 1.0),
    ];
    let tf = TextFont {
        font: FontSource::Handle(font.clone()),
        font_size: FontSize::Px(15.0),
        ..default()
    };
    for (dx, dy) in offsets {
        slot.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(1.0 - dy),
                right: px(5.0 - dx),
                ..default()
            },
            Text::new(""),
            tf.clone(),
            TextColor(outline),
            SlotCount(idx),
            Pickable::IGNORE,
        ));
    }
    slot.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(1),
            right: px(5),
            ..default()
        },
        Text::new(""),
        tf,
        TextColor(SLOT_COUNT),
        SlotCount(idx),
        Pickable::IGNORE,
    ));
}

fn stat_art(hud: &Hud, kind: StatKind) -> &StatArt {
    &hud.stats[kind.index()]
}

/// Одна шкала: гладкие текстуры трека и заливки, круглая иконка слева.
fn spawn_stat_bar(row: &mut ChildSpawnerCommands<'_>, kind: StatKind, hud: &Hud) {
    let art = stat_art(hud, kind);
    row.spawn((
        Node {
            width: px(STATS_BAR_WIDTH),
            min_width: px(STAT_TRACK_LEFT + 8.0),
            height: px(STATS_BAR_HEIGHT),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|bar| {
        // трек с рамкой
        bar.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(STAT_TRACK_LEFT),
                top: px(STATS_TRACK_TOP),
                right: px(0),
                height: px(STAT_BAR_H),
                ..default()
            },
            StatPart(kind),
            ImageNode::new(art.track.clone()).with_mode(NodeImageMode::Stretch),
            Pickable::IGNORE,
        ));

        // Заливка занимает долю доступной ширины трека.
        bar.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(STAT_FILL_LEFT),
                top: px(STAT_FILL_TOP),
                right: px(2),
                height: px(STAT_FILL_H),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|area| {
            area.spawn((
                StatFill::new(kind),
                Node {
                    width: percent(100),
                    height: px(STAT_FILL_H),
                    ..default()
                },
                StatPart(kind),
                ImageNode::new(art.fill.clone()).with_mode(NodeImageMode::Stretch),
                Pickable::IGNORE,
            ));
        });

        // круглая иконка
        bar.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(STAT_ICON_SIZE),
                height: px(STAT_ICON_SIZE),
                ..default()
            },
            StatPart(kind),
            ImageNode::new(art.icon.clone()),
            Pickable::IGNORE,
        ));

        // белый глиф поверх иконки
        bar.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px((STAT_ICON_SIZE - 16.0) * 0.5),
                top: px((STAT_ICON_SIZE - 16.0) * 0.5),
                width: px(16),
                height: px(16),
                ..default()
            },
            StatPart(kind),
            ImageNode::new(art.glyph.clone()),
            Pickable::IGNORE,
        ));
    });
}

fn spawn_stat_bars(commands: &mut Commands, hud: &Hud) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(STATS_BOTTOM),
                width: percent(100),
                justify_content: JustifyContent::Center,
                column_gap: px(STATS_GAP),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for kind in [
                StatKind::Health,
                StatKind::Hunger,
                StatKind::Cold,
                StatKind::Thirst,
            ] {
                spawn_stat_bar(row, kind, hud);
            }
        });
}

pub(crate) fn setup_ui(mut commands: Commands, hud: Res<Hud>) {
    // Уведомление над хотбаром: плашка с белым текстом (невидима, пока нет сообщения)
    commands
        .spawn((
            NoticeRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(NOTICE_BOTTOM),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                NoticePill,
                Node {
                    padding: UiRect::axes(px(18), px(7)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                Pickable::IGNORE,
            ))
            .with_children(|pill| {
                pill.spawn((
                    NoticeText,
                    Text::new(""),
                    TextFont {
                        font: FontSource::Handle(hud.font.clone()),
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
                    Pickable::IGNORE,
                ));
            });
        });

    // «Призрак» предмета, который тащат мышью
    commands.spawn((
        DragGhost,
        Node {
            position_type: PositionType::Absolute,
            width: px(48),
            height: px(48),
            ..default()
        },
        ImageNode::default(),
        Visibility::Hidden,
        GlobalZIndex(100),
        Pickable::IGNORE,
    ));

    // Хотбар: ряд слотов снизу, как в starve.io
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(8),
                width: percent(100),
                justify_content: JustifyContent::Center,
                column_gap: px(SLOT_GAP),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for i in 0..MAX_SLOTS {
                let selected = i == 0;

                row.spawn((
                    Slot(i),
                    Node {
                        display: if i < HOTBAR_SLOTS {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        width: px(SLOT_SIZE),
                        height: px(SLOT_SIZE),
                        border: UiRect::all(px(1)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(if selected { SLOT_BG_SEL } else { SLOT_BG }),
                    BorderColor::all(if selected { SLOT_EDGE_SEL } else { SLOT_EDGE }),
                ))
                .observe(on_slot_click)
                .observe(on_slot_drag_start)
                .observe(on_slot_drag_end)
                .observe(on_slot_drop)
                .with_children(|slot| {
                    // иконка (скрыта, пока слот пуст)
                    slot.spawn((
                        Node {
                            width: px(48),
                            height: px(48),
                            ..default()
                        },
                        ImageNode::default(),
                        Visibility::Hidden,
                        SlotIcon(i),
                        Pickable::IGNORE,
                    ));
                    // номер слота — сверху слева
                    // The HUD font lacks '='. Draw both punctuation keys as short strokes.
                    if i >= 10 {
                        for line in 0..(i - 9) {
                            slot.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    top: px(if i == 10 { 8 } else { 6 + 4 * line as i32 }),
                                    left: px(6),
                                    width: px(7),
                                    height: px(2),
                                    border_radius: BorderRadius::all(px(1)),
                                    ..default()
                                },
                                BackgroundColor(SLOT_INDEX),
                                Pickable::IGNORE,
                            ));
                        }
                    } else {
                        slot.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: px(1),
                                left: px(6),
                                ..default()
                            },
                            Text::new(((i + 1) % 10).to_string()),
                            TextFont {
                                font: FontSource::Handle(hud.font.clone()),
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(SLOT_INDEX),
                            Pickable::IGNORE,
                        ));
                    }
                    // количество — снизу справа
                    count_text(slot, i, &hud.font);
                });
            }
        });

    // Шкалы HP, голода, холода и жажды — над хотбаром
    spawn_stat_bars(&mut commands, &hud);
}

// ----------------------- Перетаскивание предметов -----------------------------

fn on_slot_click(
    ev: On<PointerClick>,
    slots: Query<&Slot>,
    drag: Res<DragState>,
    state: Res<State<GameState>>,
    mut inv: ResMut<Inventory>,
    mut stats: ResMut<Stats>,
    mut selected: ResMut<SelectedSlot>,
    mut commands: Commands,
    mut next: ResMut<NextState<GameState>>,
    mut buildings: Query<&mut crate::shelter::Building>,
    mut notice: Option<ResMut<Notice>>,
    previews: Query<(), With<PlacementPreview>>,
) {
    if ev.button != PointerButton::Primary
        || drag.from.is_some()
        || *state.get() != GameState::Playing
    {
        return;
    }
    if let Ok(slot) = slots.get(ev.entity) {
        if slot.0 >= inv.slots.len() {
            return;
        }
        if let Some(mut chest) = buildings
            .iter_mut()
            .find(|b| b.kind == ItemKind::Chest && b.open)
        {
            if let Some(n) = notice.as_mut() {
                crate::shelter::transfer(&mut inv, &mut chest.storage, slot.0, n);
            }
            return;
        }
        if let Some(food) = inv.slots[slot.0]
            .map(|stack| stack.kind)
            .filter(|kind| kind.hunger_restore().is_some())
        {
            inv.take_one(slot.0);
            if stats.eat_food(food) {
                commands.init_resource::<RunEnded>();
                next.set(GameState::MainMenu);
            }
        } else if SelectedSlot::can_select(slot.0, &inv) {
            selected.select(slot.0, &inv);
            if selected.item(&inv).is_some_and(ItemKind::is_placeable) && previews.is_empty() {
                PlacementPreview::begin(&mut commands);
            }
        }
    }
}

fn on_slot_drag_start(
    ev: On<PointerDragStart>,
    slots: Query<&Slot>,
    inv: Res<Inventory>,
    mut drag: ResMut<DragState>,
) {
    if ev.button != PointerButton::Primary {
        return;
    }
    if let Ok(slot) = slots.get(ev.entity) {
        if slot.0 >= inv.slots.len() {
            return;
        }
        if let Some(stack) = inv.slots[slot.0] {
            drag.from = Some(slot.0);
            drag.kind = Some(stack.kind);
        }
    }
}

fn on_slot_drag_end(
    ev: On<PointerDragEnd>,
    mut drag: ResMut<DragState>,
    mut commands: Commands,
    state: Res<State<GameState>>,
    window: Single<&Window>,
    player: Single<&Transform, With<crate::player::Player>>,
    mut inv: ResMut<Inventory>,
    mut selected: ResMut<SelectedSlot>,
    hud: Res<Hud>,
    crafting: Res<crate::crafting::Crafting>,
    settings: Res<crate::settings::Settings>,
    obstacles: Query<(&Transform, &crate::world::Collider), Without<crate::player::Player>>,
    bags: Query<&Transform, With<crate::bags::Bag>>,
) {
    if ev.button != PointerButton::Primary {
        return;
    }
    let Some(index) = drag.from.take() else {
        return;
    };
    let kind = drag.kind.take();
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if *state.get() != GameState::Playing
        || cursor_over_hotbar(&window, &inv)
        || crafting.blocks_attack(&window, &inv, &settings)
    {
        return;
    }
    let Some(stack) = inv
        .slots
        .get(index)
        .copied()
        .flatten()
        .filter(|s| Some(s.kind) == kind)
    else {
        return;
    };
    let origin = player.translation.truncate();
    let dir = ((cursor - window.size() * 0.5) * Vec2::new(1., -1.))
        .try_normalize()
        .unwrap_or((player.rotation * Vec3::X).truncate());
    // Drop within punching distance. Search both sides of the cursor near obstacles.
    let pos = [0., 1., -1., 2., -2., 3., -3., 4.]
        .into_iter()
        .map(|turn| origin + Vec2::from_angle(turn * std::f32::consts::FRAC_PI_4).rotate(dir) * 48.)
        .find(|&p| {
            p.abs().max_element() < crate::world::WORLD_HALF - crate::bags::RADIUS
                && obstacles.iter().all(|(tf, col)| {
                    tf.translation.truncate().distance(p) > col.radius + crate::bags::RADIUS
                })
                && bags
                    .iter()
                    .all(|tf| tf.translation.truncate().distance(p) > 32.)
        })
        .unwrap_or(origin);
    inv.slots[index] = None;
    if selected.active == Some(index) {
        if stack.kind.is_placeable() {
            selected.finish_placement(&inv);
        } else {
            selected.active = None;
        }
    }
    if selected.before_placement == Some(index) {
        selected.before_placement = None;
    }
    crate::bags::Bag::new(vec![stack]).spawn(&mut commands, &hud, pos);
}

fn on_slot_drop(
    ev: On<PointerDragDrop>,
    mut drag: ResMut<DragState>,
    slots: Query<&Slot>,
    mut inv: ResMut<Inventory>,
    mut selected: ResMut<SelectedSlot>,
) {
    if ev.button != PointerButton::Primary {
        return;
    }
    if let (Ok(to), Ok(from)) = (slots.get(ev.entity), slots.get(ev.dropped)) {
        // Bevy sends DragDrop before DragEnd. A slot drop consumes the drag.
        if drag.from != Some(from.0) || from.0 >= inv.slots.len() || to.0 >= inv.slots.len() {
            return;
        }
        *drag = DragState::default();
        let merges = match (inv.slots[from.0], inv.slots[to.0]) {
            (Some(source), Some(target)) => source.kind == target.kind && source.kind.stackable(),
            _ => false,
        };
        inv.move_slot(from.0, to.0);
        let moved_slot = |index| {
            if index == from.0 {
                to.0
            } else if index == to.0 && !merges {
                from.0
            } else {
                index
            }
        };
        selected.active = selected.active.map(moved_slot);
        selected.before_placement = selected.before_placement.map(moved_slot);
    }
}

pub(crate) fn drag_ghost(
    window: Single<&Window>,
    drag: Res<DragState>,
    inv: Res<Inventory>,
    hud: Res<Hud>,
    ghost: Single<(&mut Node, &mut ImageNode, &mut Visibility), With<DragGhost>>,
) {
    let (mut node, mut img, mut vis) = ghost.into_inner();
    let stack = drag.from.and_then(|i| inv.slots.get(i).copied().flatten());
    match (stack, window.cursor_position()) {
        (Some(st), Some(c)) => {
            node.left = px(c.x - 24.0);
            node.top = px(c.y - 24.0);
            img.image = icon_for(&hud, st.kind);
            *vis = Visibility::Inherited;
        }
        _ => *vis = Visibility::Hidden,
    }
}

/// Выбор слота клавишами 1..8 и колесом мыши.
pub(crate) fn select_slot(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    mut sel: ResMut<SelectedSlot>,
    inventory: Res<Inventory>,
    mut commands: Commands,
    previews: Query<(), With<PlacementPreview>>,
) {
    let count = inventory.slots.len();
    let previous = sel.active;
    // колесо мыши: вверх — предыдущий слот, вниз — следующий (по кругу); с Ctrl колесо — это зум
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    for ev in wheel.read() {
        if ctrl {
            continue;
        }
        if ev.y != 0.0 {
            let step = if ev.y > 0.0 { count - 1 } else { 1 };
            let first = sel.active.map_or(0, |index| (index + step) % count);
            if let Some(index) = (0..count)
                .map(|offset| (first + offset * step) % count)
                .find(|&index| SelectedSlot::can_select(index, &inventory))
            {
                sel.select(index, &inventory);
            }
        }
    }
    const SLOT_KEYS: [KeyCode; MAX_SLOTS] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
        KeyCode::Minus,
        KeyCode::Equal,
    ];
    for (i, k) in SLOT_KEYS.iter().take(count).enumerate() {
        if keys.just_pressed(*k) {
            sel.select(i, &inventory);
        }
    }
    if sel.active != previous
        && sel.item(&inventory).is_some_and(ItemKind::is_placeable)
        && previews.is_empty()
    {
        PlacementPreview::begin(&mut commands);
    }
}

pub(crate) fn update_slot_highlight(
    sel: Res<SelectedSlot>,
    inventory: Res<Inventory>,
    mut slots: Query<(&Slot, &mut Node, &mut BackgroundColor, &mut BorderColor)>,
) {
    if !sel.is_changed() && !inventory.is_changed() {
        return;
    }
    for (slot, mut node, mut bg, mut border) in &mut slots {
        node.display = if slot.0 < inventory.slots.len() {
            Display::Flex
        } else {
            Display::None
        };
        let on = sel.active == Some(slot.0) && SelectedSlot::can_select(slot.0, &inventory);
        bg.0 = if on { SLOT_BG_SEL } else { SLOT_BG };
        *border = BorderColor::all(if on { SLOT_EDGE_SEL } else { SLOT_EDGE });
    }
}

pub(crate) fn reset_drag(
    mut d: ResMut<DragState>,
    mut selected: ResMut<SelectedSlot>,
    inventory: Res<Inventory>,
) {
    *d = DragState::default();
    if selected
        .item(&inventory)
        .is_some_and(ItemKind::is_placeable)
    {
        selected.finish_placement(&inventory);
    }
}

/// Курсор над нижним HUD (хотбар и шкалы) — клики там не должны бить.
pub(crate) fn cursor_over_hotbar(window: &Window, inventory: &Inventory) -> bool {
    let Some(c) = window.cursor_position() else {
        return false;
    };
    let width = if c.y >= window.height() - HOTBAR_TOP {
        hotbar_width(inventory.slots.len())
    } else {
        STATS_TOTAL_WIDTH
    };
    let half = width * 0.5 + 6.0;
    let mid = window.width() * 0.5;
    let height = 8.0 + SLOT_SIZE + 6.0 + STATS_BAR_HEIGHT + 6.0;
    c.y > window.height() - height && c.x > mid - half && c.x < mid + half
}

/// Появление (с подъёмом) -> показ -> плавное исчезновение уведомления.
pub(crate) fn update_notice(
    time: Res<Time>,
    mut notice: ResMut<Notice>,
    mut last_alpha: Local<f32>,
    root: Single<&mut Node, With<NoticeRoot>>,
    pill: Single<(&mut BackgroundColor, &mut BorderColor), With<NoticePill>>,
    text: Single<(&mut Text, &mut TextColor), With<NoticeText>>,
) {
    let (mut bg, mut border) = pill.into_inner();
    let (mut txt, mut txt_col) = text.into_inner();
    let mut root = root.into_inner();

    if **txt != notice.text {
        **txt = notice.text.clone();
    }

    let (alpha, lift) = if notice.active {
        notice.age += time.delta_secs();
        let a = notice.age;
        if a < NOTICE_IN {
            let k = a / NOTICE_IN;
            let e = 1.0 - (1.0 - k) * (1.0 - k);
            (e, (e - 1.0) * 10.0)
        } else if a < NOTICE_IN + NOTICE_HOLD {
            (1.0, 0.0)
        } else if a < NOTICE_IN + NOTICE_HOLD + NOTICE_OUT {
            let k = (a - NOTICE_IN - NOTICE_HOLD) / NOTICE_OUT;
            (1.0 - k, k * 8.0)
        } else {
            notice.active = false;
            (0.0, 0.0)
        }
    } else {
        (0.0, 0.0)
    };

    if alpha == *last_alpha && lift == 0.0 {
        return;
    }
    *last_alpha = alpha;

    root.bottom = px(NOTICE_BOTTOM + lift);
    // уведомление — чистый текст: без фона, рамки и обводки
    *bg = BackgroundColor(Color::NONE);
    *border = BorderColor::all(Color::NONE);
    txt_col.0 = Color::srgba(1.0, 1.0, 1.0, alpha);
}

fn warning_alpha(value: f32, seconds: f32) -> f32 {
    if value > 20. {
        return 1.;
    }
    let pulse = 0.5 - 0.5 * (seconds * std::f32::consts::TAU / 1.35).cos();
    1. - pulse * 0.36
}

pub(crate) fn update_stat_bars(
    time: Res<Time>,
    stats: Res<Stats>,
    mut fills: Query<(&mut StatFill, &mut Node)>,
    mut parts: Query<(&StatPart, &mut ImageNode)>,
    shared: Res<Shared>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (part, mut image) in &mut parts {
        let alpha = warning_alpha(stats.get(part.0), time.elapsed_secs());
        if image.color.alpha() != alpha {
            image.color.set_alpha(alpha);
        }
    }
    for (mut fill, mut node) in &mut fills {
        let value = stats.get(fill.kind);
        let width = percent(fill.advance(value, time.delta_secs()));
        if node.width != width {
            node.width = width;
        }
        if fill.kind == StatKind::Health {
            let tint = fill.health_tint();
            for handle in [&shared.body, &shared.hand] {
                if materials
                    .get(handle)
                    .is_some_and(|material| material.color != tint)
                {
                    if let Some(mut material) = materials.get_mut(handle) {
                        material.color = tint;
                    }
                }
            }
        }
    }
}

pub(crate) fn sync_health_bar(stats: Res<Stats>, mut fills: Query<&mut StatFill>) {
    for mut fill in &mut fills {
        if fill.kind == StatKind::Health {
            fill.start = stats.health;
            fill.target = stats.health;
            fill.elapsed = STAT_ANIMATION_SECS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_during_recovery_uses_damage_color_even_when_bar_is_behind() {
        let mut fill = StatFill::new(StatKind::Health);
        fill.advance(60., STAT_ANIMATION_SECS);
        fill.advance(64., 0.01);
        fill.advance(63., HEALTH_FLASH_SECS * 0.5);
        assert_eq!(
            fill.health_tint(),
            COL_BODY.mix(&DAMAGE_FLASH_COLOR, HEALTH_FLASH_PEAK)
        );
    }

    #[test]
    fn hotbar_keeps_pickaxe_on_resource_click_and_restores_it_after_placement() {
        use bevy::picking::{
            backend::HitData,
            events::Pointer,
            pointer::{Location, PointerId},
        };
        use std::time::Duration;

        let mut world = World::new();
        let mut inventory = Inventory::default();
        assert!(inventory.add(ItemKind::WoodenPickaxe, 1));
        assert!(inventory.add(ResourceKind::Berry, 1));
        assert!(inventory.add(ItemKind::Campfire, 2));
        assert!(inventory.add(ResourceKind::Rock, 5));
        assert!(inventory.add(ItemKind::RawMeat, 1));
        assert!(inventory.add(ItemKind::CookedMeat, 1));
        world.insert_resource(inventory);
        world.insert_resource(Stats {
            hunger: 50.0,
            ..default()
        });
        world.insert_resource(State::new(GameState::Playing));
        world.init_resource::<SelectedSlot>();
        world.init_resource::<NextState<GameState>>();
        world.init_resource::<DragState>();
        let berry_slot = world.spawn(Slot(1)).observe(on_slot_click).id();
        let window = world.spawn_empty().id();
        let pointer = Pointer::new(
            PointerId::Mouse,
            Location {
                target: bevy::camera::RenderTarget::default()
                    .normalize(Some(window))
                    .unwrap(),
                position: Vec2::ZERO,
            },
        );
        let hit = HitData {
            camera: window,
            depth: 0.0,
            position: None,
            normal: None,
            extra: None,
        };
        let click = |entity, count| PointerClick {
            entity,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            hit: hit.clone(),
            duration: Duration::ZERO,
            count,
        };
        world.trigger(click(berry_slot, 1));

        let inventory = world.resource::<Inventory>();
        assert!(inventory.slots[1].is_none());
        assert!(
            world.resource::<SelectedSlot>().pickaxe(inventory) == Some(ItemKind::WoodenPickaxe)
        );
        assert_eq!(world.resource::<Stats>().hunger, 62.0);
        let raw_slot = world.spawn(Slot(4)).observe(on_slot_click).id();
        let cooked_slot = world.spawn(Slot(5)).observe(on_slot_click).id();
        world.trigger(click(raw_slot, 1));
        world.trigger(click(raw_slot, 2)); // The already-empty slot cannot hurt twice.
        assert_eq!(
            (
                world.resource::<Stats>().hunger,
                world.resource::<Stats>().health
            ),
            (72.0, 95.0)
        );
        world.trigger(click(cooked_slot, 1));
        assert_eq!(
            (
                world.resource::<Stats>().hunger,
                world.resource::<Stats>().health
            ),
            (92.0, 95.0)
        );

        // The extra click on an empty food slot can select that empty slot.
        // Re-equip before checking the pre-existing material-click behavior.
        let pickaxe_slot = world.spawn(Slot(0)).observe(on_slot_click).id();
        world.trigger(click(pickaxe_slot, 1));
        let stone_slot = world.spawn(Slot(3)).observe(on_slot_click).id();
        world.trigger(click(stone_slot, 1));
        assert!(
            world
                .resource::<SelectedSlot>()
                .item(world.resource::<Inventory>())
                == Some(ItemKind::WoodenPickaxe)
        );

        let campfire_slot = world.spawn(Slot(2)).observe(on_slot_click).id();
        for count in 1..=2 {
            world.trigger(click(campfire_slot, count));
            world.flush();
        }
        let inventory = world.resource::<Inventory>();
        assert!(world.resource::<SelectedSlot>().item(inventory) == Some(ItemKind::Campfire));
        assert_eq!(inventory.slots[2].unwrap().n, 2);
        assert_eq!(world.query::<&PlacementPreview>().iter(&world).count(), 1);
        world.resource_scope(|world, mut inventory: Mut<Inventory>| {
            world
                .resource_mut::<SelectedSlot>()
                .take_placement(&mut inventory);
        });
        let inventory = world.resource::<Inventory>();
        assert_eq!(inventory.slots[2].unwrap().n, 1);
        assert!(world.resource::<SelectedSlot>().item(inventory) == Some(ItemKind::WoodenPickaxe));
    }

    #[test]
    fn dragging_a_stack_out_and_punching_three_times_returns_the_stack() {
        use crate::bags::Bag;
        use crate::player::{advance_swing, attack_input, AttackState, Player};
        use bevy::picking::{
            backend::HitData,
            events::Pointer,
            pointer::{Location, PointerId},
        };
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        world.init_resource::<Assets<Font>>();
        world
            .run_system_cached(crate::visuals::setup_shared)
            .unwrap();
        world.init_resource::<Inventory>();
        world.init_resource::<SelectedSlot>();
        world.init_resource::<DragState>();
        world.init_resource::<crate::reserves::Reserves>();
        world.init_resource::<Notice>();
        world.init_resource::<crate::crafting::Crafting>();
        world.init_resource::<crate::settings::Settings>();
        world.insert_resource(State::new(GameState::Playing));
        world
            .resource_mut::<Inventory>()
            .add(ResourceKind::Tree, 37);
        world.spawn((Player, Transform::default(), AttackState::default()));
        let mut window = Window::default();
        let cursor = window.size() * 0.5 + Vec2::X * 140.;
        window.set_cursor_position(Some(cursor));
        let win = world.spawn(window).id();
        let pointer = Pointer::new(
            PointerId::Mouse,
            Location {
                target: bevy::camera::RenderTarget::default()
                    .normalize(Some(win))
                    .unwrap(),
                position: cursor,
            },
        );
        let entity = world
            .spawn(Slot(0))
            .observe(on_slot_drag_start)
            .observe(on_slot_drag_end)
            .id();
        let button = PointerButton::Primary;
        world.trigger(PointerDragStart {
            entity,
            button,
            pointer: pointer.clone(),
            hit: HitData {
                camera: win,
                depth: 0.,
                position: None,
                normal: None,
                extra: None,
            },
        });
        world.trigger(PointerDragEnd {
            entity,
            button,
            pointer,
            distance: Vec2::Y * 300.,
        });
        world.flush();
        assert!(world.resource::<Inventory>().slots[0].is_none());
        let mut mouse = ButtonInput::<MouseButton>::default();
        mouse.press(MouseButton::Left);
        world.insert_resource(mouse);
        world.init_resource::<Time>();
        for hits in 1..=3 {
            world
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(650));
            world.run_system_cached(attack_input).unwrap();
            world.run_system_cached(advance_swing).unwrap();
            if hits < 3 {
                assert_eq!(world.query::<&Bag>().single(&world).unwrap().hits, hits);
                assert!(world.resource::<Inventory>().slots[0].is_none());
            }
        }
        assert_eq!(
            world
                .resource::<Inventory>()
                .count(ResourceKind::Tree.into()),
            37
        );
        assert_eq!(world.query::<&Bag>().iter(&world).count(), 0);

        // A full hotbar must neither consume a berry nor silently lose wood.
        world
            .resource_mut::<Inventory>()
            .slots
            .fill(Some(crate::inventory::Stack {
                kind: ItemKind::WolfFur,
                n: 1,
            }));
        for kind in [ResourceKind::Tree, ResourceKind::Berry] {
            *world.resource_mut::<Notice>() = Notice::default();
            let id = world
                .spawn((
                    crate::world::Resource { kind },
                    crate::world::Collider { radius: 20. },
                    crate::world::Feedback {
                        shake: 0.,
                        pulse: 0.,
                    },
                    Transform::from_xyz(52., 0., 0.),
                    crate::berries::BerryBush::default(),
                ))
                .id();
            world.run_system_cached(attack_input).unwrap();
            world.run_system_cached(advance_swing).unwrap();
            assert_eq!(world.resource::<Notice>().text, crate::bags::FULL);
            assert_eq!(world.query::<&Bag>().iter(&world).count(), 0);
            world.despawn(id);
        }
    }

    #[test]
    fn low_stats_pulse_gently_even_when_empty() {
        for v in [0., 10., 20.] {
            assert_eq!(warning_alpha(v, 0.), 1.);
            assert!((0.6..0.7).contains(&warning_alpha(v, 0.675)));
        }
        assert_eq!(warning_alpha(21., 0.675), 1.);
    }

    #[test]
    fn bars_glide_to_a_visible_step_and_hold_between_steps() {
        let mut fill = StatFill::new(StatKind::Thirst);
        assert_eq!(fill.advance(98.0, 1.0), 100.0);
        let half = fill.advance(95.0, STAT_ANIMATION_SECS * 0.5);
        assert!(half < 100.0 && half > 92.0);
        let low = fill.advance(95.0, STAT_ANIMATION_SECS * 0.5);
        assert!(100.0 - low > 8.0);
        assert_eq!(fill.advance(94.0, 1.0), low);
        assert_eq!(fill.advance(100.0, 1.0), 100.0);
        assert!(fill.advance(1.0, 1.0) > 0.0);
        assert_eq!(fill.advance(0.0, 1.0), 0.0);
    }
}

pub(crate) fn update_ui(
    inv: Res<Inventory>,
    drag: Res<DragState>,
    hud: Res<Hud>,
    mut icons: Query<(&SlotIcon, &mut ImageNode, &mut Visibility)>,
    mut counts: Query<(&SlotCount, &mut Text)>,
) {
    if !(inv.is_changed() || drag.is_changed()) {
        return;
    }
    for (icon, mut img, mut vis) in &mut icons {
        match inv.slots.get(icon.0).copied().flatten() {
            Some(st) => {
                img.image = icon_for(&hud, st.kind);
                let a = if drag.from == Some(icon.0) { 0.35 } else { 1.0 };
                img.color = Color::srgba(1.0, 1.0, 1.0, a);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
    for (cnt, mut text) in &mut counts {
        **text = match inv.slots.get(cnt.0).copied().flatten() {
            Some(st) if st.kind.stackable() => format!("x{}", st.n),
            _ => String::new(),
        };
    }
}
