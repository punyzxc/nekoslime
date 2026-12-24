//! When the video card gives up. A laptop may take its card away for a moment: after sleep, with a new driver,
//! or while it changes from one card to the other. The game comes back by itself then. If that cannot help, it says why it closes.
use crate::{start::say, update};
use bevy::{
    prelude::*,
    render::error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy},
};
use std::{
    ffi::OsString,
    panic::{AssertUnwindSafe, PanicHookInfo, catch_unwind},
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// The first thing that went wrong; everything after it is only an echo.
static WRONG: Mutex<Option<ErrorType>> = Mutex::new(None);
/// What the robot has to do after the game has come back.
static REST: Mutex<Option<String>> = Mutex::new(None);

/// The game is on its way, and whatever happens now comes back to `run`.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// A game that has just come back and loses the card again would do so for ever.
const TOO_SOON: Duration = Duration::from_secs(60);

/// Plays until the end. A crash is an end like any other.
pub fn run(app: &mut App) -> AppExit {
    RUNNING.store(true, Ordering::Relaxed);
    let end = catch_unwind(AssertUnwindSafe(|| app.run()));
    RUNNING.store(false, Ordering::Relaxed);
    end.unwrap_or(AppExit::error())
}

/// The engine often falls over a card that is gone before it can report it. True if that is what has happened
/// and `come_back` is going to take care of it.
pub fn is_it_the_card(crash: &PanicHookInfo) -> bool {
    let place = crash.location().map_or("", |l| l.file());
    let card = ["wgpu", "bevy_render"].iter().any(|c| place.contains(c));
    let ours = card && RUNNING.load(Ordering::Relaxed);
    if ours && let Ok(mut wrong) = WRONG.lock() {
        wrong.get_or_insert(ErrorType::DeviceLost);
    }
    ours
}

fn stop(error: &RenderError, main_world: &mut World, _: &mut World) -> RenderErrorPolicy {
    if let Ok(mut wrong) = WRONG.lock() {
        wrong.get_or_insert(error.ty);
    }
    main_world.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

pub fn plugin(app: &mut App) {
    app.insert_resource(RenderErrorHandler(stop));
}

/// The robot takes the card away.
pub fn robot_goes_on_with(rest: &str) {
    if let Ok(mut all) = REST.lock() {
        *all = Some(rest.to_owned());
    }
}

/// The same way to start, only that the game knows it has come back.
fn arguments() -> Vec<OsString> {
    let mut all: Vec<_> = std::env::args_os()
        .skip(1)
        .filter(|a| a != "--again")
        .collect();
    let rest = REST.lock().ok().and_then(|mut r| r.take());
    if let (Some(rest), Some(play)) = (rest, all.iter().position(|a| a == "--play")) {
        all[play + 1] = rest.into();
    }
    all.push("--again".into());
    all
}

/// The game has ended with an error. True if it opens again by itself.
/// `again`: it had already come back once, `age` is how long ago.
pub fn come_back(again: bool, age: Duration) -> bool {
    let wrong = WRONG.lock().ok().and_then(|mut w| w.take());
    if matches!(wrong, Some(ErrorType::DeviceLost)) && (!again || age > TOO_SOON) {
        let args = arguments();
        let game = std::env::current_exe();
        if update::put_on(Some(&args))
            || game.is_ok_and(|game| Command::new(game).args(&args).spawn().is_ok())
        {
            return true;
        }
    }
    update::put_on(None);
    let why = match wrong {
        // a crash has told about itself already, and a robot knows what went wrong
        None => return false,
        Some(ErrorType::DeviceLost) => {
            "Видеокарта пропадает раз за разом. Поможет перезагрузить компьютер или обновить драйвер видеокарты."
        }
        Some(ErrorType::OutOfMemory) => {
            "Видеокарте не хватило памяти. Закрой другие игры и программы, а в настройках выбери качество пониже."
        }
        Some(_) => {
            "Видеокарта не смогла нарисовать картинку. Поможет обновить её драйвер или выбрать в настройках другую графику."
        }
    };
    say(&format!(
        "Игре пришлось закрыться. Котики и твои ходы сохранены.\n\n{why}"
    ));
    false
}
