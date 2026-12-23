//! Soft sounds of jelly and the quiet evening behind them.
use crate::{Screen, hand::Attention, settings::Prefs, sky::Sky, start::Options};
use bevy::{audio::Volume, prelude::*};
use neko_slime::Dice;

#[derive(Message, Clone, Copy, Debug)]
pub enum Sound {
    Press,
    Lift,
    Turn,
    Land {
        cells: usize,
        speed: f32,
    },
    /// A cat jumps for joy; every next one sings a little higher.
    Hop {
        step: usize,
    },
    Refuse,
    Hint,
    Purr,
    Win,
    /// A sticker lies down, a page is closed.
    Click,
    Back,
    /// The green visitor; `near`: 1 = right in front of the player.
    Little {
        what: Little,
        near: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Little {
    Hop,
    Land,
    Roll,
    Splat,
    Mew,
}

#[derive(Resource)]
pub struct Records {
    press: Vec<Handle<AudioSource>>,
    land: Vec<Handle<AudioSource>>,
    lift: Handle<AudioSource>,
    turn: Handle<AudioSource>,
    refuse: Handle<AudioSource>,
    hint: Handle<AudioSource>,
    purr: Handle<AudioSource>,
    win: Handle<AudioSource>,
    click: Handle<AudioSource>,
    back: Handle<AudioSource>,
    hop: Handle<AudioSource>,
    splat: Handle<AudioSource>,
    mew: Vec<Handle<AudioSource>>,
}

/// What a night sounds like: behind a window it rains, in the forest crickets sing.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Evening {
    Rain,
    Crickets,
}

/// How loud the rain and the crickets are now.
#[derive(Resource, Default)]
pub struct Night([f32; 2]);

impl Night {
    /// What is heard, in one word; for tests.
    pub fn heard(&self) -> &'static str {
        match self.0.map(|v| v > 0.) {
            [false, false] => "nothing",
            [true, false] => "rain",
            [false, true] => "crickets",
            _ => "both",
        }
    }
}

/// Steps that sound well in any order.
const SCALE: [f32; 8] = [0.75, 0.84, 0.94, 1.12, 1.26, 1.5, 1.68, 1.88];

/// The ear hears loudness, not amplitude: half of the slider should sound like a half.
fn loudness(percent: u32) -> f32 {
    (percent as f32 / 100.).powi(2)
}

pub fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let one = |name: &str| assets.load(format!("sounds/{name}.ogg"));
    let several = |name: &str| (1..=3).map(|i| one(&format!("{name}-{i}"))).collect();
    commands.insert_resource(Records {
        press: several("press"),
        land: several("land"),
        lift: one("lift"),
        turn: one("turn"),
        refuse: one("refuse"),
        hint: one("hint"),
        purr: one("purr"),
        win: one("win"),
        click: one("click"),
        back: one("back"),
        hop: one("hop"),
        splat: one("splat"),
        mew: (1..=2).map(|i| one(&format!("mew-{i}"))).collect(),
    });
    for (evening, name) in [(Evening::Rain, "evening"), (Evening::Crickets, "crickets")] {
        commands.spawn((
            evening,
            AudioPlayer::<AudioSource>(one(name)),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.)),
        ));
    }
}

pub fn play(
    mut commands: Commands,
    records: Res<Records>,
    prefs: Res<Prefs>,
    (attention, options): (Res<Attention>, Res<Options>),
    mut sounds: MessageReader<Sound>,
    mut dice: Local<Option<Dice>>,
) {
    let dice = dice.get_or_insert(Dice(0xCA7_5EED));
    // a robot that nobody sees is not heard either
    let quiet = options.quiet || prefs.audio.quiet_in_background && !attention.0;
    let volume = loudness(prefs.audio.master) * loudness(prefs.audio.effects);
    // a few cats landing at once are one sound, not a wall of it
    let several = sounds.len().max(1) as f32;
    let volume = volume / several.sqrt();
    for sound in sounds.read().take(4) {
        if quiet || volume == 0. {
            continue;
        }
        let several =
            |list: &[Handle<AudioSource>], dice: &mut Dice| list[dice.below(list.len())].clone();
        let (record, level, pitch) = match *sound {
            Sound::Press => (several(&records.press, dice), 0.75, 1.),
            Sound::Land { cells, speed } => (
                several(&records.land, dice),
                // big cats sound a bit lower, never louder
                0.55 + 0.25 * (speed / 6.).min(1.),
                1.10 - 0.05 * cells as f32,
            ),
            Sound::Hop { step } => (records.press[1].clone(), 0.8, SCALE[step % SCALE.len()]),
            Sound::Lift => (records.lift.clone(), 0.65, 1.),
            Sound::Turn => (records.turn.clone(), 0.6, 1.),
            Sound::Refuse => (records.refuse.clone(), 0.8, 1.),
            Sound::Hint => (records.hint.clone(), 0.7, 1.),
            Sound::Purr => (records.purr.clone(), 0.5, 1.),
            Sound::Win => (records.win.clone(), 0.9, 1.),
            Sound::Click => (records.click.clone(), 0.6, 1.),
            Sound::Back => (records.back.clone(), 0.6, 1.),
            Sound::Little { what, near } => {
                let (record, level, pitch) = match what {
                    Little::Hop => (records.hop.clone(), 0.40, 1.15),
                    Little::Land => (several(&records.press, dice), 0.42, 1.25),
                    Little::Roll => (several(&records.press, dice), 0.16, 1.5),
                    Little::Splat => (records.splat.clone(), 0.75, 1.),
                    Little::Mew => (several(&records.mew, dice), 0.50, 1.1),
                };
                (record, level * near, pitch)
            }
        };
        let vary = if matches!(sound, Sound::Win | Sound::Hint | Sound::Hop { .. }) {
            0.
        } else {
            0.07
        };
        commands.spawn((
            AudioPlayer::<AudioSource>(record),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(level * volume))
                .with_speed(pitch * (1. + vary * (dice.roll() * 2. - 1.))),
        ));
    }
}

pub fn evening(
    time: Res<Time<Real>>,
    prefs: Res<Prefs>,
    (sky, screen): (Res<Sky>, Res<State<Screen>>),
    (attention, options): (Res<Attention>, Res<Options>),
    mut sinks: Query<(&Evening, &mut AudioSink)>,
    mut night: ResMut<Night>,
) {
    let quiet = prefs.audio.quiet_in_background && !attention.0;
    let loud = if quiet {
        0.
    } else {
        loudness(prefs.audio.master) * loudness(prefs.audio.ambience) * (1. - sky.day())
    };
    let forest = sky.leaves && *screen.get() == Screen::Play;
    for (i, now) in night.0.iter_mut().enumerate() {
        let here = (i == Evening::Crickets as usize) == forest;
        let goal = if here { loud } else { 0. };
        *now += (goal - *now) * (time.delta_secs() * 2.5).min(1.);
        if (*now - goal).abs() < 0.001 {
            *now = goal;
        }
    }
    for (evening, mut sink) in &mut sinks {
        let now = if options.quiet {
            0.
        } else {
            night.0[*evening as usize]
        };
        if sink.volume() != Volume::Linear(now) {
            sink.set_volume(Volume::Linear(now));
        }
        // what nobody hears takes no work either
        if (now == 0.) != sink.is_paused() {
            sink.toggle_playback();
        }
    }
}
