//! Everything that happens before the window opens: options, folders, the log, and messages when something is wrong.
use bevy::{
    log::{
        BoxedLayer,
        tracing_subscriber::{self, Layer},
    },
    prelude::*,
};
use neko_storage::{Document, Folder, Loaded, Writer};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

/// Options for tests and measurements; a player never needs them.
#[derive(Resource, Clone, Default, Debug)]
pub struct Options {
    /// Keep saves and the log here instead of the user's folder.
    pub data: Option<PathBuf>,
    /// Where pictures of the screen go.
    pub shots: Option<PathBuf>,
    /// Commands of the robot player, separated by `;`.
    pub play: Option<String>,
    /// The robot works where nobody sees it and leaves the keyboard to whoever sits at the computer.
    /// Only the speed is measured in front: a window behind others gets less of the card.
    pub quiet: bool,
    /// Size of the window in pixels.
    pub size: Option<UVec2>,
    /// The game has opened itself after the video card was gone for a moment.
    pub again: bool,
    /// Skip the menu.
    pub straight: bool,
    /// New versions come from this folder or address and not from the usual place.
    pub updates: Option<String>,
    /// Measure the speed in both views, write a report next to the saves and leave.
    pub benchmark: bool,
}

impl Options {
    pub fn read(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut o = Self::default();
        let mut args = args;
        while let Some(a) = args.next() {
            let mut value = || args.next().ok_or(format!("после {a} нужно значение"));
            match a.as_str() {
                "--data" => o.data = Some(value()?.into()),
                "--shots" => o.shots = Some(value()?.into()),
                "--play" => o.play = Some(value()?),
                "--updates" => o.updates = Some(value()?),
                "--straight" => o.straight = true,
                "--again" => o.again = true,
                "--benchmark" => {
                    o.benchmark = true;
                    o.play = Some(crate::probe::BENCHMARK.into());
                }
                "--size" => {
                    let v = value()?;
                    let (w, h) = v.split_once('x').ok_or("размер пишется так: 1920x1080")?;
                    let n = |s: &str| s.parse::<u32>().map_err(|e| format!("{s}: {e}"));
                    o.size = Some(UVec2::new(n(w)?, n(h)?));
                }
                _ => return Err(format!("неизвестный параметр {a}")),
            }
        }
        o.quiet = o.play.as_ref().is_some_and(|p| !p.contains("bench"));
        Ok(o)
    }
}

/// Saves of the player. Without a folder the game still works, it only forgets everything at the end.
#[derive(Resource)]
pub struct Store {
    pub folder: Option<Folder>,
    writer: Option<Mutex<Writer>>,
    /// Keeps the second copy of the game from opening the same saves.
    _lock: Option<File>,
}

pub enum Opened {
    Ready(Store),
    AlreadyRunning,
}

impl Store {
    pub fn open(options: &Options) -> Opened {
        let folder = match &options.data {
            Some(dir) => Some(Folder::at(dir)),
            None => Folder::standard(),
        };
        let lock = folder.as_ref().map(Folder::lock);
        match lock {
            Some(Ok(None)) => Opened::AlreadyRunning,
            Some(Ok(lock)) => Opened::Ready(Self {
                writer: folder.clone().map(|f| Mutex::new(Writer::new(f))),
                folder,
                _lock: lock,
            }),
            _ => Opened::Ready(Self {
                folder: None,
                writer: None,
                _lock: None,
            }),
        }
    }

    /// Nothing of this kind has been saved here before.
    pub fn is_new<T: Document>(&self) -> bool {
        let folder = self.folder.as_ref();
        folder.is_some_and(|f| !f.path().join(T::FILE).exists())
    }

    pub fn load<T: Document>(&self) -> Loaded<T> {
        match &self.folder {
            Some(f) => f.load(),
            None => Loaded {
                value: T::default(),
                notice: None,
            },
        }
    }

    /// From now on nothing is written: a measurement must not change the player's settings.
    pub fn close(&mut self) {
        self.writer = None;
    }

    pub fn save<T: Document>(&self, value: &T) {
        if let Some(Ok(w)) = self.writer.as_ref().map(Mutex::lock) {
            w.save(value);
        }
    }

    pub fn error(&self) -> Option<String> {
        self.writer.as_ref()?.lock().ok()?.error()
    }
}

/// The folder with pictures, shaders and levels: next to the program, or up the tree while developing.
pub fn assets() -> Option<PathBuf> {
    let has = |dir: &Path| {
        let assets = dir.join("assets");
        assets.join("content/cats.json").is_file().then_some(assets)
    };
    let exe = std::env::current_exe().ok()?;
    let here = exe.parent().and_then(has);
    if here.is_some() || !cfg!(debug_assertions) {
        return here.or_else(|| std::env::var_os("NEKO_ASSETS").map(PathBuf::from));
    }
    std::env::current_dir().ok()?.ancestors().find_map(has)
}

static LOG: OnceLock<PathBuf> = OnceLock::new();

/// Starts the log file anew and remembers it for the logger and for messages about crashes.
pub fn open_log(folder: Option<&Folder>) {
    if let Some(folder) = folder {
        let _ = LOG.set(folder.path().join("game.log"));
    }
    std::panic::set_hook(Box::new(|info| {
        let text = info.to_string();
        error!("{text}");
        if crate::trouble::is_it_the_card(info) {
            return;
        }
        let log = LOG.get().map_or(String::new(), |p| {
            format!("\n\nПодробности записаны в файл:\n{}", p.display())
        });
        let card = if crate::cards::on_trial() {
            "\n\nНаверное, не подошла выбранная видеокарта. Открой игру ещё раз: всё будет рисоваться как раньше."
        } else {
            ""
        };
        // only the first crash is worth a window, the rest are its echo
        static SHOWN: OnceLock<()> = OnceLock::new();
        if SHOWN.set(()).is_ok() {
            say(&format!(
                "Игра неожиданно остановилась. Котики и твои ходы сохранены.{card}{log}"
            ));
        }
    }));
}

pub fn log_layer(_: &mut App) -> Option<BoxedLayer> {
    let file = File::create(LOG.get()?).ok()?;
    let layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(Mutex::new(file));
    Some(layer.boxed())
}

/// A message in its own window. Robots do not press buttons, so for them it goes to the output only.
pub fn say(text: &str) {
    eprintln!("{text}");
    if std::env::args().any(|a| a == "--play" || a == "--benchmark") {
        return;
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("NekoSlime")
        .set_description(text)
        .show();
}
