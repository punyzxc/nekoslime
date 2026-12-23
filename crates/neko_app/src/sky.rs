//! Day and night. The light and the dark theme of the game are not colours of buttons but the hour in the little world.
use crate::{
    game::Act,
    look::{self, srgb},
    scene::MainCamera,
    settings::Prefs,
};
use bevy::{light::EnvironmentMapLight, prelude::*, render::storage::ShaderBuffer};
use chrono::Timelike;
use neko_storage::{GlassTone, TimeOfDay};

/// Seconds from night to day.
const DAWN: f32 = 2.2;
const GLASS: f32 = 0.7;

#[derive(Resource)]
pub struct Sky {
    /// 0 = night, 1 = day, at an even pace.
    day: f32,
    /// 0 = dark glass, 1 = clear glass.
    glass: f32,
    started: bool,
    /// What the shaders read: x = day.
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

    fn at(&self, day: f32) -> (Color, f32) {
        let color = self.night.0.to_linear() * (1. - day) + self.day.0.to_linear() * day;
        (color.into(), self.night.1.lerp(self.day.1, day))
    }
}

fn smooth(u: f32) -> f32 {
    u * u * (3. - 2. * u)
}

impl Sky {
    pub fn new(buffers: &mut Assets<ShaderBuffer>) -> Self {
        Self {
            day: 0.,
            glass: 0.,
            started: false,
            buffer: buffers.add(ShaderBuffer::from(vec![[0f32; 4]])),
        }
    }

    pub fn day(&self) -> f32 {
        smooth(self.day)
    }

    pub fn glass(&self) -> f32 {
        smooth(self.glass)
    }

    pub fn for_shaders(&self) -> [f32; 4] {
        [self.day(), 0., 0., 0.]
    }

    /// The colour of words on glass.
    pub fn ink(&self) -> Vec3 {
        let light = self.day() * self.glass();
        let (ivory, plum) = (srgb(look::IVORY_HEX), srgb(look::PLUM));
        ivory.lerp(plum, light).truncate()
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
    mut sky: ResMut<Sky>,
    mut clock: Local<(f32, bool)>,
    mut spots: Query<(&Shine, &mut SpotLight)>,
    mut points: Query<(&Shine, &mut PointLight), Without<SpotLight>>,
    mut suns: Query<(&Shine, &mut DirectionalLight)>,
    camera: Single<(&mut Camera, Option<&mut EnvironmentMapLight>), With<MainCamera>>,
) {
    // the real clock is asked now and then, not every frame
    clock.0 -= time.delta_secs();
    if clock.0 <= 0. || prefs.is_changed() {
        *clock = (20., is_day(prefs.time));
    }
    let clear = match prefs.glass {
        GlassTone::Auto => clock.1,
        GlassTone::Dark => false,
        GlassTone::Clear => true,
    };
    let goal = (f32::from(u8::from(clock.1)), f32::from(u8::from(clear)));
    let dt = time.delta_secs().min(0.05);
    let step =
        |now: f32, goal: f32, seconds: f32| now + (goal - now).clamp(-dt / seconds, dt / seconds);
    let next = if sky.started {
        (step(sky.day, goal.0, DAWN), step(sky.glass, goal.1, GLASS))
    } else {
        goal
    };
    let reflections = look::num("env", look::REFLECTIONS)
        .lerp(look::num("env_day", look::REFLECTIONS_DAY), smooth(next.0));
    let (mut camera, env) = camera.into_inner();
    if let Some(mut env) = env
        && env.intensity != reflections
    {
        env.intensity = reflections;
    }
    if sky.started && next == (sky.day, sky.glass) {
        return;
    }
    (sky.day, sky.glass) = next;
    sky.started = true;
    let day = sky.day();
    camera.clear_color = ClearColorConfig::Custom(look::DARK.mix(&look::BRIGHT, day));
    for (shine, mut light) in &mut spots {
        (light.color, light.intensity) = shine.at(day);
    }
    for (shine, mut light) in &mut points {
        (light.color, light.intensity) = shine.at(day);
    }
    for (shine, mut light) in &mut suns {
        (light.color, light.illuminance) = shine.at(day);
    }
}
