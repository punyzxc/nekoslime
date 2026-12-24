//! New versions. After the start the game quietly asks GitHub, takes the new version aside and puts it on when the player leaves.
//! Nothing ever interrupts the game, and without the internet nothing happens at all.
//!
//! Only a game that was set up by the installer can do it: a folder out of the archive stays as it is.
use crate::{Screen, settings::Prefs, start::Options, ui::toast::Toast};
use bevy::prelude::*;
use std::{
    ffi::OsString,
    fs::File,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use velopack::{UpdateCheck, UpdateManager, VelopackApp, VelopackAsset, sources::AutoSource};

/// Where new versions are published.
const HOME: &str = "https://github.com/punyzxc/nekoslime";

/// The new version, taken and checked, waits for the end of the game.
static READY: OnceLock<(UpdateManager, VelopackAsset)> = OnceLock::new();
/// The player wants new versions.
static WANTED: AtomicBool = AtomicBool::new(false);
/// This start came right after a new version was put on.
static FRESH: AtomicBool = AtomicBool::new(false);

/// The very first thing in the program: the installer calls it with orders of its own, and then no window opens.
pub fn hello() {
    VelopackApp::build()
        // a second copy of the game must not close the first one to update it
        .set_auto_apply_on_startup(false)
        .on_restarted(|_| FRESH.store(true, Ordering::Relaxed))
        .run();
}

/// Right after a game the new version is still being put on, and that stops whatever runs out of this folder.
/// So the game does nothing until it is over: if it is stopped here, it leaves no traces and simply opens the next time.
pub fn let_it_finish() {
    let Some(lock) = std::env::current_exe().ok().and_then(|exe| {
        let folder = exe.parent()?.parent()?;
        Some(folder.join("packages/.velopack_lock"))
    }) else {
        return;
    };
    // whoever puts it on keeps this file for himself
    let busy = || lock.exists() && File::open(&lock).is_err();
    let since = Instant::now();
    while busy() && since.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The last game ended before it could put the new version on, for example with the computer. Does not come back if it works.
pub fn catch_up(wanted: bool, options: &Options) {
    if !wanted || !may_look(options) || FRESH.load(Ordering::Relaxed) {
        return;
    }
    let Ok(manager) = manager(options.updates.as_deref()) else {
        return;
    };
    if let Some(asset) = manager.get_update_pending_restart()
        && let Err(e) =
            manager.apply_updates_and_restart_with_args(&asset, std::env::args_os().skip(1))
    {
        eprintln!("the new version stays aside: {e}");
    }
}

fn manager(from: Option<&str>) -> Result<UpdateManager, velopack::Error> {
    UpdateManager::new(AutoSource::new(from.unwrap_or(HOME)), None, None)
}

/// A test looks for new versions only where it is told to.
fn may_look(options: &Options) -> bool {
    let test = options.play.is_some() || options.data.is_some();
    !test || options.updates.is_some()
}

/// Looks for a new version and takes it. Nothing if there is none.
fn take(from: Option<&str>) -> Result<Option<(UpdateManager, VelopackAsset)>, velopack::Error> {
    let manager = manager(from)?;
    let UpdateCheck::UpdateAvailable(news) = manager.check_for_updates()? else {
        return Ok(None);
    };
    manager.download_updates(&news, None)?;
    let asset = news.TargetFullRelease.clone();
    Ok(Some((manager, asset)))
}

/// The version that waits for the end of the game.
pub fn ready() -> Option<&'static str> {
    READY.get().map(|(_, asset)| asset.Version.as_str())
}

/// Asks once in a game, on its own thread, and tells when the new version is here.
pub fn look_around(
    screen: Res<State<Screen>>,
    options: Res<Options>,
    prefs: Res<Prefs>,
    mut toasts: MessageWriter<Toast>,
    mut asked: Local<bool>,
    mut told: Local<bool>,
) {
    let wanted = !prefs.stay_as_is;
    WANTED.store(wanted, Ordering::Relaxed);
    if *screen.get() == Screen::Loading {
        return;
    }
    if wanted && !*asked && may_look(&options) {
        *asked = true;
        let from = options.updates.clone();
        std::thread::spawn(move || match take(from.as_deref()) {
            Ok(Some(new)) => {
                info!("version {} is here", new.1.Version);
                let _ = READY.set(new);
            }
            Ok(None) => info!("this is the newest version"),
            Err(e) => info!("no news about versions: {e}"),
        });
    }
    if wanted
        && !*told
        && let Some(version) = ready()
    {
        *told = true;
        toasts.write(Toast::new(format!(
            "Скачалась версия {version}. Поставится сама, когда закроешь игру"
        )));
    }
}

/// The game is over: the new version takes its place while nobody looks.
/// With `again` it opens the game with these arguments after that. True if there is a new version.
pub fn put_on(again: Option<&[OsString]>) -> bool {
    let Some((manager, asset)) = READY.get().filter(|_| WANTED.load(Ordering::Relaxed)) else {
        return false;
    };
    let args = again.unwrap_or_default();
    manager
        .wait_exit_then_apply_updates(asset, true, again.is_some(), args)
        .inspect_err(|e| eprintln!("the new version stays aside: {e}"))
        .is_ok()
}
