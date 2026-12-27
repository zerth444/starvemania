use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::Font;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::inventory::ItemKind;
use crate::survival::StatKind;

const ICON_PX: usize = 96; // размер процедурных иконок

const COL_TREE: Color = Color::srgb(0.20, 0.51, 0.33);
const COL_TREE_LIGHT: Color = Color::srgb(0.30, 0.57, 0.36);
const COL_TREE_OUTLINE: Color = Color::srgb(0.13, 0.36, 0.25);
const COL_TREE_HIGHLIGHT: Color = Color::srgba(0.67, 0.83, 0.49, 0.17);
const COL_TREE_WOOD: Color = Color::srgb(0.39, 0.27, 0.17);
const COL_STONE: Color = Color::srgb(0.93, 0.94, 0.95);
const COL_STONE_OUTLINE: Color = Color::srgb(0.74, 0.77, 0.80);
const GOLD_OUTLINE: [u8; 3] = [92, 77, 40];
const GOLD_BODY: [u8; 3] = [155, 130, 52];
const GOLD_FACET: [u8; 3] = [210, 187, 82];
pub(crate) const COL_BODY: Color = Color::srgb(0.82, 0.92, 0.94);
const COL_BODY_OUTLINE: Color = Color::srgb(0.22, 0.48, 0.50);
const COL_EYE: Color = Color::srgb(0.07, 0.07, 0.09);

#[derive(Resource)]
pub(crate) struct Hud {
    pub(crate) campfire: Handle<Image>,
    pub(crate) wood: Handle<Image>,
    pub(crate) stone: Handle<Image>,
    pub(crate) gold: Handle<Image>,
    pub(crate) wooden_pickaxe: Handle<Image>,
    pub(crate) held_wooden_pickaxe: Handle<Image>,
    pub(crate) stone_pickaxe: Handle<Image>,
    pub(crate) held_stone_pickaxe: Handle<Image>,
    pub(crate) golden_pickaxe: Handle<Image>,
    pub(crate) held_golden_pickaxe: Handle<Image>,
    pub(crate) sword_icons: [Handle<Image>; 3],
    pub(crate) held_swords: [Handle<Image>; 3],
    pub(crate) raw_meat: Handle<Image>,
    pub(crate) cooked_meat: Handle<Image>,
    pub(crate) bag: Handle<Image>,
    pub(crate) shelter: [Handle<Image>; 9],
    pub(crate) hat: Handle<Image>,
    pub(crate) open_door: Handle<Image>,
    pub(crate) backpack: Handle<Image>,
    pub(crate) worn_backpack: Handle<Image>,
    pub(crate) web: Handle<Image>,
    pub(crate) wolf_fur: Handle<Image>,
    pub(crate) workbench: Handle<Image>,
    pub(crate) berry: Handle<Image>,
    pub(crate) stats: [StatArt; 4],
    pub(crate) font: Handle<Font>,
}

#[derive(Resource)]
pub(crate) struct Shared {
    pub(crate) circle: Handle<Mesh>,
    pub(crate) round_sq: Handle<Mesh>,
    pub(crate) body_rect: Handle<Mesh>,
    pub(crate) body_outline_mesh: Handle<Mesh>,
    pub(crate) stone_poly: Handle<Mesh>,
    pub(crate) flower: Handle<Mesh>,
    pub(crate) bush_canopy: Handle<Mesh>,
    pub(crate) shadow: Handle<ColorMaterial>,
    pub(crate) tree_a: Handle<ColorMaterial>,
    pub(crate) tree_b: Handle<ColorMaterial>,
    pub(crate) tree_outline: Handle<ColorMaterial>,
    pub(crate) tree_highlight: Handle<ColorMaterial>,
    pub(crate) tree_wood: Handle<ColorMaterial>,
    pub(crate) bush_green: Handle<ColorMaterial>,
    pub(crate) bush_outline: Handle<ColorMaterial>,
    pub(crate) bush_highlight: Handle<ColorMaterial>,
    pub(crate) berry: Handle<ColorMaterial>,
    pub(crate) berry_glint: Handle<ColorMaterial>,
    pub(crate) stone: Handle<ColorMaterial>,
    pub(crate) stone_outline: Handle<ColorMaterial>,
    pub(crate) stone_facet: Handle<ColorMaterial>,
    pub(crate) gold_outline: Handle<ColorMaterial>,
    pub(crate) gold_body: Handle<ColorMaterial>,
    pub(crate) gold_facet: Handle<ColorMaterial>,
    pub(crate) gold_facet_mesh: Handle<Mesh>,
    pub(crate) body: Handle<ColorMaterial>,
    pub(crate) body_outline: Handle<ColorMaterial>,
    pub(crate) eye: Handle<ColorMaterial>,
    pub(crate) eye_light: Handle<ColorMaterial>,
    pub(crate) hand: Handle<ColorMaterial>,
    pub(crate) hand_outline: Handle<ColorMaterial>,
}

// ------------------------------ Геометрия ------------------------------------

fn rounded_rect_mesh(w: f32, h: f32, corner_r: f32, seg: usize) -> Mesh {
    let hx = w * 0.5 - corner_r;
    let hy = h * 0.5 - corner_r;
    let mut positions: Vec<[f32; 3]> = vec![[0.0, 0.0, 0.0]];
    let corners = [
        (hx, hy, 0.0),
        (-hx, hy, FRAC_PI_2),
        (-hx, -hy, PI),
        (hx, -hy, 3.0 * FRAC_PI_2),
    ];
    for (cx, cy, a0) in corners {
        for i in 0..=seg {
            let a = a0 + FRAC_PI_2 * (i as f32 / seg as f32);
            positions.push([cx + corner_r * a.cos(), cy + corner_r * a.sin(), 0.0]);
        }
    }
    triangle_fan_mesh(positions)
}

fn bush_canopy_mesh() -> Mesh {
    let leaf_lengths = [1.02, 0.94, 1.08, 0.92, 1.05, 0.96, 1.00, 0.93];
    let step = TAU / leaf_lengths.len() as f32;
    let profile = [
        (-0.50, 0.0),
        (-0.38, 0.18),
        (-0.27, 0.34),
        (-0.16, 0.54),
        (-0.07, 0.78),
        (0.0, 1.0),
        (0.07, 0.78),
        (0.16, 0.54),
        (0.27, 0.34),
        (0.38, 0.18),
    ];

    let mut positions = vec![[0.0, 0.0, 0.0]];
    for (i, tip) in leaf_lengths.into_iter().enumerate() {
        for (offset, taper) in profile {
            let radius = 0.69 + (tip - 0.69) * taper;
            let point = Vec2::from_angle((i as f32 + offset) * step) * radius;
            positions.push([point.x, point.y, 0.0]);
        }
    }
    triangle_fan_mesh(positions)
}

pub(crate) fn triangle_fan_mesh(positions: Vec<[f32; 3]>) -> Mesh {
    let n = positions.len() as u32;
    let mut indices = Vec::with_capacity((n as usize - 1) * 3);
    for i in 1..n - 1 {
        indices.extend_from_slice(&[0, i, i + 1]);
    }
    indices.extend_from_slice(&[0, n - 1, 1]);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

// --------------------- Процедурные иконки для HUD ----------------------------

pub(crate) struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

pub(crate) fn rgb(hex: u32, a: f32) -> [f32; 4] {
    [
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        a,
    ]
}

impl Canvas {
    pub(crate) fn new(n: usize) -> Self {
        Self::new_sized(n, n)
    }

    pub(crate) fn new_sized(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![[0.0; 4]; w * h],
        }
    }

    /// Закрашивает всё, где sdf(p) < 0, со сглаживанием краёв.
    pub(crate) fn paint(&mut self, col: [f32; 4], sdf: impl Fn(Vec2) -> f32) {
        self.paint_region(
            Vec2::ZERO,
            Vec2::new(self.w as f32, self.h as f32),
            col,
            sdf,
        );
    }

    pub(crate) fn paint_region(
        &mut self,
        min: Vec2,
        max: Vec2,
        col: [f32; 4],
        sdf: impl Fn(Vec2) -> f32,
    ) {
        let x_range = min.x.floor().max(0.0) as usize..(max.x.ceil() as usize).min(self.w);
        let y_range = min.y.floor().max(0.0) as usize..(max.y.ceil() as usize).min(self.h);
        for y in y_range {
            for x in x_range.clone() {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let a = (0.5 - sdf(p)).clamp(0.0, 1.0) * col[3];
                if a <= 0.0 {
                    continue;
                }
                let d = &mut self.px[y * self.w + x];
                let out_a = a + d[3] * (1.0 - a);
                for c in 0..3 {
                    d[c] = (col[c] * a + d[c] * d[3] * (1.0 - a)) / out_a;
                }
                d[3] = out_a;
            }
        }
    }

    /// Рисует в координатах 1x на увеличенном холсте: края получаются гладкими
    /// после уменьшения в `downsample`.
    pub(crate) fn paint_scaled(&mut self, scale: f32, col: [f32; 4], sdf: impl Fn(Vec2) -> f32) {
        self.paint(col, |p| sdf(p / scale) * scale);
    }

    pub(crate) fn into_image(self) -> Image {
        let mut data = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            for c in 0..4 {
                data.push((p[c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        Image::new(
            Extent3d {
                width: self.w as u32,
                height: self.h as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    /// Усредняет блоки `factor`x`factor` в один пиксель. Цвет усредняется
    /// с учётом альфы, чтобы на краях не было тёмной каймы.
    pub(crate) fn downsample(self, factor: usize) -> Image {
        let w = self.w / factor;
        let h = self.h / factor;
        let mut data = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let mut rgb = [0.0f32; 3];
                let mut alpha = 0.0f32;
                for dy in 0..factor {
                    for dx in 0..factor {
                        let p = self.px[(y * factor + dy) * self.w + x * factor + dx];
                        for c in 0..3 {
                            rgb[c] += p[c] * p[3];
                        }
                        alpha += p[3];
                    }
                }
                let inv = 1.0 / (factor * factor) as f32;
                let out_a = alpha * inv;
                let (r, g, b) = if alpha > 0.0 {
                    (rgb[0] / alpha, rgb[1] / alpha, rgb[2] / alpha)
                } else {
                    (0.0, 0.0, 0.0)
                };
                data.push((r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                data.push((g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                data.push((b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                data.push((out_a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        Image::new(
            Extent3d {
                width: w as u32,
                height: h as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }
}

fn sd_circle(p: Vec2, c: Vec2, r: f32) -> f32 {
    (p - c).length() - r
}

pub(crate) fn sd_capsule(p: Vec2, a: Vec2, b: Vec2, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
    (pa - ba * h).length() - r
}

pub(crate) fn sd_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> f32 {
    fn cross(a: Vec2, b: Vec2) -> f32 {
        a.x * b.y - a.y * b.x
    }
    let d = sd_capsule(p, a, b, 0.0)
        .min(sd_capsule(p, b, c, 0.0))
        .min(sd_capsule(p, c, a, 0.0));
    let d1 = cross(b - a, p - a);
    let d2 = cross(c - b, p - b);
    let d3 = cross(a - c, p - c);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    if has_neg && has_pos {
        d
    } else {
        -d
    }
}

pub(crate) fn sd_round_box(p: Vec2, half: Vec2, radius: f32) -> f32 {
    let q = p.abs() - half + Vec2::splat(radius);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - radius
}

pub(crate) fn sd_poly(p: Vec2, c: Vec2, n: usize, radius: f32, rot: f32) -> f32 {
    let apothem = radius * (PI / n as f32).cos();
    let mut d = f32::MIN;
    for i in 0..n {
        let a = rot + (i as f32 + 0.5) * 2.0 * PI / n as f32;
        d = d.max((p - c).dot(Vec2::from_angle(a)) - apothem);
    }
    d
}

fn draw_log(cv: &mut Canvas, a: Vec2, b: Vec2, r: f32) {
    let dir = (b - a).normalize();
    let nrm = Vec2::new(-dir.y, dir.x);
    cv.paint(rgb(0x5E3C1E, 1.0), |p| sd_capsule(p, a, b, r + 1.4));
    cv.paint(rgb(0x8B5A2B, 1.0), |p| sd_capsule(p, a, b, r));
    // блик вдоль бревна
    let (ha, hb) = (
        a - nrm * r * 0.45 + dir * r * 0.4,
        b - nrm * r * 0.45 - dir * r * 0.4,
    );
    cv.paint(rgb(0xB07A42, 0.9), |p| sd_capsule(p, ha, hb, r * 0.28));
    // торец со срезом и кольцами
    cv.paint(rgb(0x5E3C1E, 1.0), |p| sd_circle(p, b, r * 0.92 + 1.0));
    cv.paint(rgb(0xE6C48C, 1.0), |p| sd_circle(p, b, r * 0.92));
    cv.paint(rgb(0xC99A5B, 1.0), |p| sd_circle(p, b, r * 0.58));
    cv.paint(rgb(0xE6C48C, 1.0), |p| sd_circle(p, b, r * 0.26));
}

fn make_wood_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    draw_log(&mut cv, Vec2::new(24.0, 34.0), Vec2::new(70.0, 66.0), 12.0);
    draw_log(&mut cv, Vec2::new(24.0, 68.0), Vec2::new(70.0, 32.0), 12.0);
    cv.into_image()
}

fn make_mineral_icon(gold: bool) -> Image {
    let mut cv = Canvas::new(ICON_PX);
    let c = Vec2::new(48.0, 50.0);
    if gold {
        for (offset, radius, rotation, [r, g, b]) in [
            (Vec2::ZERO, 41.0, 0.30, GOLD_OUTLINE),
            (Vec2::ZERO, 36.0, 0.30, GOLD_BODY),
            (Vec2::new(-1.0, -2.0), 26.0, 0.53, GOLD_FACET),
        ] {
            let color = u32::from_be_bytes([0, r, g, b]);
            cv.paint(rgb(color, 1.0), |p| {
                sd_poly(p, c + offset, 7, radius, rotation)
            });
        }
        return cv.into_image();
    }
    cv.paint(rgb(0x6F7B85, 1.0), |p| sd_poly(p, c, 7, 41.0, 0.3));
    cv.paint(rgb(0xECEFF2, 1.0), |p| sd_poly(p, c, 7, 36.0, 0.3));
    cv.paint(rgb(0xC2C9D0, 1.0), |p| {
        sd_poly(p, c + Vec2::new(6.0, 6.0), 7, 17.0, 0.3)
    });
    cv.paint(rgb(0xFFFFFF, 0.85), |p| {
        sd_capsule(p, Vec2::new(29.0, 36.0), Vec2::new(41.0, 27.0), 3.0)
    });
    cv.into_image()
}

fn make_berry_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    cv.paint(rgb(0x5EA662, 1.0), |p| {
        sd_capsule(p, Vec2::new(43.0, 23.0), Vec2::new(57.0, 15.0), 7.0)
    });
    for (center, radius) in [
        (Vec2::new(35.0, 42.0), 17.0),
        (Vec2::new(63.0, 48.0), 17.0),
        (Vec2::new(45.0, 67.0), 19.0),
    ] {
        for (offset, size, color) in [
            (Vec2::ZERO, radius, 0x562D69),
            (Vec2::new(-1.0, -2.0), radius - 2.5, 0xA355B0),
            (Vec2::new(-5.0, -6.0), 3.5, 0xE3A8D9),
        ] {
            cv.paint(rgb(color, 1.0), |p| sd_circle(p, center + offset, size));
        }
    }
    cv.into_image()
}

pub(crate) fn make_campfire_image(with_flame: bool, big: bool) -> Image {
    let mut cv = Canvas::new(ICON_PX);
    let center = Vec2::splat(48.0);
    let logs: &[(Vec2, Vec2)] = if big {
        &[
            (Vec2::new(24., 16.), Vec2::new(72., 80.)),
            (Vec2::new(72., 16.), Vec2::new(24., 80.)),
            (Vec2::new(48., 8.), Vec2::new(48., 88.)),
        ]
    } else {
        &[
            (Vec2::new(32.0, 14.0), Vec2::new(62.0, 84.0)),
            (Vec2::new(59.0, 8.0), Vec2::new(40.0, 87.0)),
        ]
    };
    for &(start, end) in logs {
        cv.paint(rgb(0x51351F, 1.0), |p| sd_capsule(p, start, end, 7.0));
        cv.paint(rgb(0x85522F, 1.0), |p| {
            sd_capsule(p, start.lerp(end, 0.13), start.lerp(end, 0.86), 5.0)
        });
    }
    if with_flame {
        for (radius, color) in crate::campfire::flame_layers(big) {
            cv.paint(rgb(color, 1.0), |p| sd_circle(p, center, radius));
        }
    }
    cv.into_image()
}

fn make_workbench_image() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    for x in [22.0, 73.0] {
        let rear = Vec2::new(x - 3.0, 52.0);
        cv.paint(rgb(0x4F3527, 1.0), |p| {
            sd_round_box(p - rear, Vec2::new(5.5, 15.0), 2.0)
        });
    }
    cv.paint(rgb(0x68452D, 1.0), |p| {
        sd_round_box(p - Vec2::new(48.0, 70.0), Vec2::new(27.0, 4.0), 2.0)
    });
    for x in [21.0, 75.0] {
        let front = Vec2::new(x, 66.0);
        cv.paint(rgb(0x493226, 1.0), |p| {
            sd_round_box(p - front, Vec2::new(6.8, 17.0), 2.8)
        });
        cv.paint(rgb(0x9B724E, 1.0), |p| {
            sd_round_box(p - front + Vec2::new(1.0, 1.5), Vec2::new(3.6, 13.0), 1.6)
        });
    }
    cv.paint(rgb(0x503527, 1.0), |p| {
        sd_round_box(p - Vec2::new(48.0, 38.0), Vec2::new(41.0, 22.0), 6.0)
    });
    cv.paint(rgb(0x99643F, 1.0), |p| {
        sd_round_box(p - Vec2::new(48.0, 43.0), Vec2::new(38.0, 14.0), 4.0)
    });
    cv.paint(rgb(0xCEA06A, 1.0), |p| {
        sd_round_box(p - Vec2::new(48.0, 32.0), Vec2::new(38.0, 13.0), 4.0)
    });
    for (start, end) in [
        (Vec2::new(20.0, 28.0), Vec2::new(68.0, 27.0)),
        (Vec2::new(29.0, 36.0), Vec2::new(76.0, 37.0)),
    ] {
        cv.paint(rgb(0xA5774E, 1.0), |p| sd_capsule(p, start, end, 0.85));
    }
    let vice = Vec2::new(69.0, 51.0);
    cv.paint(rgb(0x594537, 1.0), |p| {
        sd_round_box(p - vice, Vec2::new(10.0, 7.0), 2.5)
    });
    cv.paint(rgb(0xB8BDC1, 1.0), |p| {
        sd_capsule(p, vice - Vec2::X * 5.0, vice + Vec2::X * 5.0, 1.5)
    });
    cv.into_image()
}

// Outline, base and highlight shared by held tools and inventory icons.
const TOOL_PALETTES: [(u32, u32, u32); 3] = [
    (0x53483D, 0xA29480, 0xC1B39D),
    (0x414C54, 0x879CA8, 0xBDCED6),
    (0x64461E, 0xD9A83C, 0xFFDC75),
];
const HANDLE_EDGE: u32 = 0x533D2F;
const HANDLE_FACE: u32 = 0xA37951;

fn make_pickaxe_image(inventory_icon: bool, kind: ItemKind) -> Image {
    let mut cv = Canvas::new(ICON_PX);
    let (grip, head_offset, outline) = if inventory_icon {
        (
            Vec2::new(19.0, 77.0),
            Vec2::new(2.0, -21.0),
            [
                Vec2::new(37.0, 40.0),
                Vec2::new(49.0, 42.0),
                Vec2::new(60.0, 50.0),
                Vec2::new(83.0, 74.0),
                Vec2::new(55.0, 61.0),
                Vec2::new(40.0, 56.0),
                Vec2::new(34.0, 51.0),
            ],
        )
    } else {
        (
            Vec2::new(27.0, 76.0),
            Vec2::ZERO,
            [
                Vec2::new(37.0, 42.0),
                Vec2::new(50.0, 47.0),
                Vec2::new(62.0, 58.0),
                Vec2::new(72.0, 72.0),
                Vec2::new(81.0, 91.0),
                Vec2::new(42.0, 59.0),
                Vec2::new(34.0, 51.0),
            ],
        )
    };
    let socket = Vec2::new(43.0, 51.0) + head_offset;
    for (radius, color) in [(5.5, HANDLE_EDGE), (3.5, HANDLE_FACE)] {
        cv.paint(rgb(color, 1.0), |p| sd_capsule(p, grip, socket, radius));
    }
    let head = |p: Vec2| {
        let p = p - head_offset;
        let mut distance = f32::INFINITY;
        let mut inside = false;
        for (a, b) in outline.into_iter().zip(outline.into_iter().cycle().skip(1)) {
            distance = distance.min(sd_capsule(p, a, b, 0.0));
            if (a.y > p.y) != (b.y > p.y) {
                let crossing_x = a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y);
                inside ^= p.x < crossing_x;
            }
        }
        if inside {
            -distance
        } else {
            distance
        }
    };
    let (edge, face, highlight) = TOOL_PALETTES[match kind {
        ItemKind::StonePickaxe => 1,
        ItemKind::GoldenPickaxe => 2,
        _ => 0,
    }];
    cv.paint(rgb(edge, 1.0), |p| head(p) - 1.5);
    cv.paint(rgb(face, 1.0), head);
    cv.paint(rgb(highlight, 1.0), |p| {
        sd_capsule(
            p - head_offset,
            Vec2::new(46.0, 48.0),
            Vec2::new(64.0, 65.0),
            2.0,
        )
        .max(head(p))
    });
    cv.paint(rgb(0x76583D, 1.0), |p| {
        sd_capsule(
            p - head_offset,
            Vec2::new(39.0, 49.0),
            Vec2::new(47.0, 55.0),
            2.4,
        )
    });
    cv.into_image()
}

// --------------------- Шкалы выживания -------------------------------------

/// Рисуем в 4x и уменьшаем — края получаются гладкими, без лесенки.
const STAT_SS: usize = 4;
pub(crate) const STAT_BAR_W: f32 = 164.0;
pub(crate) const STAT_BAR_H: f32 = 16.0;
pub(crate) const STAT_ICON_SIZE: f32 = 24.0;
pub(crate) const STAT_TRACK_LEFT: f32 = STAT_ICON_SIZE + 2.0;
pub(crate) const STAT_FILL_W: f32 = STAT_BAR_W - STAT_FILL_LEFT - 2.0;
pub(crate) const STAT_FILL_H: f32 = 12.0;
pub(crate) const STAT_FILL_LEFT: f32 = STAT_TRACK_LEFT + 2.0;
pub(crate) const STAT_FILL_TOP: f32 = (STAT_ICON_SIZE - STAT_FILL_H) * 0.5;
const STAT_RADIUS: f32 = 3.0;
const STAT_FILL_RADIUS: f32 = 2.0;
const STAT_BORDER_PX: f32 = 1.5;

const ICON_GLYPH: u32 = 0xF5F3EA;

const HEALTH_FILL_HEX: u32 = 0x78AC51;
const HEALTH_TRACK_HEX: u32 = 0x26401F;
const HEALTH_ICON_HEX: u32 = 0x1B331A;
const HUNGER_FILL_HEX: u32 = 0xAD4133;
const HUNGER_TRACK_HEX: u32 = 0x4A1C1A;
const HUNGER_ICON_HEX: u32 = 0x3B1513;
const COLD_FILL_HEX: u32 = 0x80B4CC;
const COLD_TRACK_HEX: u32 = 0x22313D;
const COLD_ICON_HEX: u32 = 0x1A2733;
const THIRST_FILL_HEX: u32 = 0x2369AA;
const THIRST_TRACK_HEX: u32 = 0x1C2E49;
const THIRST_ICON_HEX: u32 = 0x15253C;

pub(crate) struct StatArt {
    pub(crate) track: Handle<Image>,
    pub(crate) fill: Handle<Image>,
    pub(crate) icon: Handle<Image>,
    pub(crate) glyph: Handle<Image>,
}

fn make_stat_track(track_hex: u32, fill_hex: u32) -> Image {
    let w = STAT_BAR_W - STAT_TRACK_LEFT;
    let h = STAT_BAR_H;
    let mut cv = Canvas::new_sized((w * STAT_SS as f32) as usize, (h * STAT_SS as f32) as usize);
    let c = Vec2::new(w * 0.5, h * 0.5);
    let half = Vec2::new(w * 0.5, h * 0.5);
    let inner_half = half - Vec2::splat(STAT_BORDER_PX);
    cv.paint_scaled(STAT_SS as f32, rgb(fill_hex, 1.0), |p| {
        sd_round_box(p - c, half, STAT_RADIUS)
    });
    cv.paint_scaled(STAT_SS as f32, rgb(track_hex, 1.0), |p| {
        sd_round_box(p - c, inner_half, (STAT_RADIUS - STAT_BORDER_PX).max(0.0))
    });
    cv.downsample(STAT_SS)
}

fn make_stat_fill(fill_hex: u32) -> Image {
    let w = STAT_FILL_W;
    let h = STAT_FILL_H;
    let mut cv = Canvas::new_sized((w * STAT_SS as f32) as usize, (h * STAT_SS as f32) as usize);
    let c = Vec2::new(w * 0.5, h * 0.5);
    let half = Vec2::new(w * 0.5, h * 0.5);
    cv.paint_scaled(STAT_SS as f32, rgb(fill_hex, 1.0), |p| {
        sd_round_box(p - c, half, STAT_FILL_RADIUS)
    });
    cv.downsample(STAT_SS)
}

fn make_stat_icon(icon_hex: u32, fill_hex: u32) -> Image {
    let s = STAT_ICON_SIZE;
    let mut cv = Canvas::new_sized((s * STAT_SS as f32) as usize, (s * STAT_SS as f32) as usize);
    let c = Vec2::splat(s * 0.5);
    cv.paint_scaled(STAT_SS as f32, rgb(fill_hex, 1.0), |p| {
        sd_circle(p, c, s * 0.5)
    });
    cv.paint_scaled(STAT_SS as f32, rgb(icon_hex, 1.0), |p| {
        sd_circle(p, c, s * 0.5 - STAT_BORDER_PX)
    });
    cv.downsample(STAT_SS)
}

fn stat_palette(kind: StatKind) -> (u32, u32, u32) {
    match kind {
        StatKind::Health => (HEALTH_FILL_HEX, HEALTH_TRACK_HEX, HEALTH_ICON_HEX),
        StatKind::Hunger => (HUNGER_FILL_HEX, HUNGER_TRACK_HEX, HUNGER_ICON_HEX),
        StatKind::Cold => (COLD_FILL_HEX, COLD_TRACK_HEX, COLD_ICON_HEX),
        StatKind::Thirst => (THIRST_FILL_HEX, THIRST_TRACK_HEX, THIRST_ICON_HEX),
    }
}

fn stat_glyph(kind: StatKind) -> Image {
    match kind {
        StatKind::Health => make_heart_icon(),
        StatKind::Hunger => make_drumstick_icon(),
        StatKind::Cold => make_thermometer_icon(),
        StatKind::Thirst => make_drop_icon(),
    }
}

fn make_stat_art(kind: StatKind, images: &mut Assets<Image>) -> StatArt {
    let (fill, track, icon) = stat_palette(kind);
    StatArt {
        track: images.add(make_stat_track(track, fill)),
        fill: images.add(make_stat_fill(fill)),
        icon: images.add(make_stat_icon(icon, fill)),
        glyph: images.add(stat_glyph(kind)),
    }
}

fn make_heart_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    cv.paint(rgb(ICON_GLYPH, 1.0), |p| {
        sd_circle(p, Vec2::new(35.0, 38.0), 16.5)
            .min(sd_circle(p, Vec2::new(61.0, 38.0), 16.5))
            .min(sd_triangle(
                p,
                Vec2::new(20.0, 43.0),
                Vec2::new(76.0, 43.0),
                Vec2::new(48.0, 77.0),
            ))
    });
    cv.into_image()
}

fn make_drumstick_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    cv.paint(rgb(ICON_GLYPH, 1.0), |p| {
        sd_capsule(p, Vec2::new(40.0, 56.0), Vec2::new(26.0, 70.0), 6.5)
            .min(sd_circle(p, Vec2::new(21.0, 75.0), 7.5))
            .min(sd_circle(p, Vec2::new(31.0, 80.0), 7.0))
            .min(sd_circle(p, Vec2::new(56.0, 38.0), 22.0))
            .min(sd_circle(p, Vec2::new(44.0, 48.0), 17.0))
    });
    cv.into_image()
}

fn make_thermometer_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    cv.paint(rgb(ICON_GLYPH, 1.0), |p| {
        sd_capsule(p, Vec2::new(48.0, 24.0), Vec2::new(48.0, 57.0), 7.0).min(sd_circle(
            p,
            Vec2::new(48.0, 68.0),
            14.0,
        ))
    });
    cv.into_image()
}

fn make_drop_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    cv.paint(rgb(ICON_GLYPH, 1.0), |p| {
        sd_circle(p, Vec2::new(48.0, 62.0), 19.0).min(sd_triangle(
            p,
            Vec2::new(48.0, 14.0),
            Vec2::new(30.0, 54.0),
            Vec2::new(66.0, 54.0),
        ))
    });
    cv.into_image()
}

// Signed distance to an irregular silhouette. Used for original blade and pelt art
// where a rounded rectangle would read as a toy or armor.
pub(crate) fn sprite_polygon(p: Vec2, points: &[(f32, f32)]) -> f32 {
    let mut distance = f32::INFINITY;
    let mut inside = false;
    for i in 0..points.len() {
        let a = Vec2::from(points[i]);
        let b = Vec2::from(points[(i + 1) % points.len()]);
        distance = distance.min(sd_capsule(p, a, b, 0.0));
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            inside = !inside;
        }
    }
    if inside {
        -distance
    } else {
        distance
    }
}

fn backpack_icon() -> Image {
    let mut art = Canvas::new(96);
    let mut shape = |x, y, w, h, r, hex| {
        art.paint(rgb(hex, 1.), |p| {
            sd_round_box(p - Vec2::new(x, y), Vec2::new(w, h) * 0.5, r)
        });
    };
    let rim = 0x532C1C;
    shape(48., 17., 34., 29., 12., rim);
    shape(48., 17., 25., 19., 8., 0xBC692F);
    shape(48., 19., 16., 12., 5., 0x532C1C);
    for x in [15., 81.] {
        shape(x, 63., 22., 37., 8., rim);
        shape(x, 62., 14., 27., 5., 0xA45424);
    }
    shape(48., 54., 68., 78., 21., rim);
    shape(48., 54., 59., 69., 17., 0x99451D);
    shape(48., 50., 56., 60., 15., 0xBA6028);
    shape(48., 39., 67., 42., 16., rim);
    shape(48., 37., 59., 34., 13., 0xD7803A);
    shape(48., 29., 39., 6., 3., 0xEEA453);
    shape(48., 58., 18., 30., 6., rim);
    shape(48., 58., 10., 22., 4., 0x864221);
    shape(48., 58., 22., 17., 4., rim);
    shape(48., 57., 14., 9., 2., 0xFFD06D);
    art.into_image()
}

// A single rounded leather roll. The player covers the edge nearest the body.
fn worn_backpack_image() -> Image {
    let mut art = Canvas::new(96);
    let half = Vec2::new(44., 27.);
    let center = Vec2::splat(48.);
    let leather = |p: Vec2| sd_round_box(p - center, half - Vec2::splat(4.), 11.);
    art.paint(rgb(0x592D19, 1.), |p| sd_round_box(p - center, half, 15.));
    art.paint(rgb(0xA95423, 1.), leather);
    art.paint(rgb(0xBE662D, 1.), |p| {
        sd_round_box(p - center + Vec2::Y * 3., half - Vec2::new(8., 9.), 9.)
    });
    art.paint(rgb(0x88401E, 1.), |p| {
        leather(p).max(((p.x - center.x).abs() - 25.).abs() - 4.)
    });
    art.into_image()
}

fn make_sword_image(tier: usize, icon: bool) -> Image {
    let mut art = Canvas::new(96);
    let pivot = if icon {
        Vec2::new(23.0, 76.0)
    } else {
        Vec2::new(27.0, 76.0)
    };
    let axis = Vec2::new(0.74, -0.67).normalize();
    let across = axis.perp();
    let blade = |p: Vec2, width: f32, start: f32, tip: f32| {
        let v = p - pivot;
        let p = Vec2::new(v.dot(axis), v.dot(across));
        sd_round_box(
            p - Vec2::new((start + tip - 13.0) / 2.0, 0.0),
            Vec2::new((tip - 13.0 - start) / 2.0, width),
            0.9,
        )
        .min(sd_triangle(
            p,
            Vec2::new(tip - 15.0, -width),
            Vec2::new(tip, 0.0),
            Vec2::new(tip - 15.0, width),
        ))
    };
    let (edge, main, accent) = TOOL_PALETTES[tier];
    art.paint(rgb(edge, 1.0), |p| blade(p, 8.0, 19.0, 75.0) - 2.3);
    art.paint(rgb(main, 1.0), |p| blade(p, 8.0, 19.0, 75.0));
    art.paint(rgb(accent, 1.0), |p| {
        let offset = p - across * 2.0;
        blade(p, 7.3, 21.0, 71.0).max(sd_capsule(
            offset,
            pivot + axis * 24.0,
            pivot + axis * 66.0,
            2.1,
        ))
    });
    let grip = |p| sd_capsule(p, pivot - axis * 6.0, pivot + axis * 19.0, 4.5);
    art.paint(rgb(HANDLE_EDGE, 1.0), |p| grip(p) - 2.0);
    art.paint(rgb(HANDLE_FACE, 1.0), grip);
    let guard = |p| {
        sd_capsule(
            p,
            pivot + axis * 18.0 - across * 10.0,
            pivot + axis * 18.0 + across * 10.0,
            3.2,
        )
    };
    art.paint(rgb(edge, 1.0), |p| guard(p) - 2.0);
    art.paint(rgb(accent, 1.0), guard);
    art.into_image()
}

fn make_meat_icon(cooked: bool) -> Image {
    let mut art = Canvas::new(96);
    let axis = Vec2::from_angle(-0.31);
    let local = |p: Vec2| {
        let d = p - Vec2::new(47.0, 47.0);
        Vec2::new(d.dot(axis), d.dot(axis.perp()))
    };
    let ellipse = |p: Vec2, center: Vec2, radii: Vec2| {
        (((p - center) / radii).length() - 1.0) * radii.min_element()
    };
    let blend = |a: f32, b: f32, radius: f32| {
        let h = ((radius - (a - b).abs()) / radius).max(0.0);
        a.min(b) - 0.25 * h * h * radius
    };
    let cut = |p| {
        let q = local(p);
        let lean = ellipse(q, Vec2::new(-7., 2.), Vec2::new(27., 18.));
        let thick = ellipse(q, Vec2::new(13., -2.), Vec2::new(21., 24.));
        let shoulder = ellipse(q, Vec2::new(-23., -4.), Vec2::new(11., 13.));
        blend(blend(lean, thick, 8.0), shoulder, 5.0)
    };
    let (edge, trim, base, face, belly) = if cooked {
        (0x382921, 0xB68C64, 0x6C3628, 0x985938, 0x623027)
    } else {
        (0x3E2427, 0xD0B598, 0x723139, 0xAD4F55, 0x692932)
    };
    art.paint(rgb(edge, 1.0), |p| cut(p) - 3.3);
    art.paint(rgb(trim, 1.0), cut);
    art.paint(rgb(base, 1.0), |p| cut(p) + 3.6);
    art.paint(rgb(face, 1.0), |p| cut(p + Vec2::new(1.5, 2.0)) + 6.0);
    art.paint(rgb(belly, 0.64), |p| (cut(p) + 5.8).max(7.0 - local(p).y));
    // The bone is embedded in an angled cut, not an external cartoon drumstick.
    let bone = |q: Vec2| {
        let q = q - Vec2::new(15., -4.);
        sd_capsule(q, Vec2::new(-3., -4.), Vec2::new(1., 3.5), 4.0)
            .min(q.distance(Vec2::new(4.0, -2.5)) - 4.4)
    };
    art.paint(rgb(if cooked { 0x56372B } else { 0x68353A }, 1.0), |p| {
        bone(local(p)) - 2.1
    });
    art.paint(rgb(if cooked { 0xE2B98C } else { 0xECDBBF }, 1.0), |p| {
        bone(local(p))
    });
    art.paint(rgb(0xA77864, 0.84), |p| {
        local(p).distance(Vec2::new(16., -4.)) - 2.4
    });
    if cooked {
        for x in [-19., -10., -1.] {
            art.paint(rgb(0x562D25, 0.86), |p| {
                (cut(p) + 6.0).max(sd_capsule(
                    local(p),
                    Vec2::new(x, -10.),
                    Vec2::new(x + 4., 10.),
                    1.3,
                ))
            });
        }
        art.paint(rgb(0xC68A59, 0.88), |p| {
            (cut(p) + 6.0).max(sd_capsule(
                local(p),
                Vec2::new(-19., -9.),
                Vec2::new(-10., -14.),
                1.05,
            ))
        });
    } else {
        for (a, b, c) in [
            ((-23., 0.), (-16., -3.), (-9., -1.)),
            ((-10., -1.), (-5., 3.), (2., 2.)),
            ((-17., 12.), (-10., 9.), (-5., 10.)),
            ((0., -13.), (5., -16.), (8., -13.)),
            ((11., 12.), (17., 8.), (24., 9.)),
        ] {
            art.paint(rgb(0xD69887, 0.82), |p| {
                let p = local(p);
                sd_capsule(p, Vec2::from(a), Vec2::from(b), 1.15).min(sd_capsule(
                    p,
                    Vec2::from(b),
                    Vec2::from(c),
                    0.90,
                ))
            });
        }
    }
    art.into_image()
}

fn make_fur_icon() -> Image {
    let mut art = Canvas::new(96);
    // Flow from the wide shoulder of the pelt into a streaked, torn taper.
    let points = [
        (12., 51.),
        (18., 44.),
        (14., 42.),
        (23., 38.),
        (20., 32.),
        (32., 34.),
        (37., 25.),
        (45., 30.),
        (54., 24.),
        (62., 30.),
        (66., 24.),
        (71., 33.),
        (82., 31.),
        (78., 38.),
        (87., 42.),
        (81., 46.),
        (88., 51.),
        (75., 54.),
        (78., 62.),
        (68., 60.),
        (61., 68.),
        (55., 63.),
        (45., 70.),
        (41., 64.),
        (30., 66.),
        (28., 59.),
        (19., 61.),
        (21., 55.),
    ];
    let shape = |p| sprite_polygon(p, &points);
    art.paint(rgb(0x36363A, 1.0), |p| shape(p) - 3.0);
    art.paint(rgb(0x77777B, 1.0), shape);
    art.paint(rgb(0x53545A, 1.0), |p: Vec2| {
        (shape(p) + 0.75).max(52.0 - p.y)
    });
    let sweep = |p| {
        sd_capsule(p, Vec2::new(29., 47.), Vec2::new(69., 39.), 8.0).min(sd_capsule(
            p,
            Vec2::new(41., 52.),
            Vec2::new(67., 44.),
            9.0,
        ))
    };
    art.paint(rgb(0x9A9894, 1.0), |p| shape(p).max(sweep(p)));
    for (a, b, color, width) in [
        ((21., 51.), (39., 44.), 0xB9B8AE, 1.3),
        ((28., 39.), (50., 33.), 0xC0BDB3, 1.5),
        ((30., 53.), (56., 45.), 0xD2CFC2, 2.1),
        ((38., 59.), (66., 51.), 0xA8A69E, 1.5),
        ((48., 44.), (73., 36.), 0xCFCDBE, 1.65),
        ((53., 59.), (76., 53.), 0x88898A, 1.75),
        ((59., 49.), (78., 43.), 0xDAD6C7, 1.2),
        ((31., 45.), (52., 40.), 0x8E8B83, 0.9),
        ((23., 56.), (42., 52.), 0x67696F, 1.1),
    ] {
        art.paint(rgb(color, 1.0), |p| {
            shape(p).max(sd_capsule(p, Vec2::from(a), Vec2::from(b), width))
        });
    }
    art.into_image()
}

pub(crate) fn setup_shared(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let stats = StatKind::ALL.map(|kind| make_stat_art(kind, &mut images));
    commands.insert_resource(Hud {
        wood: images.add(make_wood_icon()),
        stone: images.add(make_mineral_icon(false)),
        gold: images.add(make_mineral_icon(true)),
        campfire: images.add(make_campfire_image(true, false)),
        wooden_pickaxe: images.add(make_pickaxe_image(true, ItemKind::WoodenPickaxe)),
        held_wooden_pickaxe: images.add(make_pickaxe_image(false, ItemKind::WoodenPickaxe)),
        stone_pickaxe: images.add(make_pickaxe_image(true, ItemKind::StonePickaxe)),
        held_stone_pickaxe: images.add(make_pickaxe_image(false, ItemKind::StonePickaxe)),
        golden_pickaxe: images.add(make_pickaxe_image(true, ItemKind::GoldenPickaxe)),
        held_golden_pickaxe: images.add(make_pickaxe_image(false, ItemKind::GoldenPickaxe)),
        sword_icons: std::array::from_fn(|tier| images.add(make_sword_image(tier, true))),
        held_swords: std::array::from_fn(|tier| images.add(make_sword_image(tier, false))),
        raw_meat: images.add(make_meat_icon(false)),
        cooked_meat: images.add(make_meat_icon(true)),
        bag: images.add(crate::bags::image()),
        shelter: std::array::from_fn(|i| images.add(shelter_art(i))),
        hat: images.add(shelter_art(9)),
        open_door: images.add(shelter_art(10)),
        backpack: images.add(backpack_icon()),
        worn_backpack: images.add(worn_backpack_image()),
        web: images.add(crate::spiders::web_image()),
        wolf_fur: images.add(make_fur_icon()),
        workbench: images.add(make_workbench_image()),
        berry: images.add(make_berry_icon()),
        stats,
        font: fonts.add(Font::from_bytes(HUD_FONT.to_vec())),
    });
    commands.insert_resource(Shared {
        circle: meshes.add(Circle::new(1.0).mesh().resolution(64).build()),
        round_sq: meshes.add(rounded_rect_mesh(1.0, 1.0, 0.20, 8)),
        body_rect: meshes.add(rounded_rect_mesh(32.0, 44.0, 8.0, 8)),
        body_outline_mesh: meshes.add(rounded_rect_mesh(35.0, 47.0, 9.5, 8)),
        stone_poly: meshes.add(RegularPolygon::new(1.0, 7)),
        flower: meshes.add(RegularPolygon::new(1.0, 6)),
        bush_canopy: meshes.add(bush_canopy_mesh()),
        shadow: mats.add(Color::srgba(0.0, 0.0, 0.0, 0.18)),
        tree_a: mats.add(COL_TREE),
        tree_b: mats.add(COL_TREE_LIGHT),
        tree_outline: mats.add(COL_TREE_OUTLINE),
        tree_highlight: mats.add(COL_TREE_HIGHLIGHT),
        tree_wood: mats.add(COL_TREE_WOOD),
        bush_green: mats.add(Color::srgb(0.21, 0.46, 0.32)),
        bush_outline: mats.add(Color::srgb(0.11, 0.29, 0.21)),
        bush_highlight: mats.add(Color::srgb(0.24, 0.49, 0.34)),
        berry: mats.add(Color::srgb(0.49, 0.24, 0.60)),
        berry_glint: mats.add(Color::srgb(0.70, 0.45, 0.76)),
        stone: mats.add(COL_STONE),
        stone_outline: mats.add(COL_STONE_OUTLINE),
        stone_facet: mats.add(Color::srgba(0.74, 0.77, 0.80, 0.35)),
        gold_outline: mats.add(Color::srgb_u8(
            GOLD_OUTLINE[0],
            GOLD_OUTLINE[1],
            GOLD_OUTLINE[2],
        )),
        gold_body: mats.add(Color::srgb_u8(GOLD_BODY[0], GOLD_BODY[1], GOLD_BODY[2])),
        gold_facet: mats.add(Color::srgb_u8(GOLD_FACET[0], GOLD_FACET[1], GOLD_FACET[2])),
        gold_facet_mesh: meshes.add(triangle_fan_mesh(vec![
            [0.0, 0.0, 0.0],
            [0.73, -0.25, 0.0],
            [0.66, 0.38, 0.0],
            [0.18, 0.50, 0.0],
            [-0.34, 0.68, 0.0],
            [-0.71, 0.31, 0.0],
            [-0.63, -0.37, 0.0],
            [-0.16, -0.72, 0.0],
            [0.29, -0.48, 0.0],
        ])),
        body: mats.add(COL_BODY),
        body_outline: mats.add(COL_BODY_OUTLINE),
        eye: mats.add(COL_EYE),
        eye_light: mats.add(Color::srgb(0.98, 0.98, 0.98)),
        hand: mats.add(COL_BODY),
        hand_outline: mats.add(COL_BODY_OUTLINE),
    });
}

// Baloo 2 ExtraBold (SIL OFL), урезан до латиницы, цифр и базовой пунктуации.
// Кириллицы в нём нет: для русского текста нужен другой шрифт.
pub(crate) const HUD_FONT: &[u8] = include_bytes!("assets/hud.ttf");
fn shelter_art(index: usize) -> Image {
    let mut art = Canvas::new(96);
    let edge = 0x492E21;
    let wood = 0xAB6034;
    let light = 0xD99352;
    let rect = |a: &mut Canvas, x, y, w, h, r, c| {
        a.paint(rgb(c, 1.), |p| {
            sd_round_box(p - Vec2::new(x, y), Vec2::new(w, h) * 0.5, r)
        })
    };
    let line = |a: &mut Canvas, x, y, u, v, r, c| {
        a.paint(rgb(c, 1.), |p| {
            sd_capsule(p, Vec2::new(x, y), Vec2::new(u, v), r)
        })
    };
    match index {
        0..=2 => {
            let (rim, base, hi) = TOOL_PALETTES[index];
            let axis = Vec2::new(0.74, -0.67).normalize();
            let point = |d: f32, w: f32| Vec2::new(27., 76.) + axis * d + axis.perp() * w;
            for (r, c) in [(4.8, edge), (3., light)] {
                art.paint(rgb(c, 1.), |p| {
                    sd_capsule(p, point(-19., 0.), point(62., 0.), r)
                });
            }
            for (w, c) in [(10., rim), (7., base)] {
                art.paint(rgb(c, 1.), |p| {
                    sd_triangle(p, point(55., -w), point(55., w), point(55. + w * 3., 0.))
                });
            }
            art.paint(rgb(hi, 1.), |p| {
                sd_triangle(p, point(56., -6.), point(56., 0.), point(76., 0.))
            });
            for d in [48., 52.] {
                art.paint(rgb(edge, 1.), |p| {
                    sd_capsule(p, point(d, -5.), point(d, 5.), 2.)
                });
            }
        }
        3 => {
            rect(&mut art, 48., 48., 96., 96., 10., edge);
            for x in [17., 48., 79.] {
                rect(&mut art, x, 48., 28., 87., 7., wood);
                rect(&mut art, x - 3., 46., 16., 78., 6., light);
            }
            for y in [22., 74.] {
                line(&mut art, 7., y, 89., y, 6., edge);
                line(&mut art, 7., y, 89., y, 3., 0x80472C);
            }
        }
        4 => {
            rect(&mut art, 48., 48., 96., 96., 10., 0x414B50);
            for (x, y, w) in [
                (29., 18., 50.),
                (76., 18., 32.),
                (18., 48., 28.),
                (64., 48., 56.),
                (29., 78., 50.),
                (76., 78., 32.),
            ] {
                rect(&mut art, x, y, w, 26., 6., 0x87969D);
                rect(&mut art, x, y - 3., w - 4., 18., 5., 0xBBC6C8);
            }
        }
        5 | 10 => {
            for x in [10., 86.] {
                rect(&mut art, x, 48., 19., 94., 6., edge);
                rect(&mut art, x, 48., 12., 84., 4., light);
            }
            if index == 5 {
                rect(&mut art, 48., 48., 64., 80., 5., edge);
                for x in [29., 48., 67.] {
                    rect(&mut art, x, 48., 17., 72., 3., wood);
                }
                line(&mut art, 25., 72., 69., 24., 5., light);
                for y in [23., 73.] {
                    rect(&mut art, 26., y, 24., 9., 3., 0x434044);
                }
                for (r, c) in [(7., edge), (4., 0xFFCE55)] {
                    art.paint(rgb(c, 1.), |p| sd_circle(p, Vec2::new(68., 50.), r));
                }
            }
        }
        6 => {
            let center = Vec2::splat(48.);
            // Each corner has a single point shared by its two adjacent sides.
            for i in 0..8 {
                let d = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                let reach = if i % 2 == 0 { 48. } else { 60. };
                let base = center + d * 25.;
                for (inset, half_width, color) in [(0., 15., 0x422D22), (6., 10., 0xE9BF83)] {
                    art.paint(rgb(color, 1.), |p| {
                        sd_triangle(
                            p,
                            center + d * (reach - inset),
                            base + d.perp() * half_width,
                            base - d.perp() * half_width,
                        )
                    });
                }
            }
            // Solid end grain of a single log.
            for (r, color) in [
                (34., 0x482C1E),
                (30., 0x90512C),
                (25., 0xE0A660),
                (18., 0xBB753F),
                (14., 0xDEA05D),
            ] {
                art.paint(rgb(color, 1.), |p| {
                    sd_poly(p, center, 8, r, std::f32::consts::FRAC_PI_8)
                });
            }
        }
        7 => {
            rect(&mut art, 48., 49., 94., 73., 11., edge);
            rect(&mut art, 48., 51., 85., 60., 7., wood);
            rect(&mut art, 48., 34., 84., 30., 7., light);
            rect(&mut art, 48., 51., 88., 6., 2., edge);
            for x in [20., 76.] {
                rect(&mut art, x, 49., 11., 67., 3., 0x593B2B);
            }
            rect(&mut art, 48., 53., 25., 24., 5., edge);
            rect(&mut art, 48., 52., 17., 16., 3., 0xECC054);
            line(&mut art, 48., 51., 48., 55., 2.8, edge);
        }
        8 => return make_campfire_image(true, true),
        _ => {
            let rim = 0x342E32;
            let coat = 0x71646A;
            for side in [-1., 1.] {
                let at = |x, y| Vec2::new(48. + side * x, y);
                for (inset, col) in [(0., rim), (6., 0xAB8D80)] {
                    art.paint(rgb(col, 1.), |p| {
                        sd_triangle(
                            p,
                            at(40. - inset, 8. + inset * 1.6),
                            at(44. - inset, 47.),
                            at(9. + inset, 33.),
                        ) - 2.
                    });
                }
            }
            rect(&mut art, 48., 51., 94., 55., 23., rim);
            rect(&mut art, 48., 51., 85., 46., 19., coat);
            rect(&mut art, 48., 45., 67., 27., 13., 0x8B7B7B);
            for x in [17., 79.] {
                rect(&mut art, x, 68., 29., 35., 12., rim);
                rect(&mut art, x, 67., 20., 26., 9., 0xCEBAA4);
            }
            line(&mut art, 24., 66., 72., 66., 11., rim);
            line(&mut art, 24., 65., 72., 65., 7., 0xE3CFB3);
            // Central tuft breaks the straight edge of the fur.
            art.paint(rgb(coat, 1.), |p| {
                sd_triangle(
                    p,
                    Vec2::new(32., 51.),
                    Vec2::new(64., 51.),
                    Vec2::new(48., 65.),
                )
            });
        }
    }
    art.into_image()
}
