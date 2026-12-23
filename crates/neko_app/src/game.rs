//! The puzzle being played: what the player asks for becomes a command, and the cats go where the rules say.
use crate::{
    Panel, Screen,
    atlas::Atlas,
    cats::{CLOTH, Cats},
    settings::Prefs,
    sound::Sound,
    stage::Travel,
    start::Store,
    ui::toast::Toast,
};
use bevy::prelude::*;
use neko_content::Content;
use neko_core::{Command, Hint, Placement, Session, Turn};
use neko_storage::{LevelProgress, Profile, SavedGame};
use std::collections::VecDeque;

/// Everything a key or a button can ask for.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Goes on with the game, or opens the next level when this one is finished.
    Play,
    /// Opens a level by its number.
    Level(u8),
    Turn,
    Undo,
    Redo,
    Hint,
    TopView,
    /// Day becomes night and the other way round.
    Daytime,
    Restart,
    Pause,
    Settings,
    /// One step back: closes a panel, or opens the pause.
    Back,
    Home,
    /// Goes to the islands.
    Map,
    /// On the map: flies to an island.
    Fly(u8),
    /// On the map: up to where all islands are seen.
    World,
    /// On the map: chooses a stone of the way.
    Stop(u8),
    /// On the map: the next stone or island, or the one before.
    Step(i8),
    /// Goes to the collection of cats.
    Cats,
    /// The chosen cat gets a name.
    Rename,
    /// The chosen cat moves to the first screen.
    Favourite,
    Quit,
}

#[derive(Resource, Deref)]
pub struct Library(pub Content);

#[derive(Resource)]
pub struct Game {
    pub level: usize,
    pub session: Session,
    pub profile: Profile,
    /// Hints taken in this game.
    pub hints: u8,
    /// In which orientations every cat may wait on the table.
    table_turns: Vec<[bool; 4]>,
    /// The cat between the player's fingers.
    pub held: Option<usize>,
    /// The cat touched last: keys and buttons speak about it.
    pub chosen: Option<usize>,
    /// The box is full and everybody has settled.
    pub happy: bool,
    /// Cats met for the first time in the game just finished.
    pub newcomers: Vec<usize>,
    party: Option<Party>,
}

/// The little celebration after the last cat lies down.
struct Party {
    age: f32,
    calm: f32,
    jumps: VecDeque<usize>,
}

const JUMP_EVERY: f32 = 0.13;
const PANEL_AFTER: f32 = 1.5;
/// Cats that move together start one after another.
const STAGGER: f32 = 0.07;

impl Game {
    /// The level left unfinished, or the first one still waiting.
    pub fn open(content: &Content, profile: Profile) -> Self {
        let saved = profile
            .game
            .as_ref()
            .and_then(|g| content.levels.iter().position(|l| l.id == g.level));
        let mut game = Self {
            level: 0,
            session: Session::new(content.levels[0].puzzle.clone()),
            profile,
            hints: 0,
            table_turns: vec![],
            held: None,
            chosen: None,
            happy: false,
            newcomers: vec![],
            party: None,
        };
        game.enter(content, saved.unwrap_or(0));
        if !game.started() {
            game.enter(content, game.next(content));
        }
        game
    }

    /// Opens a level, as it was left if it was not finished.
    pub fn enter(&mut self, content: &Content, level: usize) {
        let def = &content.levels[level];
        let saved = self.profile.game.as_ref().and_then(|g| {
            let layout = g.layout(def, &content.cats)?;
            let session = Session::restore(def.puzzle.clone(), layout).ok()?;
            (!session.is_solved()).then_some((session, g.hints))
        });
        (self.session, self.hints) = saved.unwrap_or_else(|| (Session::new(def.puzzle.clone()), 0));
        self.level = level;
        self.table_turns = def.table_turns(content.things_of(&def.world));
        (self.held, self.chosen, self.happy, self.party) = (None, None, false, None);
        self.newcomers.clear();
    }

    /// What the player calls a cat of this level.
    pub fn name_of<'a>(&'a self, content: &'a Content, cat: usize) -> &'a str {
        let guest = &content.levels[self.level].guests[cat];
        self.profile.name_of(&content.cats[guest.cat])
    }

    pub fn progress(&self, content: &Content, level: usize) -> LevelProgress {
        let id = &content.levels[level].id;
        self.profile.levels.get(id).copied().unwrap_or_default()
    }

    /// Two levels are always waiting, so nobody gets stuck on a single one.
    pub fn is_open(&self, content: &Content, level: usize) -> bool {
        let solved = (0..content.levels.len())
            .filter(|l| self.progress(content, *l).solved)
            .count();
        level < solved + 2 || self.progress(content, level).solved
    }

    /// Where to go after this level: the nearest one that is not solved yet, or simply the next one.
    pub fn next(&self, content: &Content) -> usize {
        let n = content.levels.len();
        let waits = |l: &usize| !self.progress(content, *l).solved && self.is_open(content, *l);
        if waits(&self.level) {
            return self.level;
        }
        (self.level..n)
            .chain(0..self.level)
            .find(waits)
            .unwrap_or((self.level + 1) % n)
    }

    /// The level that «Играть» opens: the one going on, or the next after a finished one.
    pub fn upcoming(&self, content: &Content) -> usize {
        if self.session.is_solved() {
            self.next(content)
        } else {
            self.level
        }
    }

    /// What this game is worth if it is finished now: every hint costs a star, the last one always stays.
    pub fn stars(&self) -> u8 {
        3 - self.hints.min(2)
    }

    pub fn started(&self) -> bool {
        self.session.layout().iter().any(Option::is_some)
    }

    /// Where a cat belongs by the rules, and how it lies there. `turn` is what it would like to keep on the table.
    pub fn spot(&self, content: &Content, cat: usize, turn: u8) -> (Vec3, u8) {
        let level = &content.levels[self.level];
        match self.session.layout()[cat] {
            Some(p) => {
                let [x, z] = level.world(p.at);
                (Vec3::new(x, 0., z), p.turn.quarters())
            }
            None => {
                let guest = &level.guests[cat];
                let turn = if self.table_turns[cat][usize::from(turn)] {
                    turn
                } else {
                    guest.turn.quarters()
                };
                (Vec3::new(guest.wait[0], CLOTH, guest.wait[1]), turn)
            }
        }
    }

    pub fn spots(&self, content: &Content) -> Vec<(Vec3, u8)> {
        content.levels[self.level]
            .guests
            .iter()
            .enumerate()
            .map(|(i, g)| self.spot(content, i, g.turn.quarters()))
            .collect()
    }

    /// Sends a cat to its place by the rules.
    pub fn send(&self, content: &Content, cats: &mut Cats, cat: usize, turn: u8, delay: f32) {
        let (home, turn) = self.spot(content, cat, turn);
        cats.turn_to(cat, turn);
        cats.herd.send(cat, home, delay);
    }

    /// Carries out a command; every cat that lies differently now flies there. False when the rules refused.
    pub fn command(
        &mut self,
        content: &Content,
        cats: &mut Cats,
        store: &Store,
        command: Command,
    ) -> bool {
        let change = match self.session.apply(command) {
            Ok(change) => change,
            Err(refusal) => {
                debug!("{command:?}: {refusal}");
                return false;
            }
        };
        for (i, cat) in change.cats.iter().enumerate() {
            let turn = cats.turn_of(*cat);
            self.send(content, cats, *cat, turn, i as f32 * STAGGER);
        }
        if command == Command::Reset {
            self.hints = 0;
        }
        self.happy = false;
        self.newcomers.clear();
        self.party = change.solved.then(|| Party {
            age: 0.,
            calm: 0.,
            jumps: (0..cats.len()).collect(),
        });
        let level = &content.levels[self.level];
        self.profile.game = Some(SavedGame::new(
            level,
            &content.cats,
            self.session.layout(),
            self.hints,
        ));
        if change.solved {
            let stars = self.stars();
            let guests = level.guests.iter().map(|g| g.cat);
            self.newcomers = guests
                .filter(|c| !self.profile.knows(content, *c))
                .collect();
            let best = self.profile.levels.entry(level.id.clone()).or_default();
            (best.solved, best.stars) = (true, best.stars.max(stars));
        }
        store.save(&self.profile);
        true
    }

    /// Turns the cat where it lies: in the box only if there is room, on the table only if it does not lie on a neighbour.
    fn turn_in_place(
        &mut self,
        content: &Content,
        cats: &mut Cats,
        store: &Store,
        cat: usize,
    ) -> bool {
        let now = cats.turn_of(cat);
        let turns = (1..4).map(|q| (now + q) % 4);
        match self.session.layout()[cat] {
            None => {
                let Some(turn) = turns
                    .into_iter()
                    .find(|t| self.table_turns[cat][usize::from(*t)])
                else {
                    return false;
                };
                self.send(content, cats, cat, turn, 0.);
                true
            }
            Some(p) => {
                let level = &content.levels[self.level];
                let shape = &level.puzzle.shapes()[cat];
                let same_place = |to: &Placement| {
                    let mut a: Vec<_> = shape.footprint(p.at, p.turn).collect();
                    let mut b: Vec<_> = shape.footprint(to.at, to.turn).collect();
                    a.sort_unstable_by_key(|c| (c.x, c.y));
                    b.sort_unstable_by_key(|c| (c.x, c.y));
                    a == b
                };
                let to = turns
                    .map(|t| Placement {
                        at: p.at,
                        turn: Turn::new(t),
                    })
                    .find(|to| self.session.check(cat, *to).is_ok() && !same_place(to));
                to.is_some_and(|to| self.command(content, cats, store, Command::Place { cat, to }))
            }
        }
    }
}

/// Carries out what the player asked for while the game is on screen.
pub fn obey(
    mut acts: MessageReader<Act>,
    library: Res<Library>,
    store: Res<Store>,
    mut game: ResMut<Game>,
    mut cats: ResMut<Cats>,
    mut prefs: ResMut<Prefs>,
    mut sounds: MessageWriter<Sound>,
    mut toasts: MessageWriter<Toast>,
) {
    let content = &library.0;
    for act in acts.read() {
        // the hand is busy: only the turn makes sense, and the hand itself answers to it
        if game.held.is_some() && *act != Act::TopView {
            continue;
        }
        match act {
            Act::Turn => {
                let Some(cat) = game.chosen else {
                    toasts.write(Toast::new(
                        "Сначала тронь котика, которого хочешь повернуть",
                    ));
                    continue;
                };
                let single = cats.figure_of(cat).cells() == 1;
                if single || !game.turn_in_place(content, &mut cats, &store, cat) {
                    cats.herd.press(cat, 0);
                    sounds.write(Sound::Press);
                    if !single {
                        toasts.write(Toast::new("Здесь не повернуться, тесно"));
                    }
                } else {
                    sounds.write(Sound::Turn);
                }
            }
            Act::Undo | Act::Redo => {
                let command = if *act == Act::Undo {
                    Command::Undo
                } else {
                    Command::Redo
                };
                if game.command(content, &mut cats, &store, command) {
                    sounds.write(Sound::Lift);
                }
            }
            Act::Restart => {
                if game.command(content, &mut cats, &store, Command::Reset) {
                    sounds.write(Sound::Lift);
                }
            }
            Act::Hint => hint(
                content,
                &store,
                &mut game,
                &mut cats,
                &mut sounds,
                &mut toasts,
            ),
            Act::TopView => prefs.top_view = !prefs.top_view,
            _ => {}
        }
    }
}

fn hint(
    content: &Content,
    store: &Store,
    game: &mut Game,
    cats: &mut Cats,
    sounds: &mut MessageWriter<Sound>,
    toasts: &mut MessageWriter<Toast>,
) {
    let name = |cat: usize| game.name_of(content, cat);
    let (cat, command, text) = match game.session.hint() {
        None => return,
        Some(Hint::Put { cat, to }) => (
            cat,
            Command::Place { cat, to },
            format!("{}: место здесь", name(cat)),
        ),
        Some(Hint::TakeBack { cat }) => (
            cat,
            Command::Remove { cat },
            format!("{}: здесь остальным не хватит места", name(cat)),
        ),
    };
    game.hints = game.hints.saturating_add(1);
    if game.command(content, cats, store, command) {
        game.chosen = Some(cat);
        sounds.write(Sound::Hint);
        toasts.write(Toast::new(text));
    }
}

/// When the last cat has settled, everybody jumps for joy, and then the panel comes.
pub fn celebrate(
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut cats: ResMut<Cats>,
    mut sounds: MessageWriter<Sound>,
    mut panel: ResMut<NextState<Panel>>,
) {
    let Some(party) = &mut game.party else {
        return;
    };
    if (0..cats.len()).any(|i| cats.herd.busy(i)) {
        return;
    }
    // let the last landing calm down first
    party.calm += time.delta_secs();
    if party.calm < 0.45 {
        return;
    }
    let first = party.age == 0.;
    party.age += time.delta_secs();
    while party.age > JUMP_EVERY * (cats.len() - party.jumps.len()) as f32 {
        let Some(cat) = party.jumps.pop_front() else {
            break;
        };
        cats.herd.press(cat, 0);
        sounds.write(Sound::Hop { step: cat });
    }
    if party.age > PANEL_AFTER {
        game.party = None;
        panel.set(Panel::Win);
    }
    if first {
        game.happy = true;
        sounds.write(Sound::Win);
    }
}

/// Moves between the menu, the game and the panels.
pub fn navigate(
    mut acts: MessageReader<Act>,
    library: Res<Library>,
    game: Res<Game>,
    screen: Res<State<Screen>>,
    panel: Res<State<Panel>>,
    mut travel: ResMut<Travel>,
    mut atlas: ResMut<Atlas>,
    mut sounds: MessageWriter<Sound>,
    mut next_panel: ResMut<NextState<Panel>>,
    mut exit: MessageWriter<AppExit>,
) {
    let playing = *screen.get() == Screen::Play;
    for act in acts.read() {
        match act {
            Act::Play => {
                if game.session.is_solved() {
                    travel.level(game.next(&library));
                } else {
                    travel.go(Screen::Play);
                }
                next_panel.set(Panel::None);
            }
            Act::Level(level) if game.is_open(&library, usize::from(*level)) => {
                travel.level(usize::from(*level));
                next_panel.set(Panel::None);
            }
            Act::Restart if *panel.get() != Panel::None => next_panel.set(Panel::None),
            Act::Pause => next_panel.set(Panel::Pause),
            Act::Settings => next_panel.set(Panel::Settings),
            Act::Back => match panel.get() {
                // while a cat is in the hand, the same key only lets it go
                Panel::None if playing && game.held.is_none() => next_panel.set(Panel::Pause),
                Panel::Settings if playing => next_panel.set(Panel::Pause),
                // from an island first up to the whole world
                Panel::None if *screen.get() == Screen::Map && atlas.leave() => {
                    sounds.write(Sound::Lift);
                }
                Panel::None if matches!(screen.get(), Screen::Map | Screen::Cats) => {
                    travel.go(Screen::Home);
                }
                _ => next_panel.set(Panel::None),
            },
            Act::Home => {
                travel.go(Screen::Home);
                next_panel.set(Panel::None);
            }
            Act::Map => {
                travel.go(Screen::Map);
                next_panel.set(Panel::None);
            }
            Act::Cats => {
                travel.go(Screen::Cats);
                next_panel.set(Panel::None);
            }
            Act::Quit => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    }
}
