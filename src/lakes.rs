//! Озёра как в starve.io: ровные плоские формы (овалы строго горизонтально, круглые и
//! скруглённо-квадратные), белая обводка, светлая кайма и тёмная середина.
//! В воде игрок замедляется, а за ним остаются кольца ряби и брызги.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::visuals::{triangle_fan_mesh, Shared};
use crate::world::{Rng, WORLD_HALF};

const LAKE_COUNT: usize = 3;
const LAKE_SEGMENTS: usize = 96;
/// Толщина белой обводки (px).
const OUTLINE_PX: f32 = 4.0;
/// Толщина светлой каймы внутри озера (px). Остальное — тёмная середина.
const RIM_PX: f32 = 20.0;
/// Запас на яйцевидность и изгибы контура.
const WARP_MAX: f32 = 1.17;
/// Озёра не появляются ближе этого расстояния от точки старта игрока.
const SPAWN_CLEAR: f32 = 260.0;

/// Во сколько раз игрок медленнее в воде.
pub(crate) const WATER_SPEED_MUL: f32 = 0.5;

/// Расстояние (px) между всплесками при ходьбе по воде.
const SPLASH_STEP: f32 = 24.0;

/// Шанс, что у озера стоят ресурсы у берега.
const SHORE_CHANCE: f32 = 0.65;

const COL_OUTLINE: Color = Color::srgb(0.70, 0.86, 0.88);
const COL_RIM: Color = Color::srgb(0.18, 0.51, 0.61);
const COL_DEEP: Color = Color::srgb(0.13, 0.43, 0.54);
const COL_PAD: Color = Color::srgb(0.22, 0.58, 0.36);
const COL_PAD_EDGE: Color = Color::srgb(0.13, 0.40, 0.27);
const COL_LOTUS: Color = Color::srgb(0.94, 0.66, 0.80);
const COL_LOTUS_EDGE: Color = Color::srgb(0.80, 0.45, 0.62);
const COL_LOTUS_CORE: Color = Color::srgb(0.98, 0.88, 0.55);

#[derive(Clone)]
pub(crate) struct Lake {
    pub(crate) center: Vec2,
    /// Полуоси озера (по X и по Y), без поворота: форма всегда лежит ровно.
    pub(crate) size: Vec2,
    /// Степень суперэллипса: 2 — обычный овал/круг, 3-4 — скруглённый квадрат.
    exponent: f32,
    /// «Яйцевидность»: (сила, направление) — один край озера крупнее другого.
    egg: (f32, f32),
    /// Фазы мягких изгибов контура.
    warp: [f32; 3],
    /// Фазы, по которым меняется толщина светлой каймы.
    rim: [f32; 3],
    /// Сколько ресурсов поставить у берега этого озера (0 — озеро «одиночное»).
    pub(crate) shore_slots: u8,
}

impl Lake {
    /// Радиус контура единичной формы в направлении `a`: суперэллипс (ровно, без поворота)
    /// с мягкой неидеальностью — яйцевидностью и слабыми изгибами.
    fn shape(&self, a: f32) -> f32 {
        let n = self.exponent;
        let base = (a.cos().abs().powf(n) + a.sin().abs().powf(n)).powf(-1.0 / n);
        base * (1.0
            + self.egg.0 * (a - self.egg.1).cos()
            + 0.030 * (2.0 * a + self.warp[0]).sin()
            + 0.025 * (3.0 * a + self.warp[1]).sin()
            + 0.012 * (4.0 * a + self.warp[2]).sin())
    }

    /// Точка кромки воды (относительно центра) для параметра `a`.
    fn point(&self, a: f32) -> Vec2 {
        Vec2::from_angle(a) * self.size * self.shape(a)
    }

    /// Точка, сдвинутая от кромки воды по нормали на `d` (наружу — плюс, внутрь — минус).
    fn offset_point(&self, a: f32, d: f32) -> Vec2 {
        let t = self.point(a + 0.01) - self.point(a - 0.01);
        let n = Vec2::new(t.y, -t.x).normalize_or_zero();
        self.point(a) + n * d
    }

    /// Толщина светлой каймы в направлении `a`: с одной стороны шире, с другой уже.
    fn rim_width(&self, a: f32) -> f32 {
        let k = 1.0
            + 0.50 * (a + self.rim[0]).sin()
            + 0.30 * (2.0 * a + self.rim[1]).sin()
            + 0.15 * (3.0 * a + self.rim[2]).sin();
        RIM_PX * k.clamp(0.30, 1.8)
    }

    /// Полуоси вместе с белой обводкой.
    fn outer(&self) -> Vec2 {
        self.size + Vec2::splat(OUTLINE_PX)
    }

    /// < 1 — точка внутри формы с полуосями `size`, 1 — на её кромке.
    fn ratio_for(&self, p: Vec2, size: Vec2) -> f32 {
        let local = (p - self.center) / size;
        let d = local.length();
        if d < 1e-5 {
            return 0.0;
        }
        d / self.shape(local.to_angle())
    }

    /// Точка в воде (внутри белой обводки) — здесь игрок замедляется.
    pub(crate) fn contains(&self, p: Vec2) -> bool {
        self.ratio_for(p, self.size) < 1.0
    }

    /// Радиус круга, целиком содержащего озеро вместе с обводкой.
    fn bound_radius(&self) -> f32 {
        // у суперэллипса самая дальняя точка — на диагонали
        let reach = 2f32.powf(0.5 - 1.0 / self.exponent) * WARP_MAX;
        self.outer().max_element() * reach
    }

    /// Задевает ли круг (`p`, `r`) озеро вместе с обводкой — чтобы не ставить ресурсы в воду.
    pub(crate) fn touches_circle(&self, p: Vec2, r: f32) -> bool {
        if p.distance(self.center) > self.bound_radius() + r {
            return false;
        }
        let outer = self.outer();
        if self.ratio_for(p, outer) < 1.0 {
            return true;
        }
        let r2 = r * r;
        (0..64).any(|i| {
            let a = TAU * i as f32 / 64.0;
            let edge = self.center + self.offset_point(a, OUTLINE_PX);
            edge.distance_squared(p) < r2
        })
    }

    /// Точка у внешней кромки озера в направлении `a`, отодвинутая наружу на `gap`.
    pub(crate) fn shore_spot(&self, a: f32, gap: f32) -> Vec2 {
        self.center + self.offset_point(a, OUTLINE_PX + gap)
    }

    /// Плоский слой озера: веер треугольников от центра к точкам контура `edge(a)`.
    fn layer_mesh(&self, edge: impl Fn(f32) -> Vec2) -> Mesh {
        let mut positions = vec![[0.0, 0.0, 0.0]];
        for i in 0..LAKE_SEGMENTS {
            let a = TAU * i as f32 / LAKE_SEGMENTS as f32;
            let p = edge(a);
            positions.push([p.x, p.y, 0.0]);
        }
        triangle_fan_mesh(positions)
    }
}

#[derive(Resource, Default)]
pub(crate) struct Lakes(pub(crate) Vec<Lake>);

impl Lakes {
    pub(crate) fn contains(&self, p: Vec2) -> bool {
        self.0.iter().any(|l| l.contains(p))
    }

    pub(crate) fn contains_with_margin(&self, p: Vec2, margin: f32) -> bool {
        self.0
            .iter()
            .any(|lake| lake.ratio_for(p, lake.outer() + Vec2::splat(margin)) < 1.0)
    }
}

#[derive(Resource)]
pub(crate) struct SplashAssets {
    ring: Handle<Mesh>,
}

pub(crate) fn generate_lakes(rng: &mut Rng) -> Vec<Lake> {
    let mut lakes: Vec<Lake> = Vec::new();
    for _ in 0..LAKE_COUNT {
        for _ in 0..400 {
            // три вида озёр: вытянутый овал (лежит горизонтально), круглое, скруглённый квадрат
            let kind = rng.f32();
            let (size, exponent) = if kind < 0.4 {
                let a = rng.range(170.0, 300.0);
                (Vec2::new(a, a * rng.range(0.50, 0.72)), 2.0)
            } else if kind < 0.7 {
                let a = rng.range(120.0, 220.0);
                (Vec2::new(a, a * rng.range(0.92, 1.0)), 2.0)
            } else {
                let a = rng.range(130.0, 230.0);
                let b = a * rng.range(0.80, 1.0);
                let size = if rng.f32() < 0.5 {
                    Vec2::new(a, b)
                } else {
                    Vec2::new(b, a)
                };
                (size, 3.5)
            };
            let mut lake = Lake {
                center: Vec2::ZERO,
                size,
                exponent,
                egg: (rng.range(0.05, 0.10), rng.range(0.0, TAU)),
                warp: [
                    rng.range(0.0, TAU),
                    rng.range(0.0, TAU),
                    rng.range(0.0, TAU),
                ],
                rim: [
                    rng.range(0.0, TAU),
                    rng.range(0.0, TAU),
                    rng.range(0.0, TAU),
                ],
                // с шансом 65% у озера стоят 2-3 ресурса у берега, иначе озеро одиночное
                shore_slots: if rng.f32() < SHORE_CHANCE {
                    2 + (rng.f32() < 0.5) as u8
                } else {
                    0
                },
            };
            let lim = WORLD_HALF - lake.bound_radius() - 40.0;
            if lim <= 0.0 {
                continue;
            }
            lake.center = Vec2::new(rng.range(-lim, lim), rng.range(-lim, lim));
            if lake.center.length() < lake.bound_radius() + SPAWN_CLEAR {
                continue;
            }
            if lakes.iter().any(|o| {
                o.center.distance(lake.center) < o.bound_radius() + lake.bound_radius() + 60.0
            }) {
                continue;
            }
            lakes.push(lake);
            break;
        }
    }
    // чтобы не получилось мира вообще без озёр с ресурсами у берега — гарантируем хотя бы одно
    if !lakes.is_empty() && lakes.iter().all(|l| l.shore_slots == 0) {
        lakes[0].shore_slots = 2;
    }
    lakes
}

pub(crate) fn setup_lakes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    sh: Res<Shared>,
) {
    let mut rng = Rng(crate::WORLD_SEED ^ 0x1A4E_5EED_C0FF_EE01);
    let lakes = generate_lakes(&mut rng);

    let outline = mats.add(COL_OUTLINE);
    let rim = mats.add(COL_RIM);
    let deep = mats.add(COL_DEEP);

    // Три плоских слоя: обводка, светлая кайма переменной толщины, тёмная середина (большая часть).
    for lake in &lakes {
        let layers = [
            (
                -8.80,
                meshes.add(lake.layer_mesh(|a| lake.offset_point(a, OUTLINE_PX))),
                &outline,
            ),
            (-8.70, meshes.add(lake.layer_mesh(|a| lake.point(a))), &rim),
            (
                -8.60,
                meshes.add(lake.layer_mesh(|a| lake.offset_point(a, -lake.rim_width(a)))),
                &deep,
            ),
        ];
        for (z, mesh, material) in layers {
            commands.spawn((
                Mesh2d(mesh),
                MeshMaterial2d(material.clone()),
                Transform::from_translation(lake.center.extend(z)),
            ));
        }
    }

    // Кувшинки (зелёные листья с вырезом) и розовые лотосы на тёмной воде.
    let pad = mats.add(COL_PAD);
    let pad_edge = mats.add(COL_PAD_EDGE);
    let lotus = mats.add(COL_LOTUS);
    let lotus_edge = mats.add(COL_LOTUS_EDGE);
    let lotus_core = mats.add(COL_LOTUS_CORE);
    let notch = meshes.add(Triangle2d::new(
        Vec2::ZERO,
        Vec2::new(1.25, 0.26),
        Vec2::new(1.25, -0.26),
    ));
    for lake in &lakes {
        let inner = lake.size - Vec2::splat(RIM_PX * 1.8);
        let want = ((inner.x * inner.y / 9000.0) as usize).clamp(3, 9);
        let mut pads: Vec<(Vec2, f32)> = Vec::new();
        for _ in 0..want * 8 {
            if pads.len() >= want {
                break;
            }
            let r = rng.range(16.0, 30.0);
            let p = lake.center
                + Vec2::new(
                    rng.range(-1.0, 1.0) * inner.x,
                    rng.range(-1.0, 1.0) * inner.y,
                );
            // листья не заходят на светлую кайму
            let room = (inner - Vec2::splat(r * 1.4)).max(Vec2::splat(10.0));
            if lake.ratio_for(p, room) >= 1.0 {
                continue;
            }
            if pads.iter().any(|&(q, s)| q.distance(p) < s + r + 10.0) {
                continue;
            }
            pads.push((p, r));
        }
        for (i, &(p, r)) in pads.iter().enumerate() {
            let angle = rng.range(0.0, TAU);
            commands.spawn((
                Mesh2d(sh.circle.clone()),
                MeshMaterial2d(pad_edge.clone()),
                Transform::from_translation(p.extend(-8.52)).with_scale(Vec3::splat(r * 1.10)),
            ));
            commands.spawn((
                Mesh2d(sh.circle.clone()),
                MeshMaterial2d(pad.clone()),
                Transform::from_translation(p.extend(-8.51)).with_scale(Vec3::splat(r)),
            ));
            // вырез листа цвета глубокой воды
            commands.spawn((
                Mesh2d(notch.clone()),
                MeshMaterial2d(deep.clone()),
                Transform {
                    translation: p.extend(-8.50),
                    rotation: Quat::from_rotation_z(angle),
                    scale: Vec3::splat(r),
                },
            ));
            // лотос на каждом третьем листе
            if i % 3 == 0 {
                let petal_size = r * 0.62;
                let rot = Quat::from_rotation_z(rng.range(0.0, PI));
                for (z, size, material) in [
                    (-8.49, petal_size * 1.15, &lotus_edge),
                    (-8.48, petal_size, &lotus),
                ] {
                    commands.spawn((
                        Mesh2d(sh.flower.clone()),
                        MeshMaterial2d(material.clone()),
                        Transform {
                            translation: p.extend(z),
                            rotation: rot,
                            scale: Vec3::splat(size),
                        },
                    ));
                }
                commands.spawn((
                    Mesh2d(sh.circle.clone()),
                    MeshMaterial2d(lotus_core.clone()),
                    Transform::from_translation(p.extend(-8.47))
                        .with_scale(Vec3::splat(petal_size * 0.26)),
                ));
            }
        }
    }

    commands.insert_resource(SplashAssets {
        ring: meshes.add(Annulus::new(0.86, 1.0).mesh().resolution(48).build()),
    });
    commands.insert_resource(Lakes(lakes));
}

// ---------------------------------------------------------------- брызги и рябь

#[derive(Component)]
pub(crate) struct Ripple {
    age: f32,
    life: f32,
    r0: f32,
    r1: f32,
    alpha: f32,
    mat: Handle<ColorMaterial>,
}

#[derive(Component)]
pub(crate) struct Droplet {
    age: f32,
    life: f32,
    vel: Vec2,
    size: f32,
    mat: Handle<ColorMaterial>,
}

#[derive(Component, Default)]
pub(crate) struct TrailState {
    last: Option<Vec2>,
    was_in: bool,
    travelled: f32,
    counter: u32,
}

fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

fn foam(alpha: f32) -> Color {
    Color::srgba(0.86, 0.96, 1.0, alpha)
}

/// Water entry, exit and travel effects are tracked per swimmer.
pub(crate) fn water_trail(
    mut commands: Commands,
    lakes: Res<Lakes>,
    assets: Res<SplashAssets>,
    sh: Res<Shared>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut swimmers: Query<(&Transform, &mut TrailState)>,
) {
    for (tf, mut st) in &mut swimmers {
        let pos = tf.translation.truncate();
        let in_water = lakes.contains(pos);
        let delta = pos - st.last.unwrap_or(pos);
        let moved = delta.length();
        st.last = Some(pos);
        let dir = if moved > 0.01 {
            delta / moved
        } else {
            Vec2::ZERO
        };

        if in_water != st.was_in {
            st.travelled = 0.;
            st.was_in = in_water;
            st.counter = st.counter.wrapping_add(7);
            spawn_splash(
                &mut commands,
                &mut mats,
                &assets,
                &sh,
                pos,
                dir,
                true,
                st.counter,
            );
        } else if in_water {
            st.travelled += moved;
            while st.travelled >= SPLASH_STEP {
                st.travelled -= SPLASH_STEP;
                st.counter = st.counter.wrapping_add(7);
                spawn_splash(
                    &mut commands,
                    &mut mats,
                    &assets,
                    &sh,
                    pos - dir * 6.0,
                    dir,
                    false,
                    st.counter,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_splash(
    commands: &mut Commands,
    mats: &mut Assets<ColorMaterial>,
    assets: &SplashAssets,
    sh: &Shared,
    pos: Vec2,
    dir: Vec2,
    big: bool,
    seed: u32,
) {
    // кольцо ряби
    let (r0, r1, life, alpha) = if big {
        (10.0, 74.0, 1.0, 0.75)
    } else {
        (6.0, 36.0, 0.75, 0.55)
    };
    let mat = mats.add(foam(alpha));
    commands.spawn((
        Ripple {
            age: 0.0,
            life,
            r0,
            r1,
            alpha,
            mat: mat.clone(),
        },
        Mesh2d(assets.ring.clone()),
        MeshMaterial2d(mat),
        Transform::from_xyz(pos.x, pos.y, -8.4).with_scale(Vec3::splat(r0)),
    ));

    // брызги: при ходьбе летят назад и в стороны, при входе в воду — во все стороны
    let count = if big { 9 } else { 3 };
    for i in 0..count as u32 {
        let h = seed.wrapping_mul(31).wrapping_add(i * 13);
        let angle = if big || dir == Vec2::ZERO {
            hash01(h) * TAU
        } else {
            dir.to_angle() + PI + (hash01(h) - 0.5) * 2.4
        };
        let speed = if big {
            90.0 + 90.0 * hash01(h + 1)
        } else {
            55.0 + 75.0 * hash01(h + 1)
        };
        let size = 2.0 + 2.2 * hash01(h + 2);
        let dmat = mats.add(foam(0.9));
        commands.spawn((
            Droplet {
                age: 0.0,
                life: 0.35 + 0.25 * hash01(h + 3),
                vel: Vec2::from_angle(angle) * speed,
                size,
                mat: dmat.clone(),
            },
            Mesh2d(sh.circle.clone()),
            MeshMaterial2d(dmat),
            Transform::from_xyz(pos.x, pos.y, 12.0).with_scale(Vec3::splat(size)),
        ));
    }
}

/// Расширяет и гасит кольца, разлетаются и тают капли; закончившие жизнь удаляются вместе с материалом.
pub(crate) fn update_splashes(
    mut commands: Commands,
    time: Res<Time>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut ripples: Query<(Entity, &mut Ripple, &mut Transform), Without<Droplet>>,
    mut drops: Query<(Entity, &mut Droplet, &mut Transform), Without<Ripple>>,
) {
    let dt = time.delta_secs();
    for (e, mut r, mut tf) in &mut ripples {
        r.age += dt;
        let t = (r.age / r.life).min(1.0);
        if t >= 1.0 {
            mats.remove(&r.mat);
            commands.entity(e).despawn();
            continue;
        }
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        tf.scale = Vec3::splat(r.r0 + (r.r1 - r.r0) * ease);
        if let Some(mut m) = mats.get_mut(&r.mat) {
            m.color = foam(r.alpha * (1.0 - t));
        }
    }
    for (e, mut d, mut tf) in &mut drops {
        d.age += dt;
        let t = (d.age / d.life).min(1.0);
        if t >= 1.0 {
            mats.remove(&d.mat);
            commands.entity(e).despawn();
            continue;
        }
        let v = d.vel;
        tf.translation += (v * dt).extend(0.0);
        d.vel *= (1.0 - 4.0 * dt).max(0.0);
        tf.scale = Vec3::splat(d.size * (1.0 - 0.6 * t));
        if let Some(mut m) = mats.get_mut(&d.mat) {
            m.color = foam(0.9 * (1.0 - t));
        }
    }
}
