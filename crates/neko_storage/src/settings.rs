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
    pub time: TimeOfDay,
    #[serde(rename = "glass")]
    pub paper: PaperTone,
    /// Cats under the pointer do not tell their names.
    pub hide_names: bool,
    /// New versions do not come by themselves.
    pub stay_as_is: bool,
}

/// The light and the dark theme are day and night of the little world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeOfDay {
    #[default]
    Night,
    Day,
    /// The same as outside of the player's window.
    Clock,
}

/// The paper of the interface. The names in the file are older than the paper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperTone {
    /// Blue at night, cream by day.
    #[default]
    Auto,
    #[serde(rename = "dark")]
    Blue,
    #[serde(rename = "clear")]
    Cream,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenMode {
    #[default]
    Windowed,
    /// A window without a frame over the whole monitor.
    Borderless,
    /// The monitor belongs to the game alone and may change its resolution.
    Fullscreen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Msaa {
    Off,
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

/// The language in which the game talks to the video card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Api {
    /// Starts sooner and is a little faster. Without it the game takes the other one by itself.
    #[default]
    Vulkan,
    DirectX,
}

/// What the game measures on the video card. All of it costs a little speed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measures {
    Nothing,
    /// How long a frame takes.
    #[default]
    Time,
    /// Also how many triangles and pixels there are.
    Everything,
}

/// Every component of the picture on its own. The renderer reads this and nothing else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    /// Name of the video card; nothing = the strongest one. Needs a restart.
    pub card: Option<String>,
    /// Needs a restart.
    pub api: Api,
    /// Memory of the video card is taken in small pieces. Needs a restart.
    pub save_memory: bool,
    /// Needs a restart.
    pub measures: Measures,
    pub mode: ScreenMode,
    /// Width and height in pixels; nothing = as big as the monitor, for a window as big as is comfortable.
    pub size: Option<[u32; 2]>,
    pub vsync: bool,
    /// The picture follows the mouse sooner, but there may be fewer frames. Needs a restart.
    pub quick: bool,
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
    pub depth_of_field: bool,
    pub bloom: bool,
    pub air: bool,
    /// Rays of the sun and the moon.
    pub rays: bool,
    pub foliage: bool,
    /// Game logic and drawing on different threads. Needs a restart.
    pub parallel: bool,
}

/// Ready sets of picture settings. Every single one can still be changed on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Video {
    pub fn set_quality(&mut self, quality: Quality) {
        let high = quality == Quality::High;
        let low = quality == Quality::Low;
        *self = Self {
            render_scale: if low { 75 } else { 100 },
            msaa: if low { Msaa::Off } else { Msaa::X4 },
            shadows: if high { Shadows::High } else { Shadows::Low },
            jelly_layers: match quality {
                Quality::Low => 1,
                Quality::Medium => 4,
                Quality::High => 8,
            },
            bubbles: !low,
            depth_of_field: !low,
            bloom: true,
            air: !low,
            rays: !low,
            foliage: true,
            ..self.clone()
        };
    }

    /// The set these settings belong to, or nothing when the player has mixed their own.
    pub fn quality(&self) -> Option<Quality> {
        [Quality::Low, Quality::Medium, Quality::High]
            .into_iter()
            .find(|q| {
                let mut same = self.clone();
                same.set_quality(*q);
                same == *self
            })
    }
}

impl Default for Video {
    fn default() -> Self {
        Self {
            card: None,
            api: Api::default(),
            save_memory: false,
            measures: Measures::default(),
            mode: ScreenMode::default(),
            size: None,
            vsync: true,
            quick: false,
            fps_limit: 0,
            rest_when_idle: true,
            render_scale: 100,
            msaa: Msaa::default(),
            shadows: Shadows::default(),
            jelly_layers: 8,
            bubbles: true,
            depth_of_field: true,
            bloom: true,
            air: true,
            rays: true,
            foliage: true,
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
        v.size = v
            .size
            .map(|[w, h]| [w.clamp(960, 7680), h.clamp(540, 4320)]);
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
