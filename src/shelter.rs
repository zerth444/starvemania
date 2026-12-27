use crate::{
    campfire::Campfire,
    creatures::{Creature, CREATURE_RADIUS},
    hud::{icon_for, Notice},
    inventory::{Inventory, ItemKind as K},
    player::{Player, PLAYER_R},
    visuals::Hud,
    world::Collider,
    GameState,
};
use bevy::{
    picking::{events::PointerClick, pointer::PointerButton, Pickable},
    prelude::*,
};

const CELL: f32 = 64.;
pub(crate) fn snap(origin: Vec2, forward: Vec2) -> Vec2 {
    let mut pos = ((origin + forward * 76.) / CELL).round() * CELL;
    if pos.distance(origin) < PLAYER_R + 32. {
        let axis = if forward.x.abs() > forward.y.abs() {
            Vec2::X
        } else {
            Vec2::Y
        };
        pos += axis * axis.dot(forward).signum() * CELL;
    }
    pos
}
#[derive(Component)]
pub(crate) struct Building {
    pub kind: K,
    pub open: bool,
    pub storage: Inventory,
}
impl Building {
    pub fn new(kind: K) -> Self {
        Self {
            kind,
            open: false,
            storage: default(),
        }
    }
    fn image(&self, hud: &Hud) -> Handle<Image> {
        if self.kind == K::Door && self.open {
            hud.open_door.clone()
        } else {
            icon_for(hud, self.kind)
        }
    }
    pub fn spawn(self, commands: &mut Commands, pos: Vec2, hud: &Hud) {
        let solid = self.kind != K::Door || !self.open;
        let image = self.image(hud);
        let mut e = commands.spawn((
            self,
            Sprite {
                image,
                custom_size: Some(Vec2::splat(CELL)),
                ..default()
            },
            Transform::from_translation(pos.extend(12.)),
        ));
        if solid {
            e.insert(Collider { radius: 32. });
        }
    }
}
#[derive(Component)]
pub(crate) struct SpikeDelay(f32);
pub(crate) fn spike_damage(
    mut commands: Commands,
    time: Res<Time>,
    tiles: Query<(&Transform, &Building)>,
    mut mobs: Query<(Entity, &Transform, &mut Creature, Option<&mut SpikeDelay>)>,
) {
    for (id, tf, mut mob, delay) in &mut mobs {
        if let Some(mut delay) = delay {
            delay.0 -= time.delta_secs();
            if delay.0 > 0. {
                continue;
            }
        }
        if tiles.iter().any(|(t, b)| {
            b.kind == K::Spikes
                && t.translation.truncate().distance(tf.translation.truncate())
                    <= 32. + CREATURE_RADIUS + 5.
        }) {
            mob.hit(10);
            commands.entity(id).insert(SpikeDelay(0.8));
        }
    }
}
#[derive(Component)]
pub(crate) struct Hint;
#[derive(Component)]
pub(crate) struct Cell(usize);
#[derive(Component)]
pub(crate) struct Amount(usize);
pub(crate) fn setup(mut commands: Commands, hud: Res<Hud>) {
    let font = TextFont {
        font: FontSource::Handle(hud.font.clone()),
        font_size: FontSize::Px(16.),
        ..default()
    };
    commands.spawn((
        Hint,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(205),
            ..default()
        },
        Text::new(""),
        TextLayout::justify(Justify::Center),
        font.clone(),
        Pickable::IGNORE,
        GlobalZIndex(7),
    ));
    for i in 0..8 {
        commands
            .spawn((
                Cell(i),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    margin: UiRect::left(px(i as f32 * 54. - 216.)),
                    bottom: px(153),
                    width: px(50),
                    height: px(50),
                    padding: UiRect::all(px(5)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.31, 0.19, 0.12)),
                ImageNode::default(),
                GlobalZIndex(7),
                Visibility::Hidden,
                Pickable::default(),
            ))
            .observe(withdraw)
            .with_children(|c| {
                c.spawn((
                    Amount(i),
                    Text::new(""),
                    font.clone(),
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(2),
                        bottom: px(0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            });
    }
}
fn withdraw(
    ev: On<PointerClick>,
    state: Res<State<GameState>>,
    cells: Query<&Cell>,
    mut buildings: Query<&mut Building>,
    mut inv: ResMut<Inventory>,
    mut notice: ResMut<Notice>,
) {
    if ev.button != PointerButton::Primary || *state.get() != GameState::Playing {
        return;
    }
    if let (Ok(cell), Some(mut chest)) = (
        cells.get(ev.entity),
        buildings.iter_mut().find(|b| b.kind == K::Chest && b.open),
    ) {
        transfer(&mut chest.storage, &mut inv, cell.0, &mut notice);
    }
}
pub(crate) fn transfer(from: &mut Inventory, to: &mut Inventory, i: usize, notice: &mut Notice) {
    if let Some(stack) = from.slots[i] {
        if to.add(stack.kind, stack.n) {
            from.slots[i] = None;
        } else {
            notice.show("No space or duplicate tool");
        }
    }
}
pub(crate) fn interact(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    player: Single<&Transform, With<Player>>,
    mobs: Query<&Transform, With<Creature>>,
    mut buildings: Query<(Entity, &Transform, &mut Building, &mut Sprite)>,
    mut fires: Query<(Entity, &Transform, &mut Campfire)>,
    mut inv: ResMut<Inventory>,
    mut notice: ResMut<Notice>,
    hud: Res<Hud>,
    mut hint: Single<&mut Text, With<Hint>>,
) {
    let p = player.translation.truncate();
    let facing = (player.rotation * Vec3::X).truncate();
    let score = |tf: &Transform| {
        let v = tf.translation.truncate() - p;
        v.length() + 45. * (1. - v.normalize_or_zero().dot(facing))
    };
    hint.0.clear();
    let pressed = keys.just_pressed(KeyCode::KeyE);
    for (_, tf, mut b, _) in &mut buildings {
        if b.kind == K::Chest && b.open {
            if pressed || tf.translation.truncate().distance(p) > 116. {
                b.open = false;
            } else {
                hint.0 = "Chest     Click a stack to move it     E  Close".into();
            }
            return;
        }
    }
    let target = buildings
        .iter()
        .filter(|(_, _, b, _)| matches!(b.kind, K::Door | K::Chest))
        .map(|(e, t, _, _)| (e, t))
        .chain(fires.iter().map(|(e, t, _)| (e, t)))
        .filter(|(_, t)| t.translation.truncate().distance(p) <= 110.)
        .min_by(|a, b| score(a.1).total_cmp(&score(b.1)));
    let Some((id, _)) = target else { return };
    if let Ok((_, _, mut f)) = fires.get_mut(id) {
        hint.0 = format!("E   Add 5 wood         {}s", f.remaining().ceil());
        if pressed {
            notice.show(f.refuel(&mut inv));
        }
    } else if let Ok((_, tf, mut b, mut sprite)) = buildings.get_mut(id) {
        hint.0 = if b.kind == K::Chest {
            "E   Open chest"
        } else if b.open {
            "E   Close door"
        } else {
            "E   Open door"
        }
        .into();
        if !pressed {
            return;
        }
        if b.kind == K::Chest {
            b.open = true;
            return;
        }
        if b.open {
            let center = tf.translation.truncate();
            if p.distance(center) < 32. + PLAYER_R
                || mobs
                    .iter()
                    .any(|t| t.translation.truncate().distance(center) < 32. + CREATURE_RADIUS)
            {
                notice.show("Doorway blocked");
                return;
            }
            commands.entity(id).insert(Collider { radius: 32. });
        } else {
            commands.entity(id).remove::<Collider>();
        }
        b.open = !b.open;
        sprite.image = b.image(&hud);
    }
}
pub(crate) fn panel(
    state: Res<State<GameState>>,
    hud: Res<Hud>,
    buildings: Query<&Building>,
    mut cells: Query<(&Cell, &mut ImageNode, &mut Visibility)>,
    mut amounts: Query<(&Amount, &mut Text)>,
    mut hint: Single<&mut Visibility, (With<Hint>, Without<Cell>)>,
) {
    let playing = *state.get() == GameState::Playing;
    **hint = if playing {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let chest = buildings
        .iter()
        .find(|b| playing && b.kind == K::Chest && b.open);
    for (cell, mut img, mut vis) in &mut cells {
        *vis = if chest.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if let Some(c) = chest {
            let stack = c.storage.slots[cell.0];
            img.image =
                stack.map_or_else(|| ImageNode::default().image, |s| icon_for(&hud, s.kind));
            img.color = if stack.is_some() {
                Color::WHITE
            } else {
                Color::NONE
            };
        }
    }
    for (a, mut t) in &mut amounts {
        t.0 = chest
            .and_then(|c| c.storage.slots[a.0])
            .filter(|s| s.n > 1)
            .map_or_else(String::new, |s| s.n.to_string());
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Scene<'w, 's> {
    tiles: Query<'w, 's, (Entity, &'static Transform, &'static Building), Without<Player>>,
    fires: Query<'w, 's, (Entity, &'static Transform, &'static Campfire), Without<Player>>,
    shared: Res<'w, crate::visuals::Shared>,
    assets: Res<'w, crate::campfire::CampfireAssets>,
}
impl Scene<'_, '_> {
    pub fn save(&self) -> String {
        use crate::save::kind_name;
        let mut out = String::new();
        for (_, tf, b) in &self.tiles {
            let p = tf.translation;
            out.push_str(&format!(
                "build={},{},{},{}",
                p.x,
                p.y,
                kind_name(b.kind),
                b.open && b.kind == K::Door
            ));
            for (i, s) in b.storage.slots.iter().enumerate() {
                if let Some(s) = s {
                    out.push_str(&format!(",{}:{}:{}", i, kind_name(s.kind), s.n));
                }
            }
            out.push('\n');
        }
        for (_, tf, f) in &self.fires {
            out.push_str(&format!(
                "fire={},{},{},{}\n",
                tf.translation.x,
                tf.translation.y,
                f.1,
                f.remaining()
            ));
        }
        out
    }
    pub fn restore(&self, commands: &mut Commands, hud: &Hud, text: &str) {
        for (id, _, _) in &self.tiles {
            commands.entity(id).despawn();
        }
        for (id, _, _) in &self.fires {
            commands.entity(id).despawn();
        }
        for line in text.lines() {
            let Some((tag, rest)) = line.split_once('=') else {
                continue;
            };
            let mut fields = rest.split(',');
            let (Some(x), Some(y), Some(kind), Some(state)) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let (Ok(x), Ok(y)) = (x.parse(), y.parse()) else {
                continue;
            };
            let p = Vec2::new(x, y);
            if !p.is_finite() || p.abs().max_element() > crate::world::WORLD_HALF {
                continue;
            }
            if tag == "fire" {
                if let Ok(seconds) = state.parse::<f32>() {
                    if seconds.is_finite() && seconds > 0. {
                        crate::campfire::spawn_lit(
                            commands,
                            p,
                            &self.shared,
                            &self.assets,
                            kind == "true",
                            seconds,
                        );
                    }
                }
                continue;
            }
            let Some(k @ (K::WoodWall | K::StoneWall | K::Door | K::Spikes | K::Chest)) =
                crate::save::kind_from(kind)
            else {
                continue;
            };
            let mut b = Building::new(k);
            b.open = k == K::Door && state == "true";
            if k == K::Chest {
                for s in fields {
                    let mut parts = s.split(':');
                    let (Some(i), Some(item), Some(n)) = (
                        parts.next().and_then(|i| i.parse::<usize>().ok()),
                        parts.next().and_then(crate::save::kind_from),
                        parts.next().and_then(|n| n.parse::<u32>().ok()),
                    ) else {
                        continue;
                    };
                    if i < b.storage.slots.len() && n > 0 && (item.stackable() || n == 1) {
                        b.storage.slots[i] = Some(crate::inventory::Stack { kind: item, n });
                    }
                }
            }
            b.spawn(commands, p, hud);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_chest_keeps_the_source_stack_and_accepts_merges() {
        let mut chest = Inventory::default();
        let mut player = Inventory::default();
        let mut notice = Notice::default();
        for k in [
            K::WoodWall,
            K::StoneWall,
            K::Spikes,
            K::Door,
            K::Chest,
            K::LargeFire,
            K::Campfire,
            K::Workbench,
        ] {
            assert!(chest.add(k, 1));
        }
        player.add(K::GoldenSpear, 1);
        player.add(K::WoodWall, 7);
        transfer(&mut player, &mut chest, 0, &mut notice);
        transfer(&mut player, &mut chest, 1, &mut notice);
        assert_eq!(player.count(K::GoldenSpear), 1);
        assert_eq!(player.count(K::WoodWall), 0);
        assert_eq!(chest.count(K::WoodWall), 8);
    }
    #[test]
    fn loaded_shelter_keeps_contents_door_and_fire() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        world.init_resource::<Assets<Font>>();
        world
            .run_system_cached(crate::visuals::setup_shared)
            .unwrap();
        world
            .run_system_cached(crate::campfire::setup_campfire)
            .unwrap();
        world.run_system_cached(|mut commands:Commands,scene:Scene,hud:Res<Hud>|{
 scene.restore(&mut commands,&hud,"build=64,0,Chest,false,6:GoldenSpear:1\nbuild=0,64,Door,true\nfire=128,0,true,157");
 }).unwrap();
        let saved = world
            .run_system_cached(|scene: Scene| scene.save())
            .unwrap();
        assert!(saved.contains("Chest,false,6:GoldenSpear:1"));
        assert!(saved.contains("fire=128,0,true,157"));
        world.init_resource::<Inventory>();
        world.init_resource::<Notice>();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyE);
        world.insert_resource(keys);
        world.spawn((Hint, Text::new("")));
        let player = world.spawn((Player, Transform::from_xyz(0., 64., 1.))).id();
        world.run_system_cached(interact).unwrap();
        assert!(world
            .query::<&Building>()
            .iter(&world)
            .any(|b| b.kind == K::Door && b.open));
        *world.get_mut::<Transform>(player).unwrap() = Transform::from_xyz(-64., 64., 1.);
        world.run_system_cached(interact).unwrap();
        assert!(world
            .query::<(&Building, Has<Collider>)>()
            .iter(&world)
            .any(|(b, solid)| b.kind == K::Door && !b.open && solid));
        world.run_system_cached(interact).unwrap();
        *world.get_mut::<Transform>(player).unwrap() = Transform::from_xyz(128., -64., 1.);
        world
            .resource_mut::<Inventory>()
            .add(crate::world::ResourceKind::Tree, 10);
        world.run_system_cached(interact).unwrap();
        assert_eq!(
            world
                .resource::<Inventory>()
                .count(crate::world::ResourceKind::Tree.into()),
            5
        );
        assert_eq!(
            world
                .query::<&Campfire>()
                .single(&world)
                .unwrap()
                .remaining(),
            187.
        );
        assert!(world
            .query::<(&Building, Has<Collider>)>()
            .iter(&world)
            .any(|(b, solid)| b.kind == K::Door && b.open && !solid));
    }
}
