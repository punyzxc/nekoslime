use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fmt,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// Nothing the game writes comes near this size, so a bigger file is not ours.
const LIMIT: u64 = 1 << 20;

/// Something kept in its own file.
pub trait Document: Serialize + DeserializeOwned + Default {
    const FILE: &'static str;
    const SCHEMA: u32;
    /// Step `i` turns schema `i + 1` into `i + 2`.
    const UPGRADES: &'static [fn(Value) -> Value];
    /// Brings every value into its legal range.
    fn tidy(&mut self) {}
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    schema: u32,
    app: String,
    data: Value,
}

/// Something the player should know after loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The file was damaged, the previous copy is used.
    FromBackup,
    /// Both the file and its copy were damaged; the broken file is kept aside.
    StartedOver,
    /// Written by a newer game. It is left untouched and nothing will be saved over it.
    TooNew,
    /// The file exists but cannot be read now. It is left untouched as well.
    Unreadable,
}

#[derive(Debug)]
pub struct Loaded<T> {
    pub value: T,
    pub notice: Option<Notice>,
}

impl<T> Loaded<T> {
    /// False when the file on disk must not be replaced.
    pub fn may_save(&self) -> bool {
        !matches!(self.notice, Some(Notice::TooNew | Notice::Unreadable))
    }
}

#[derive(Debug)]
pub enum SaveError {
    Io(io::Error),
    Format(serde_json::Error),
    /// The file on disk was written by a newer game or cannot be read, so it was left alone.
    Protected,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Format(e) => write!(f, "{e}"),
            Self::Protected => f.write_str("the file on disk must not be replaced"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

enum Bad {
    Missing,
    Broken,
    TooNew,
    Unreadable,
}

/// The folder with saves. Every file has a `.bak` neighbour: the last good version before the current one.
#[derive(Clone, Debug)]
pub struct Folder {
    dir: PathBuf,
}

impl Folder {
    /// `NekoSlime` in the local application data of the current user.
    pub fn standard() -> Option<Self> {
        Some(Self::at(dirs::data_local_dir()?.join("NekoSlime")))
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// Only the first running game gets the lock; it holds while the file is open.
    pub fn lock(&self) -> io::Result<Option<File>> {
        fs::create_dir_all(&self.dir)?;
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("game.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(e)) => Err(e),
        }
    }

    pub fn load<T: Document>(&self) -> Loaded<T> {
        let main = self.dir.join(T::FILE);
        let (value, notice) = match read(&main) {
            Ok(v) => (v, None),
            Err(Bad::TooNew) => (T::default(), Some(Notice::TooNew)),
            Err(Bad::Unreadable) => (T::default(), Some(Notice::Unreadable)),
            Err(bad @ (Bad::Missing | Bad::Broken)) => {
                let broken = matches!(bad, Bad::Broken);
                if broken {
                    let _ = fs::copy(&main, side(&main, "broken"));
                }
                match read(&side(&main, "bak")) {
                    Ok(v) => (v, Some(Notice::FromBackup)),
                    Err(_) if broken => (T::default(), Some(Notice::StartedOver)),
                    Err(_) => (T::default(), None),
                }
            }
        };
        Loaded { value, notice }
    }

    /// The old file stays whole until the new one is completely on disk.
    /// A file this game may not touch (written by a newer version, or unreadable now) is refused.
    pub fn save<T: Document>(&self, value: &T) -> Result<(), SaveError> {
        self.write(T::FILE, &encode(value)?, state::<T>)
    }

    pub(crate) fn write(
        &self,
        file: &str,
        bytes: &[u8],
        state: fn(&Path) -> State,
    ) -> Result<(), SaveError> {
        fs::create_dir_all(&self.dir)?;
        let main = self.dir.join(file);
        match state(&main) {
            State::Good => replace(&side(&main, "bak"), &fs::read(&main)?)?,
            State::Useless => {}
            State::Protected => return Err(SaveError::Protected),
        }
        Ok(replace(&main, bytes)?)
    }
}

/// What to do with the file that is about to be replaced.
#[derive(Clone, Copy)]
pub(crate) enum State {
    /// Keep it as the backup.
    Good,
    /// Missing or damaged: nothing to keep.
    Useless,
    /// Must stay as it is.
    Protected,
}

pub(crate) fn state<T: Document>(path: &Path) -> State {
    match read::<T>(path) {
        Ok(_) => State::Good,
        Err(Bad::Missing | Bad::Broken) => State::Useless,
        Err(Bad::TooNew | Bad::Unreadable) => State::Protected,
    }
}

pub(crate) fn encode<T: Document>(value: &T) -> Result<Vec<u8>, SaveError> {
    let data = serde_json::to_value(value).map_err(SaveError::Format)?;
    let envelope = Envelope {
        schema: T::SCHEMA,
        app: env!("CARGO_PKG_VERSION").into(),
        data,
    };
    serde_json::to_vec_pretty(&envelope).map_err(SaveError::Format)
}

fn side(main: &Path, kind: &str) -> PathBuf {
    main.with_extension(format!("{kind}.json"))
}

/// Same folder, flushed, then swapped in by one rename.
fn replace(to: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = side(to, "tmp");
    let result = (|| {
        let mut f = File::create(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, to)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn read<T: Document>(path: &Path) -> Result<T, Bad> {
    let file = File::open(path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Bad::Missing,
        _ => Bad::Unreadable,
    })?;
    let mut text = vec![];
    file.take(LIMIT + 1)
        .read_to_end(&mut text)
        .map_err(|_| Bad::Unreadable)?;
    if text.len() as u64 > LIMIT {
        return Err(Bad::Broken);
    }
    decode(&text)
}

fn decode<T: Document>(text: &[u8]) -> Result<T, Bad> {
    let e: Envelope = serde_json::from_slice(text).map_err(|_| Bad::Broken)?;
    if e.schema > T::SCHEMA {
        return Err(Bad::TooNew);
    }
    let from = usize::try_from(e.schema).map_err(|_| Bad::Broken)?;
    let steps = T::UPGRADES
        .get(from.checked_sub(1).ok_or(Bad::Broken)?..)
        .ok_or(Bad::Broken)?;
    let data = steps.iter().fold(e.data, |v, up| up(v));
    let mut value: T = serde_json::from_value(data).map_err(|_| Bad::Broken)?;
    value.tidy();
    Ok(value)
}
