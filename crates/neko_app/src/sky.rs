//! Day and night. The light and the dark theme of the game are not colours of buttons but the hour in the little world.
use crate::{Screen, game::Act, look, scene::MainCamera, settings::Prefs};
use bevy::{light::EnvironmentMapLight, prelude::*, render::storage::ShaderBuffer};
use chrono::Timelike;
use neko_storage::{PaperTone, TimeOfDay};
use std::f32::consts::TAU;

/// Seconds from night to day: long enough to watch the sun come up.
const DAWN: f32 = 9.;
/// Seconds for the paper of the interface.
const PAPER: f32 = 0.5;
/// Seconds for the switch in the corner.
const SWITCH: f32 = 0.35;
/// The light of dawn and dusk.
const RED: LinearRgba = LinearRgba::rgb(1.0, 0.42, 0.20);

#[derive(Resource)]
pub struct Sky {
    /// 0 = night, 1 = day, at an even pace.
    day: f32,
    /// 0 = blue paper, 1 = cream paper.
    paper: f32,
    /// The switch in the corner: it does not wait for the sun.
    switch: f32,
    /// The way between day and night leads through the evening, not through the morning.
    evening: bool,
    started: bool,
    /// On the table: the sun and the moon come through leaves and not through a window.
    pub leaves: bool,
    /// What the shaders read, see `for_shaders`.
    pub buffer: Handle<ShaderBuffer>,
}

/// A light at night and by day: colour and strength.
#[derive(Component, Clone, Copy)]
pub struct Shine {
    pub night: (Color, f32),
    pub day: (Color, f32),
}

impl Shine {
    pub fn new(night: (&str, f32), day: (&str, f32)) -> Self {
        let part = |(color, strength): (&str, f32)| (look::light("", color), strength);
        Self {
            night: part(night),
            day: part(day),
        }
    }

    /// `red`: how close it is to sunrise or sunset.
    fn at(&self, day: f32, red: f32) -> (Color, f32) {
        let color = self.night.0.to_linear() * (1. - day) + self.day.0.to_linear() * day;
        let color = color.mix(&RED, red * 0.5);
        (
            color.into(),
            self.night.1.lerp(self.day.1, day) * (1. - 0.25 * red),
        )
    }

    /// The moon hands over to the sun: one fades while it goes down, then the other one comes up.
    fn hand_over(&self, day: f32) -> (Color, f32) {
        let (moon, sun) = (1. - ease(0.05, 0.46, day), ease(0.48, 1., day));
        if sun > 0. {
            let color = RED.mix(&self.day.0.to_linear(), ease(0.1, 0.9, sun));
            (color.into(), self.day.1 * sun)
        } else {
            (self.night.0, self.night.1 * moon)
        }
    }
}

/// The main light of a place: it comes from the moon or the sun and goes round with them.
#[derive(Component, Clone, Copy)]
pub struct Sweep {
    pub from: Vec3,
    pub to: Vec3,
}

impl Sweep {
    /// `turn`: how far the moon or the sun is from its highest point, -0.25..0.25.
    fn at(&self, turn: f32) -> Transform {
        let arm = Quat::from_rotation_y(-turn * TAU * 0.45) * (self.from - self.to);
        let arm = arm * Vec3::new(1., 1. - 1.6 * turn.abs(), 1.);
        Transform::from_translation(self.to + arm).looking_at(self.to, Vec3::Y)
    }
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    smooth(((x - a) / (b - a)).clamp(0., 1.))
}

fn smooth(u: f32) -> f32 {
    u * u * (3. - 2. * u)
}

impl Sky {
    pub fn new(buffers: &mut Assets<ShaderBuffer>) -> Self {
        Self {
            day: 0.,
            paper: 0.,
            switch: 0.,
            evening: false,
            started: false,
            leaves: false,
            buffer: buffers.add(ShaderBuffer::from(vec![[0f32; 4]; 2])),
        }
    }

    pub fn day(&self) -> f32 {
        smooth(self.day)
    }

    pub fn paper(&self) -> f32 {
        smooth(self.paper)
    }

    pub fn switch(&self) -> f32 {
        smooth(self.switch)
    }

    /// The turn of the sky: 0 = the middle of the night, 0.5 = noon, and on to the next night.
    fn turn(&self) -> f32 {
        if self.evening {
            1. - self.day() / 2.
        } else {
            self.day() / 2.
        }
    }

    /// How red the light is: only on the way between night and day.
    fn red(&self) -> f32 {
        let day = self.day();
        (4. * day * (1. - day)).powi(2)
    }

    /// x = day, y = the turn of the sky, z = how red the light is, w = 1 in the evening. Then: x = 1 under leaves.
    pub fn for_shaders(&self) -> [[f32; 4]; 2] {
        let evening = f32::from(u8::from(self.evening));
        let leaves = f32::from(u8::from(self.leaves));
        [
            [self.day(), self.turn(), self.red(), evening],
            [leaves, 0., 0., 0.],
        ]
    }
}

pub fn is_day(time: TimeOfDay) -> bool {
    match time {
        TimeOfDay::Night => false,
        TimeOfDay::Day => true,
        TimeOfDay::Clock => (7..19).contains(&chrono::Local::now().hour()),
    }
}

/// The switch between day and night works everywhere.
pub fn switch(mut acts: MessageReader<Act>, mut prefs: ResMut<Prefs>) {
    for act in acts.read() {
        if *act == Act::Daytime {
            prefs.time = if is_day(prefs.time) {
                TimeOfDay::Night
            } else {
                TimeOfDay::Day
            };
        }
    }
}

pub fn pass_time(
    time: Res<Time<Real>>,
    prefs: Res<Prefs>,
    screen: Res<State<Screen>>,
    mut sky: ResMut<Sky>,
    mut clock: Local<(f32, bool)>,
    mut spots: Query<(&Shine, &mut SpotLight, Option<(&Sweep, &mut Transform)>)>,
    mut points: Query<(&Shine, &mut PointLight), Without<SpotLight>>,
    mut suns: Query<(&Shine, &mut DirectionalLight)>,
    camera: Single<(&mut Camera, Option<&mut EnvironmentMapLight>), With<MainCamera>>,
) {
    // the real clock is asked now and then, not every frame
    clock.0 -= time.delta_secs();
    if clock.0 <= 0. || prefs.is_changed() {
        *clock = (20., is_day(prefs.time));
    }
    let clear = match prefs.paper {
        PaperTone::Auto => clock.1,
        PaperTone::Blue => false,
        PaperTone::Cream => true,
    };
    let goal = [clock.1, clear].map(|b| f32::from(u8::from(b)));
    let goal = (goal[0], goal[1], goal[0]);
    let dt = time.delta_secs().min(0.05);
    let step =
        |now: f32, goal: f32, seconds: f32| now + (goal - now).clamp(-dt / seconds, dt / seconds);
    let next = if sky.started {
        // the paper turns over in the middle of the dawn, and quickly: half way between both colours nothing can be read
        let paper = match prefs.paper {
            PaperTone::Auto => f32::from(u8::from(sky.day > 0.5)),
            _ => goal.1,
        };
        (
            step(sky.day, goal.0, DAWN),
            step(sky.paper, paper, PAPER),
            step(sky.switch, goal.0, SWITCH),
        )
    } else {
        goal
    };
    // under the open sky there is no room to reflect
    let open = if *screen.get() == Screen::Map {
        0.45
    } else {
        1.
    };
    let reflections = open
        * look::num("env", look::REFLECTIONS)
            .lerp(look::num("env_day", look::REFLECTIONS_DAY), smooth(next.0));
    let (mut camera, env) = camera.into_inner();
    if let Some(mut env) = env
        && env.intensity != reflections
    {
        env.intensity = reflections;
    }
    if sky.started && next == (sky.day, sky.paper, sky.switch) {
        return;
    }
    (sky.day, sky.paper, sky.switch) = next;
    sky.started = true;
    // a new way begins only from the full day or the full night; turning back half way retraces the same one
    if sky.day == 0. || sky.day == 1. {
        sky.evening = sky.day == 1.;
    }
    let (day, red, turn) = (sky.day(), sky.red(), sky.turn());
    camera.clear_color = ClearColorConfig::Custom(look::DARK.mix(&look::BRIGHT, day));
    for (shine, mut light, sweep) in &mut spots {
        let Some((sweep, mut place)) = sweep else {
            (light.color, light.intensity) = shine.at(day, red);
            continue;
        };
        (light.color, light.intensity) = shine.hand_over(day);
        // whoever is up now: the moon around midnight, the sun around noon
        let up = if day < 0.47 {
            turn - turn.round()
        } else {
            turn - 0.5
        };
        *place = sweep.at(up.clamp(-0.25, 0.25));
    }
    for (shine, mut light) in &mut points {
        (light.color, light.intensity) = shine.at(day, 0.);
    }
    for (shine, mut light) in &mut suns {
        (light.color, light.illuminance) = shine.at(day, red);
    }
}
