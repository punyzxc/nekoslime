//! What the game remembers between launches. Progress and machine settings are separate files:
//! the first one can move to another computer, the second one should not.
mod disk;
mod profile;
mod settings;
mod writer;

pub use disk::{Document, Folder, Loaded, Notice, SaveError};
pub use profile::{
    CatProfile, LevelProgress, NAME_LENGTH, Profile, SavedCat, SavedGame, fits_a_name,
};
pub use settings::{
    Api, Audio, Measures, Msaa, PaperTone, Quality, ScreenMode, Settings, Shadows, TimeOfDay, Video,
};
pub use writer::Writer;
