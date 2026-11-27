use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::Font;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const ICON_PX: usize = 96; // размер процедурных иконок

const COL_TREE: Color = Color::srgb(0.20, 0.51, 0.33);
const COL_TREE_LIGHT: Color = Color::srgb(0.30, 0.57, 0.36);
const COL_TREE_OUTLINE: Color = Color::srgb(0.13, 0.36, 0.25);
const COL_TREE_HIGHLIGHT: Color = Color::srgba(0.67, 0.83, 0.49, 0.17);
const COL_TREE_WOOD: Color = Color::srgb(0.39, 0.27, 0.17);
const COL_STONE: Color = Color::srgb(0.93, 0.94, 0.95);
const COL_STONE_OUTLINE: Color = Color::srgb(0.74, 0.77, 0.80);
const COL_BODY: Color = Color::srgb(0.82, 0.92, 0.94);
const COL_BODY_OUTLINE: Color = Color::srgb(0.22, 0.48, 0.50);
const COL_EYE: Color = Color::srgb(0.07, 0.07, 0.09);

#[derive(Resource)]
pub(crate) struct Hud {
    pub(crate) wood: Handle<Image>,
    pub(crate) stone: Handle<Image>,
    pub(crate) berry: Handle<Image>,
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
    n: usize,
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
        Self {
            n,
            px: vec![[0.0; 4]; n * n],
        }
    }

    /// Закрашивает всё, где sdf(p) < 0, со сглаживанием краёв.
    pub(crate) fn paint(&mut self, col: [f32; 4], sdf: impl Fn(Vec2) -> f32) {
        for y in 0..self.n {
            for x in 0..self.n {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let a = (0.5 - sdf(p)).clamp(0.0, 1.0) * col[3];
                if a <= 0.0 {
                    continue;
                }
                let d = &mut self.px[y * self.n + x];
                let out_a = a + d[3] * (1.0 - a);
                for c in 0..3 {
                    d[c] = (col[c] * a + d[c] * d[3] * (1.0 - a)) / out_a;
                }
                d[3] = out_a;
            }
        }
    }

    pub(crate) fn into_image(self) -> Image {
        let mut data = Vec::with_capacity(self.n * self.n * 4);
        for p in &self.px {
            for c in 0..4 {
                data.push((p[c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        Image::new(
            Extent3d {
                width: self.n as u32,
                height: self.n as u32,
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

fn sd_capsule(p: Vec2, a: Vec2, b: Vec2, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
    (pa - ba * h).length() - r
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

fn make_stone_icon() -> Image {
    let mut cv = Canvas::new(ICON_PX);
    let c = Vec2::new(48.0, 50.0);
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

pub(crate) fn setup_shared(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    commands.insert_resource(Hud {
        wood: images.add(make_wood_icon()),
        stone: images.add(make_stone_icon()),
        berry: images.add(make_berry_icon()),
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
