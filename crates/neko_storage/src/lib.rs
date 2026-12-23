//! What the game remembers between launches. Progress and machine settings are separate files:
//! the first one can move to another computer, the second one should not.
mod disk;
mod profile;
mod settings;
mod writer;

pub use disk::{Document, Folder, Loaded, Notice, SaveError};
pub use profile::{LevelProgress, Profile, SavedCat, SavedGame};
pub use settings::{
    Audio, GlassTone, Msaa, Quality, ScreenMode, Settings, Shadows, TimeOfDay, Video,
};
pub use writer::Writer;
