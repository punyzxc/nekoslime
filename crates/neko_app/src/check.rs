//! Is it the video card or the game? For a few seconds the card gets as much work as it can take, and its driver is asked
//! how fast it runs and what holds it back.
use crate::{cards::short, look};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo, winit::WinitSettings};
use std::{
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};

/// What the player reads under the settings. It changes only when a check begins and when it ends.
#[derive(Resource, Default)]
pub struct Check {
    running: bool,
    words: String,
}

impl Check {
    pub fn begin(&mut self) {
        self.running = true;
        self.words = "Проверяю видеокарту, подожди 8 секунд…".into();
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn words(&self) -> &str {
        &self.words
    }
}

/// In the first seconds the card only gets faster, they do not count.
const RUN_UP: f32 = 3.;
const LONG: f32 = 8.;

/// What the driver of NVIDIA says about a card.
#[derive(Clone, Debug, PartialEq)]
struct Reading {
    name: String,
    /// Megahertz now, and the most this card can do.
    clock: f32,
    most: f32,
    /// Percent.
    busy: f32,
    watts: Option<f32>,
    /// More than this the card may not take.
    allowed: Option<f32>,
    degrees: Option<f32>,
    /// Bits from `nvml.h`: what holds the clock down.
    held: u64,
}

const ASK: &str = "name,clocks.current.graphics,clocks.max.graphics,utilization.gpu,power.draw,enforced.power.limit,temperature.gpu,clocks_throttle_reasons.active";
const HEAT: u64 = 0x20 | 0x40;
const POWER: u64 = 0x04 | 0x08 | 0x80;

impl Reading {
    fn parse(line: &str) -> Option<Self> {
        let all: Vec<_> = line.split(',').map(str::trim).collect();
        let [name, clock, most, busy, watts, allowed, degrees, held] = all[..] else {
            return None;
        };
        Some(Self {
            name: name.to_owned(),
            clock: clock.parse().ok()?,
            most: most.parse().ok()?,
            busy: busy.parse().ok()?,
            watts: watts.parse().ok(),
            allowed: allowed.parse().ok(),
            degrees: degrees.parse().ok(),
            held: u64::from_str_radix(held.trim_start_matches("0x"), 16).unwrap_or(0),
        })
    }

    /// The driver brings a small program that answers such questions.
    fn ask(card: &str) -> Option<Self> {
        if look::num("weak", 0.) > 0. {
            return Self::parse(WEAK);
        }
        let windows = PathBuf::from(std::env::var_os("SystemRoot")?);
        let mut ask = Command::new(windows.join("System32/nvidia-smi.exe"));
        ask.args([
            &format!("--query-gpu={ASK}"),
            "--format=csv,noheader,nounits",
        ]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            ask.creation_flags(0x0800_0000); // no black window over the game
        }
        let answer = ask.output().ok()?;
        let text = String::from_utf8_lossy(&answer.stdout).into_owned();
        text.lines()
            .filter_map(Self::parse)
            .find(|r| r.name == card)
    }

    /// Several readings in one: the middle of what changes, and everything that has ever held the card.
    fn together(mut all: Vec<Self>) -> Option<Self> {
        all.sort_by(|a, b| a.clock.total_cmp(&b.clock));
        let held = all.iter().fold(0, |held, r| held | r.held);
        let middle = all.len() / 2;
        let mut reading = all.into_iter().nth(middle)?;
        reading.held = held;
        Some(reading)
    }

    /// No card of a laptop takes that much, and nobody takes far more than allowed: the sensor is wrong.
    fn lies(&self) -> bool {
        let too_much = match self.allowed {
            Some(allowed) => allowed * 1.5,
            None if self.name.contains("Laptop") => 180.,
            None => return false,
        };
        self.watts.is_some_and(|w| w > too_much)
    }
}

/// The RTX 3050 from which this check has come.
const WEAK: &str =
    "NVIDIA GeForce RTX 3050 Laptop GPU, 210, 2100, 97, 255.30, [N/A], 48, 0x0000000000000004";

/// What it all means, for somebody who only wants to know whose fault it is.
fn verdict(card: &str, reading: Option<&Reading>, fps: f32) -> String {
    let card = short(card);
    let Some(r) = reading else {
        return format!(
            "{card}: {fps:.0} кадров/с. О частоте этой карты спросить некого, так умеют только карты NVIDIA."
        );
    };
    let mut facts = format!(
        "{card}: {:.0} МГц из {:.0}, загрузка {:.0} %",
        r.clock, r.most, r.busy
    );
    if let Some(watts) = r.watts {
        facts += &format!(", {watts:.0} Вт");
    }
    if let Some(degrees) = r.degrees {
        facts += &format!(", {degrees:.0} °C");
    }
    facts += &format!(", {fps:.0} кадров/с.");
    let part = r.clock / r.most.max(1.);
    let words = if part < 0.4 && r.busy >= 60. {
        let why = if r.lies() {
            "Датчик показывает невозможную мощность, и драйвер из-за него зажимает карту."
        } else if r.held & HEAT != 0 {
            "Она перегрелась, и её притормаживают."
        } else if r.held & POWER != 0 {
            "Ей не дают питания: проверь зарядку и режим ноутбука."
        } else {
            "Почему, драйвер не говорит."
        };
        format!(
            "Дело в видеокарте, а не в игре: она работает только на {:.0} % своей частоты. {why}",
            part * 100.
        )
    } else if fps >= 50. {
        "Всё хорошо: карта разгоняется как положено.".to_owned()
    } else if r.busy >= 85. {
        "Дело в игре: карта работает в полную силу, а кадров мало. Поможет качество пониже."
            .to_owned()
    } else {
        "Карте не хватает работы: не успевает процессор. Дело в игре или в других программах."
            .to_owned()
    };
    format!("{facts}\n{words}")
}

fn run(
    time: Res<Time<Real>>,
    card: Res<RenderAdapterInfo>,
    mut winit: ResMut<WinitSettings>,
    mut check: ResMut<Check>,
    mut age: Local<(f32, u32)>,
    mut readings: Local<Arc<Mutex<Vec<Reading>>>>,
) {
    if !check.running {
        return;
    }
    let (since, frames) = &mut *age;
    if *since == 0. {
        *readings = Arc::default();
        // a window without focus is held at 60 frames otherwise
        *winit = WinitSettings::continuous();
        let (name, all) = (card.name.clone(), readings.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs_f32(RUN_UP));
            for _ in 0..5 {
                let reading = Reading::ask(&name);
                if let (Some(reading), Ok(mut all)) = (reading, all.lock()) {
                    all.push(reading);
                }
                std::thread::sleep(Duration::from_millis(800));
            }
        });
    }
    let before = *since;
    *since += time.delta_secs();
    if before >= RUN_UP {
        *frames += 1;
    }
    if *since < LONG {
        return;
    }
    let fps = *frames as f32 / (*since - RUN_UP);
    *age = (0., 0);
    let all = readings.lock().map(|mut r| std::mem::take(&mut *r));
    let reading = Reading::together(all.unwrap_or_default());
    let words = verdict(&card.name, reading.as_ref(), fps);
    info!("check: {fps:.0} fps, {reading:?}\n{words}");
    *winit = WinitSettings::game();
    check.running = false;
    check.words = words;
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Check>().add_systems(Update, run);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weak() -> Reading {
        Reading::parse(WEAK).unwrap()
    }

    #[test]
    fn the_answer_of_the_driver_is_understood() {
        let r = Reading::parse(
            "NVIDIA GeForce RTX 4060, 2760, 3105, 91, [N/A], 115.00, 61, 0x0000000000000000",
        )
        .unwrap();
        assert_eq!((r.clock, r.most, r.busy), (2760., 3105., 91.));
        assert_eq!((r.watts, r.allowed, r.held), (None, Some(115.), 0));
        assert_eq!(weak().held, 4);
        assert_eq!(
            Reading::parse("Field \"x\" is not a valid field to query."),
            None
        );
    }

    #[test]
    fn whoever_is_slow_is_named() {
        let says = |r: &Reading, fps: f32| verdict(&r.name, Some(r), fps);
        let liar = says(&weak(), 25.);
        assert!(
            liar.starts_with(
                "RTX 3050: 210 МГц из 2100, загрузка 97 %, 255 Вт, 48 °C, 25 кадров/с."
            )
        );
        assert!(
            liar.contains("Дело в видеокарте") && liar.contains("Датчик"),
            "{liar}"
        );

        let hungry = Reading {
            watts: Some(12.),
            ..weak()
        };
        assert!(says(&hungry, 25.).contains("зарядку"));
        let hot = Reading {
            held: 0x40,
            ..hungry.clone()
        };
        assert!(says(&hot, 25.).contains("перегрелась"));

        let healthy = Reading {
            clock: 1700.,
            held: 0,
            watts: Some(60.),
            ..weak()
        };
        assert!(says(&healthy, 25.).contains("Дело в игре"));
        assert!(says(&healthy, 140.).contains("Всё хорошо"));
        let bored = Reading {
            busy: 40.,
            ..healthy
        };
        assert!(says(&bored, 25.).contains("процессор"));
        // a card that has nothing to do is slow on purpose
        let asleep = Reading {
            busy: 20.,
            ..weak()
        };
        assert!(!says(&asleep, 144.).contains("Дело в видеокарте"));
        assert!(
            verdict("Intel(R) Iris(R) Xe Graphics", None, 31.).starts_with("Intel Iris Xe: 31")
        );
    }
}
