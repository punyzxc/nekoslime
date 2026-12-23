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
pub const REFLECTIONS: f32 = 420.;
pub const REFLECTIONS_DAY: f32 = 1100.;
pub const SHADE_GLOW: f32 = 0.55;
pub const FAIRY_GLOW: f32 = 7.;

// materials: quiet wood and linen, the cats carry the colour
pub const TILES: &str = "B79A9C";
pub const RIM: &str = "FFE6CE";
pub const CLOTH_BASE: &str = "6E5F80";
pub const CLOTH_LINES: &str = "B39FBC";
pub const ROOM: &str = "2A2444";
pub const ROOM_DAY: &str = "C9B8D0";

// camera
pub const BLOOM: f32 = 0.14;
pub const APERTURE: f32 = 0.10;

// colours
pub const DARK: Color = Color::srgb(0.094, 0.082, 0.145);
/// What is seen where nothing is drawn, by day.
pub const BRIGHT: Color = Color::srgb(0.80, 0.74, 0.82);
pub const IVORY: Color = Color::srgb(1., 0.95, 0.88);
pub const IVORY_HEX: &str = "FFF2E0";
/// Words by day.
pub const PLUM: &str = "3B2A55";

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
