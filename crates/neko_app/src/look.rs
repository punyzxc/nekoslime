//! The approved look in numbers. Everything here was chosen by eye together with the player.
use bevy::prelude::*;

// jelly
pub const SATURATION: f32 = 1.25;
pub const DENSITY: f32 = 1.35;
pub const ROUGHNESS: f32 = 0.13;
pub const REFLECTANCE: f32 = 0.42;
pub const VOXEL: f32 = 0.05;

// the lamp: its rays are parallel for the shaders, so the light that throws shadows stands far away as well
pub const LAMP_FAR: f32 = 45.;
pub const LAMP_ANGLES: (f32, f32) = (0.05, 0.58);
/// The pool of light leans towards the lamp.
pub const LAMP_AIM: Vec3 = Vec3::new(-0.9, 0., -0.2);

pub const LAMP: f32 = 15_000_000.;
pub const LAMP_COLOR: &str = "FFC596";
/// Cool light of the evening window.
pub const WINDOW: f32 = 380.;
pub const WINDOW_COLOR: &str = "A79CFF";
/// Soft light from everywhere above.
pub const SKY: f32 = 820.;
pub const SKY_COLOR: &str = "DCC2F4";
/// Warm pool under the lamp shade.
pub const POOL: f32 = 110_000.;
pub const POOL_COLOR: &str = "FFCB95";
// the same places by day
pub const SUN: f32 = 13_000_000.;
pub const SUN_COLOR: &str = "FFE8CC";
pub const WINDOW_DAY: f32 = 700.;
pub const WINDOW_COLOR_DAY: &str = "CFE0FF";
pub const SKY_DAY: f32 = 1500.;
pub const SKY_COLOR_DAY: &str = "F0E8FF";
/// Soft light from all sides. Too much of it makes everything flat, the lamp and the window have to win.
pub const REFLECTIONS: f32 = 330.;
pub const REFLECTIONS_DAY: f32 = 440.;
/// The same for the stickers.
pub const REFLECTIONS_STICKER: f32 = 630.;
pub const SHADE_GLOW: f32 = 0.55;
/// Bulbs of the garland by night.
pub const BULB_GLOW: f32 = 2.7;

// the cats of the room: from the lamp by night, from the window by day
pub const ROOM_LAMP: (Vec3, Vec3) = (Vec3::new(0.88, 0.32, -0.12), Vec3::new(2.9, 1.95, 1.25));
pub const ROOM_WINDOW: (Vec3, Vec3) = (Vec3::new(0.74, 0.60, 0.16), Vec3::new(2.5, 2.4, 2.2));
/// By day more light comes from everywhere: so many times deeper is the colour of the room cats then, and so much of the window they get.
pub const ROOM_DAY_DENSE: f32 = 2.4;
pub const ROOM_DAY_LIGHT: f32 = 0.58;
/// The small cats of the islands: the moon and the lanterns by night, the sun by day.
pub const ISLES_MOON: (Vec3, Vec3) = (Vec3::new(-0.64, 0.64, 0.43), Vec3::new(1.25, 1.10, 1.30));
pub const ISLES_SUN: (Vec3, Vec3) = (Vec3::new(-0.64, 0.64, 0.43), Vec3::new(1.9, 1.7, 1.4));
/// How deep their colour is by night and by day.
pub const ISLES_DENSE: (f32, f32) = (1.5, 5.5);
/// A sticker is lit from the upper left, like everything that lies on paper.
pub const STICKER: (Vec3, Vec3) = (
    Vec3::new(-0.515, 0.707, -0.4845),
    Vec3::new(2.9, 2.35, 1.95),
);

// materials: honey wood on a picnic cloth
pub const TILES: &str = "D9A673";
pub const RIM: &str = "EBC088";
pub const CLOTH_BASE: &str = "E6D6B4";
pub const CLOTH_LINES: &str = "6FA3AE";
pub const ROOM: &str = "16284A";
pub const ROOM_DAY: &str = "9CCBD2";

// camera
pub const BLOOM: f32 = 0.14;
pub const APERTURE: f32 = 0.10;

// colours
pub const DARK: Color = Color::srgb(0.094, 0.082, 0.145);
/// What is seen where nothing is drawn, by day.
pub const BRIGHT: Color = Color::srgb(0.80, 0.74, 0.82);

pub fn srgb(hex: &str) -> Vec4 {
    LinearRgba::from(Srgba::hex(hex).unwrap_or(Srgba::WHITE)).to_vec4()
}

/// A number of the look. While developing, `NEKO_LOOK="lamp=2e7 cloth=6B5A78"` tries another value without a build.
pub fn num(name: &str, value: f32) -> f32 {
    tried(name).and_then(|v| v.parse().ok()).unwrap_or(value)
}

/// A colour of the look, see [`num`].
pub fn hue(name: &str, hex: &str) -> Vec4 {
    srgb(tried(name).as_deref().unwrap_or(hex))
}

pub fn light(name: &str, hex: &str) -> Color {
    Color::LinearRgba(LinearRgba::from_vec4(hue(name, hex)))
}

fn tried(name: &str) -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let all = std::env::var("NEKO_LOOK").ok()?;
    all.split_whitespace()
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
}
