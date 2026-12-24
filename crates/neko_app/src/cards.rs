//! Which video card draws the game, and in which language the game talks to it. A laptop often has two: a strong one, and a small one inside the processor.
//! By itself the game takes the strong one and Vulkan. The player may choose otherwise, and it works from the next start on.
use crate::{
    look,
    start::{Store, say},
};
use bevy::{
    prelude::*,
    render::{
        RenderApp, RenderPlugin, RenderStartup,
        renderer::{RenderAdapterInfo, RenderInstance},
        settings::{Backends, Dx12Compiler, MemoryHints, WgpuFeatures, WgpuSettings},
    },
    tasks::block_on,
};
use neko_storage::{Api, Measures, Settings, Video};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

/// The cards of this computer, with the names their drivers give them.
#[derive(Resource, Clone, Default)]
pub struct Cards(Arc<OnceLock<Vec<String>>>);

impl Cards {
    /// Empty while nobody has looked yet.
    pub fn names(&self) -> &[String] {
        self.0.get().map_or(&[], Vec::as_slice)
    }
}

/// The "card" of this maker is the processor in disguise, a picture from it takes seconds.
const MICROSOFT: u32 = 0x1414;

/// Without a driver Windows offers the processor instead of the card, and the first picture would never come.
pub fn nobody_draws(now: Res<RenderAdapterInfo>) {
    if now.vendor == MICROSOFT && look::num("warp", 0.) == 0. {
        // nobody has chosen this card, so nothing is given up next time
        settle();
        say(
            "Windows не видит видеокарту: похоже, не установлен её драйвер. Без него игра не сможет ничего нарисовать.\n\nПоставь драйвер с сайта NVIDIA, AMD или Intel и открой игру снова.",
        );
        std::process::exit(1);
    }
}

/// Lies next to the saves from the start until the first picture, when the player has chosen how to draw.
/// Whoever finds it at the next start knows that the game never came to life that way.
const MARK: &str = "card.trial";
static TRIAL: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Gives up the player's choice if the game has not come to life with it the last time. True if that is so.
pub fn give_up(settings: &mut Settings, store: &Store) -> bool {
    let Some(folder) = &store.folder else {
        return false;
    };
    let mark = folder.path().join(MARK);
    let failed = fs::remove_file(&mark).is_ok();
    let usual = (None, Api::default());
    let video = &mut settings.video;
    if (video.card.clone(), video.api) == usual {
        return false;
    }
    if failed {
        (video.card, video.api) = usual;
        store.save(settings);
        return true;
    }
    if fs::write(&mark, "").is_ok()
        && let Ok(mut trial) = TRIAL.lock()
    {
        *trial = Some(mark);
    }
    false
}

/// The picture is there, or the player has left before it: the choice is not to blame for anything.
pub fn settle() {
    if let Ok(mut trial) = TRIAL.lock()
        && let Some(mark) = trial.take()
    {
        let _ = fs::remove_file(mark);
    }
}

/// The game is still coming to life the way the player has chosen.
pub fn on_trial() -> bool {
    TRIAL.lock().is_ok_and(|trial| trial.is_some())
}

/// The engine looks for the card by its name. If it is gone, the strongest one draws again.
pub fn renderer(video: &Video) -> RenderPlugin {
    const COUNTS: WgpuFeatures = WgpuFeatures::PIPELINE_STATISTICS_QUERY;
    const TIME: WgpuFeatures = WgpuFeatures::TIMESTAMP_QUERY
        .union(WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS)
        .union(WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES);
    let mut how = WgpuSettings {
        adapter_name: video.card.clone(),
        disabled_features: Some(match video.measures {
            Measures::Nothing => TIME | COUNTS,
            Measures::Time => COUNTS,
            Measures::Everything => WgpuFeatures::empty(),
        }),
        memory_hints: if video.save_memory {
            MemoryHints::MemoryUsage
        } else {
            MemoryHints::Performance
        },
        ..default()
    };
    if video.api == Api::DirectX {
        how.backends = Some(Backends::DX12);
    }
    // the compiler that comes with Windows thinks about the jelly for minutes, this one is ready in seconds
    if let Some(compiler) = std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name("dxcompiler.dll"))
        .filter(|file| file.is_file())
    {
        how.dx12_shader_compiler = Dx12Compiler::DynamicDxc {
            dxc_path: compiler.to_string_lossy().into_owned(),
        };
    }
    RenderPlugin {
        render_creation: how.into(),
        ..default()
    }
}

/// Without everything that is the same on every card and only makes the button longer.
pub fn short(name: &str) -> String {
    const EXTRA: [&str; 7] = [
        "(R)",
        "(TM)",
        "NVIDIA ",
        "GeForce ",
        " Laptop GPU",
        " with Max-Q Design",
        " Graphics",
    ];
    let bare = EXTRA
        .iter()
        .fold(name.to_owned(), |name, extra| name.replace(extra, ""));
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Asking all drivers takes a while, so it happens aside and only once.
fn look_around(instance: Res<RenderInstance>, now: Res<RenderAdapterInfo>, cards: Res<Cards>) {
    let (instance, now, cards) = (instance.clone(), now.name.clone(), cards.clone());
    std::thread::spawn(move || {
        let mut names = vec![now];
        for card in block_on(instance.enumerate_adapters(Backends::PRIMARY)) {
            let card = card.get_info();
            debug!("{} by {:?}", card.name, card.backend);
            let real = card.vendor != MICROSOFT || look::num("warp", 0.) > 0.;
            if real && !names.contains(&card.name) {
                names.push(card.name);
            }
        }
        // the same order whichever of them draws now
        names.sort_unstable();
        info!("video cards: {}", names.join(", "));
        let _ = cards.0.set(names);
    });
}

pub fn plugin(app: &mut App) {
    let cards = Cards::default();
    app.sub_app_mut(RenderApp)
        .insert_resource(cards.clone())
        .add_systems(RenderStartup, look_around);
    app.insert_resource(cards);
}

#[cfg(test)]
mod tests {
    use super::{give_up, on_trial, settle, short};
    use crate::start::{Opened, Options, Store};
    use neko_storage::{Api, Settings};

    /// One start of the game with these saves. True if the choice had to be given up.
    fn start(store: &Store, settings: &mut Settings, comes_to_life: bool) -> bool {
        let gave_up = give_up(settings, store);
        if comes_to_life {
            settle();
        }
        gave_up
    }

    #[test]
    fn a_card_that_shows_nothing_is_tried_only_once() {
        let dir = std::env::temp_dir().join(format!("neko-cards-{}", std::process::id()));
        let options = Options {
            data: Some(dir.clone()),
            ..Options::default()
        };
        let Opened::Ready(store) = Store::open(&options) else {
            panic!("the folder is taken");
        };
        let mut settings = Settings::default();
        assert!(!start(&store, &mut settings, false), "nothing was chosen");
        assert!(!start(&store, &mut settings, true));

        settings.video.api = Api::DirectX;
        assert!(!start(&store, &mut settings, true));
        assert!(!start(&store, &mut settings, true), "it works, so it stays");
        assert_eq!(settings.video.api, Api::DirectX);

        settings.video.card = Some("A card from a museum".into());
        assert!(!start(&store, &mut settings, false));
        assert!(on_trial());
        assert!(start(&store, &mut settings, true));
        assert_eq!(settings, Settings::default());
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_fit_on_buttons() {
        for (long, name) in [
            ("NVIDIA GeForce RTX 3050 Laptop GPU", "RTX 3050"),
            ("NVIDIA GeForce GTX 1650 with Max-Q Design", "GTX 1650"),
            ("Intel(R) Iris(R) Xe Graphics", "Intel Iris Xe"),
            ("Intel(R) UHD Graphics 770", "Intel UHD 770"),
            ("AMD Radeon(TM) Graphics", "AMD Radeon"),
            ("AMD Radeon RX 6600M", "AMD Radeon RX 6600M"),
        ] {
            assert_eq!(short(long), name);
        }
    }
}
