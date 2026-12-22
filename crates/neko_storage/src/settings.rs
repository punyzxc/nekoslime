use crate::Document;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Everything that belongs to this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub video: Video,
    pub audio: Audio,
    /// Look straight from above.
    pub top_view: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenMode {
    #[default]
    Windowed,
    Borderless,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Msaa {
    Off,
    X2,
    #[default]
    X4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shadows {
    Off,
    Low,
    #[default]
    High,
}

/// Every component of the picture on its own. The renderer reads this and nothing else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub mode: ScreenMode,
    pub vsync: bool,
    /// Frames per second; 0 means no limit.
    pub fps_limit: u32,
    /// Fewer frames while nobody plays.
    pub rest_when_idle: bool,
    /// Size of the 3D picture in percent of the window; the interface stays sharp.
    pub render_scale: u32,
    pub msaa: Msaa,
    pub shadows: Shadows,
    /// How many cats can be seen through each other.
    pub jelly_layers: u32,
    pub bubbles: bool,
    pub cat_light: bool,
    pub depth_of_field: bool,
    pub bloom: bool,
    pub air: bool,
    pub foliage: bool,
    pub glass_blur: bool,
    /// Game logic and drawing on different threads. Needs a restart.
    pub parallel: bool,
}

impl Default for Video {
    fn default() -> Self {
        Self {
            mode: ScreenMode::default(),
            vsync: true,
            fps_limit: 0,
            rest_when_idle: true,
            render_scale: 100,
            msaa: Msaa::default(),
            shadows: Shadows::default(),
            jelly_layers: 8,
            bubbles: true,
            cat_light: true,
            depth_of_field: true,
            bloom: true,
            air: true,
            foliage: true,
            glass_blur: true,
            parallel: true,
        }
    }
}

/// Volumes in percent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Audio {
    pub master: u32,
    pub effects: u32,
    pub ambience: u32,
    /// Silence while another window is in front.
    pub quiet_in_background: bool,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            master: 80,
            effects: 80,
            ambience: 45,
            quiet_in_background: true,
        }
    }
}

impl Document for Settings {
    const FILE: &'static str = "settings.json";
    const SCHEMA: u32 = 1;
    const UPGRADES: &'static [fn(Value) -> Value] = &[];

    fn tidy(&mut self) {
        let v = &mut self.video;
        v.render_scale = v.render_scale.clamp(50, 100);
        v.jelly_layers = v.jelly_layers.clamp(1, 8);
        if v.fps_limit != 0 {
            v.fps_limit = v.fps_limit.clamp(30, 500);
        }
        for volume in [
            &mut self.audio.master,
            &mut self.audio.effects,
            &mut self.audio.ambience,
        ] {
            *volume = (*volume).min(100);
        }
    }
}
