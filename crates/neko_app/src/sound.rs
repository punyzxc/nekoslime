//! Soft sounds of jelly and the quiet evening behind them.
use crate::{Screen, hand::Attention, settings::Prefs, sky::Sky, start::Options};
use bevy::prelude::*;
use neko_slime::Dice;
use rodio::{
    Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source,
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait},
    },
};
use std::{
    fs,
    io::Cursor,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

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

/// A record as it lies in its file; it is unpacked while it plays.
#[derive(Clone)]
struct Record(Arc<[u8]>);

impl Record {
    fn source(&self) -> Option<Decoder<Cursor<Arc<[u8]>>>> {
        Decoder::new(Cursor::new(self.0.clone())).ok()
    }
}

#[derive(Resource)]
pub struct Records {
    press: Vec<Record>,
    land: Vec<Record>,
    lift: Record,
    turn: Record,
    refuse: Record,
    hint: Record,
    purr: Record,
    win: Record,
    click: Record,
    back: Record,
    hop: Record,
    splat: Record,
    mew: Vec<Record>,
    /// The rain and the crickets.
    evenings: [Record; 2],
}

impl Records {
    /// A record that is not there stays silent.
    pub fn read(folder: &Path) -> Self {
        let one = |name: &str| {
            let file = folder.join(format!("{name}.ogg"));
            let bytes = fs::read(&file)
                .inspect_err(|e| error!("{}: {e}", file.display()))
                .unwrap_or_default();
            Record(bytes.into())
        };
        let several = |name: &str, n: usize| (1..=n).map(|i| one(&format!("{name}-{i}"))).collect();
        Self {
            press: several("press", 3),
            land: several("land", 3),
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
            mew: several("mew", 2),
            evenings: [one("evening"), one("crickets")],
        }
    }
}

/// Where the sounds go. That changes when headphones come and go, so a helper keeps asking Windows about it.
#[derive(Resource)]
pub struct Ear {
    out: Option<MixerDeviceSink>,
    evenings: Vec<Player>,
    news: Mutex<Receiver<Option<MixerDeviceSink>>>,
}

/// So often the helper asks.
const ASK: Duration = Duration::from_millis(1500);

impl Ear {
    pub fn open() -> Self {
        let (tell, news) = channel();
        std::thread::spawn(move || follow(&tell));
        Self {
            out: None,
            evenings: vec![],
            news: Mutex::new(news),
        }
    }
}

/// Opens every new place for sounds and hands it over, until the game is over.
fn follow(tell: &Sender<Option<MixerDeviceSink>>) {
    let broken = Arc::new(AtomicBool::new(false));
    let mut now = None;
    loop {
        let device = cpal::default_host().default_output_device();
        let id = device.as_ref().and_then(|d| d.id().ok());
        if id != now || broken.swap(false, Ordering::Relaxed) {
            let out = device.and_then(|device| {
                let name = device.description().map(|d| d.name().to_owned());
                let broken = broken.clone();
                let mut out = DeviceSinkBuilder::from_device(device)
                    .map(|b| b.with_error_callback(move |_| broken.store(true, Ordering::Relaxed)))
                    .and_then(DeviceSinkBuilder::open_stream)
                    .inspect_err(|e| warn!("no sound: {e}"))
                    .ok()?;
                out.log_on_drop(false);
                info!("the sound goes to {}", name.unwrap_or_default());
                Some(out)
            });
            // what did not open is tried again
            now = id.filter(|_| out.is_some());
            if tell.send(out).is_err() {
                return;
            }
        }
        std::thread::sleep(ASK);
    }
}

/// Takes the new place for sounds. The rain goes on there.
pub fn listen(mut ear: ResMut<Ear>, records: Res<Records>) {
    let news = ear.news.get_mut().ok().and_then(|n| n.try_iter().last());
    let Some(out) = news else {
        return;
    };
    let evenings = out.iter().flat_map(|out| {
        records.evenings.iter().map(|record| {
            let player = Player::connect_new(out.mixer());
            player.pause();
            player.set_volume(0.);
            if let Some(source) = record.source() {
                player.append(source.repeat_infinite());
            }
            player
        })
    });
    ear.evenings = evenings.collect();
    ear.out = out;
}

/// What a night sounds like: behind a window it rains, in the forest crickets sing. This is the place of the crickets.
const CRICKETS: usize = 1;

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

pub fn play(
    ear: Res<Ear>,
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
        let several = |list: &[Record], dice: &mut Dice| list[dice.below(list.len())].clone();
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
        let pitch = pitch * (1. + vary * (dice.roll() * 2. - 1.));
        if let (Some(out), Some(source)) = (&ear.out, record.source()) {
            out.mixer().add(source.speed(pitch).amplify(level * volume));
        }
    }
}

pub fn evening(
    time: Res<Time<Real>>,
    prefs: Res<Prefs>,
    (sky, screen): (Res<Sky>, Res<State<Screen>>),
    (attention, options): (Res<Attention>, Res<Options>),
    ear: Res<Ear>,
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
        let here = (i == CRICKETS) == forest;
        let goal = if here { loud } else { 0. };
        *now += (goal - *now) * (time.delta_secs() * 2.5).min(1.);
        if (*now - goal).abs() < 0.001 {
            *now = goal;
        }
    }
    for (player, now) in ear.evenings.iter().zip(night.0) {
        let now = if options.quiet { 0. } else { now };
        if player.volume() != now {
            player.set_volume(now);
        }
        // what nobody hears takes no work either
        match (now == 0., player.is_paused()) {
            (true, false) => player.pause(),
            (false, true) => player.play(),
            _ => {}
        }
    }
}
