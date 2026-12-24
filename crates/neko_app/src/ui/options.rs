//! The settings: a page on the left with every part of the picture and every volume on its own, while the scene beside it shows what changes.
use super::{
    paper::{
        Chosen, Hue, Ink, Paint, Painted, Skin, SlideIn, TOMATO, button, page, printed, shade,
        sheets, sticker,
    },
    widgets::{Does, First},
};
use crate::{
    Panel,
    cards::{Cards, short},
    check::Check,
    game::Act,
    probe::Card,
    settings::{Prefs, Sizes},
    sound::Sound,
};
use bevy::{
    ecs::system::SystemParam,
    input_focus::{
        FocusCause, InputFocus, InputFocusVisible,
        tab_navigation::{TabGroup, TabIndex},
    },
    picking::hover::Hovered,
    prelude::*,
    render::renderer::RenderAdapterInfo,
    ui::BoxShadow,
    ui_widgets::{
        Activate, Slider, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick,
        ValueChange,
    },
};
use neko_storage::{
    Api, Measures, Msaa, PaperTone, Quality, ScreenMode, Settings, Shadows, TimeOfDay,
};

#[derive(Resource, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Screen,
    Picture,
    Computer,
    Sound,
}

const TABS: [(Tab, &str); 4] = [
    (Tab::Screen, "Экран"),
    (Tab::Picture, "Картинка"),
    (Tab::Computer, "Компьютер"),
    (Tab::Sound, "Звук"),
];

enum Kind {
    /// One of several values. `get` returns the number of the name; a number past the end means "own mix".
    Choice {
        names: &'static [&'static str],
        get: fn(&Settings) -> usize,
        set: fn(&mut Settings, usize),
    },
    /// Resolutions of this monitor.
    Size,
    /// Video cards of this computer.
    Card,
    /// A button that finds out who is slow, the card or the game.
    Check,
    Percent {
        from: u32,
        step: u32,
        get: fn(&Settings) -> u32,
        set: fn(&mut Settings, u32),
    },
}

struct Row {
    label: &'static str,
    note: &'static str,
    kind: Kind,
}

const NO_YES: &[&str] = &["Нет", "Да"];
const LIMITS: [u32; 5] = [30, 60, 120, 144, 0];
const LAYERS: [u32; 4] = [1, 2, 4, 8];

macro_rules! switch {
    ($label:literal, $note:literal, $($field:ident).+) => {
        Row {
            label: $label,
            note: $note,
            kind: Kind::Choice {
                names: NO_YES,
                get: |s| usize::from(s.$($field).+),
                set: |s, v| s.$($field).+ = v == 1,
            },
        }
    };
}
macro_rules! volume {
    ($label:literal, $note:literal, $field:ident) => {
        Row {
            label: $label,
            note: $note,
            kind: Kind::Percent {
                from: 0,
                step: 5,
                get: |s| s.audio.$field,
                set: |s, v| s.audio.$field = v,
            },
        }
    };
}

static SCREEN: &[Row] = &[
    Row {
        label: "Время в комнате",
        note: "Ночь, день или как за твоим окном. Меняется и клавишей N",
        kind: Kind::Choice {
            names: &["Ночь", "День", "По часам"],
            get: |s| s.time as usize,
            set: |s, v| {
                s.time = match v {
                    0 => TimeOfDay::Night,
                    1 => TimeOfDay::Day,
                    _ => TimeOfDay::Clock,
                }
            },
        },
    },
    Row {
        label: "Бумага",
        note: "Цвет страниц: сам по себе, синий или кремовый",
        kind: Kind::Choice {
            names: &["Как время", "Синяя", "Кремовая"],
            get: |s| s.paper as usize,
            set: |s, v| {
                s.paper = match v {
                    0 => PaperTone::Auto,
                    1 => PaperTone::Blue,
                    _ => PaperTone::Cream,
                }
            },
        },
    },
    Row {
        label: "Имена котиков",
        note: "Имя появляется, если задержать мышь над котиком",
        kind: Kind::Choice {
            names: NO_YES,
            get: |s| usize::from(!s.hide_names),
            set: |s, v| s.hide_names = v == 0,
        },
    },
    Row {
        label: "Режим экрана",
        note: "Без рамки удобно переключаться между окнами. Клавиша F11",
        kind: Kind::Choice {
            names: &["В окне", "Без рамки", "Полный"],
            get: |s| s.video.mode as usize,
            set: |s, v| {
                s.video.mode = match v {
                    0 => ScreenMode::Windowed,
                    1 => ScreenMode::Borderless,
                    _ => ScreenMode::Fullscreen,
                }
            },
        },
    },
    Row {
        label: "Разрешение",
        note: "Меньше точек: легче видеокарте, но картинка мягче",
        kind: Kind::Size,
    },
    switch!(
        "Вертикальная синхронизация",
        "Кадры не рвутся, их не больше, чем показывает экран",
        video.vsync
    ),
    Row {
        label: "Предел кадров",
        note: "Чем ниже предел, тем тише и прохладнее компьютер",
        kind: Kind::Choice {
            names: &["30", "60", "120", "144", "Нет"],
            get: |s| {
                let limit = s.video.fps_limit;
                LIMITS.iter().position(|l| *l == limit).unwrap_or(4)
            },
            set: |s, v| s.video.fps_limit = LIMITS[v.min(4)],
        },
    },
];

static PICTURE: &[Row] = &[
    Row {
        label: "Качество",
        note: "Готовый набор. Каждую строку ниже можно менять отдельно",
        kind: Kind::Choice {
            names: &["Низкое", "Среднее", "Высокое"],
            get: |s| match s.video.quality() {
                Some(Quality::Low) => 0,
                Some(Quality::Medium) => 1,
                Some(Quality::High) => 2,
                None => 3,
            },
            set: |s, v| {
                s.video.set_quality(match v {
                    0 => Quality::Low,
                    1 => Quality::Medium,
                    _ => Quality::High,
                })
            },
        },
    },
    Row {
        label: "Чёткость сцены",
        note: "Сильнее всего помогает видеокарте. Страницы остаются чёткими",
        kind: Kind::Percent {
            from: 50,
            step: 5,
            get: |s| s.video.render_scale,
            set: |s, v| s.video.render_scale = v,
        },
    },
    Row {
        label: "Сглаживание",
        note: "Ровные края у предметов",
        kind: Kind::Choice {
            names: &["Нет", "4×"],
            get: |s| s.video.msaa as usize,
            set: |s, v| s.video.msaa = if v == 0 { Msaa::Off } else { Msaa::X4 },
        },
    },
    Row {
        label: "Тени",
        note: "Мягкие тени легче для видеокарты",
        kind: Kind::Choice {
            names: &["Нет", "Мягкие", "Чёткие"],
            get: |s| s.video.shadows as usize,
            set: |s, v| {
                s.video.shadows = match v {
                    0 => Shadows::Off,
                    1 => Shadows::Low,
                    _ => Shadows::High,
                }
            },
        },
    },
    Row {
        label: "Слои желе",
        note: "Сколько котиков видно друг сквозь друга",
        kind: Kind::Choice {
            names: &["1", "2", "4", "8"],
            get: |s| {
                let layers = s.video.jelly_layers;
                LAYERS.iter().position(|l| *l >= layers).unwrap_or(3)
            },
            set: |s, v| s.video.jelly_layers = LAYERS[v.min(3)],
        },
    },
    switch!("Пузырьки", "Пузырьки внутри котиков", video.bubbles),
    switch!(
        "Мягкая даль",
        "Дальние предметы в комнате и на островах размыты",
        video.depth_of_field
    ),
    switch!("Сияние света", "Мягкий ореол у ламп и окон", video.bloom),
    switch!(
        "Пар и пылинки",
        "Пар над кружкой и пылинки в воздухе",
        video.air
    ),
    switch!(
        "Лучи солнца и луны",
        "Мягкий свет сквозь облака над островами",
        video.rays
    ),
    switch!("Листья у края", "Ветки по краям стола", video.foliage),
];

static COMPUTER: &[Row] = &[
    Row {
        label: "Видеокарта",
        note: "", // tells which one draws now, see `tell`
        kind: Kind::Card,
    },
    Row {
        label: "Графика",
        note: "Если кадров мало, попробуй DirectX: с ним игра открывается дольше. Сработает после перезапуска",
        kind: Kind::Choice {
            names: &["Vulkan", "DirectX 12"],
            get: |s| s.video.api as usize,
            set: |s, v| {
                s.video.api = if v == 0 { Api::Vulkan } else { Api::DirectX };
            },
        },
    },
    Row {
        label: "Мало кадров?",
        note: "Игра на 8 секунд нагрузит видеокарту и скажет, в чём дело: в ней или в игре",
        kind: Kind::Check,
    },
    switch!(
        "Быстрый отклик",
        "Котик меньше отстаёт от мыши, но кадров может стать меньше. Сработает после перезапуска",
        video.quick
    ),
    switch!(
        "Экономия видеопамяти",
        "Игра занимает заметно меньше памяти видеокарты. Сработает после перезапуска",
        video.save_memory
    ),
    Row {
        label: "Замеры видеокарты",
        note: "Время кадра видно внизу. «Всё» нужно для отладки и чуть медленнее. Сработает после перезапуска",
        kind: Kind::Choice {
            names: &["Нет", "Время", "Всё"],
            get: |s| s.video.measures as usize,
            set: |s, v| {
                s.video.measures = match v {
                    0 => Measures::Nothing,
                    1 => Measures::Time,
                    _ => Measures::Everything,
                }
            },
        },
    },
    switch!(
        "Отдельный поток",
        "Игра и рисование на разных ядрах. Сработает после перезапуска",
        video.parallel
    ),
    switch!(
        "Отдых без игры",
        "Меньше кадров, пока ты не играешь",
        video.rest_when_idle
    ),
    Row {
        label: "Обновления",
        note: concat!(
            "Версия ",
            env!("CARGO_PKG_VERSION"),
            ". Новая скачается сама и поставится, когда закроешь игру"
        ),
        kind: Kind::Choice {
            names: NO_YES,
            get: |s| usize::from(!s.stay_as_is),
            set: |s, v| s.stay_as_is = v == 0,
        },
    },
];

static SOUND: &[Row] = &[
    volume!("Общая громкость", "Всё сразу", master),
    volume!("Котики и кнопки", "Желе, мурчание и наклейки", effects),
    volume!("Звуки ночи", "Дождь за окном, сверчки в лесу", ambience),
    switch!(
        "Тишина в фоне",
        "Игра молчит, когда открыто другое окно",
        audio.quiet_in_background
    ),
];

impl Tab {
    fn rows(self) -> &'static [Row] {
        match self {
            Tab::Screen => SCREEN,
            Tab::Picture => PICTURE,
            Tab::Computer => COMPUTER,
            Tab::Sound => SOUND,
        }
    }
}

/// The button that opens a page of settings.
#[derive(Component)]
pub struct Opens(Tab);
#[derive(Component)]
pub struct List;
/// The line of a setting; the page tells about the one under the pointer.
#[derive(Component)]
pub struct Line(&'static Row);
/// One of the values of a row.
#[derive(Component)]
pub struct Pick(&'static Row, usize);
/// The text with the value of a slider.
#[derive(Component)]
pub struct Value(&'static Row);
#[derive(Component)]
pub struct Volume(&'static Row);
/// The filled part of a slider.
#[derive(Component)]
pub struct Fill(&'static Row);
#[derive(Component)]
pub struct Note;
/// Under the lines: what the check has found out.
#[derive(Component)]
pub struct Verdict;
/// Frames per second, and what the card needs for one.
#[derive(Component)]
pub enum Speed {
    Frames,
    Card,
}
/// Line and column of something the arrow keys can reach.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Spot(usize, usize);

const WIDE: f32 = 860.;
const LINE: f32 = 62.;
const TRACK: f32 = 250.;
const THUMB: f32 = 34.;
const SIZES: usize = 3;

/// What this computer has to offer.
#[derive(SystemParam)]
pub struct Computer<'w> {
    sizes: Res<'w, Sizes>,
    cards: Res<'w, Cards>,
    now: Res<'w, RenderAdapterInfo>,
}

impl Computer<'_> {
    /// The monitor's own size, then a few smaller ones.
    fn sizes(&self) -> Vec<UVec2> {
        let sizes = &self.sizes.0;
        let whole = sizes.first().copied();
        let smaller = sizes.iter().copied().filter(|s| Some(*s) != whole);
        whole.into_iter().chain(smaller.take(SIZES)).collect()
    }

    /// Nothing if there is only one: then there is nothing to choose.
    fn cards(&self) -> &[String] {
        let all = self.cards.names();
        if all.len() > 1 { all } else { &[] }
    }

    fn note(&self, row: &Row) -> String {
        if !matches!(row.kind, Kind::Card) {
            return row.note.to_owned();
        }
        let rest = if self.cards().is_empty() {
            "Других видеокарт игра не видит"
        } else {
            "Выбор сработает после перезапуска"
        };
        format!("Сейчас рисует {}. {rest}", short(&self.now.name))
    }
}

pub fn open(mut commands: Commands, paint: Res<Paint>, mut tab: ResMut<Tab>) {
    commands
        .spawn((
            DespawnOnExit(Panel::Settings),
            TabGroup::modal(),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(20),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(WIDE),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(px(60), px(44), px(34), px(24)),
                    border_radius: BorderRadius::right(px(44)),
                    ..default()
                },
                page(),
                SlideIn::from(-WIDE - 40.),
            ))
            .with_children(|p| {
                p.spawn(paint.dots());
                p.spawn(Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|p| {
                    p.spawn(paint.bold("Настройки", 46., Hue::Word));
                    let node = Node {
                        height: px(62),
                        padding: UiRect::horizontal(px(20)),
                        align_items: AlignItems::Center,
                        column_gap: px(14),
                        ..default()
                    };
                    button(
                        p,
                        node,
                        sticker(Hue::Deep, 24., 0.),
                        "Готово",
                        0.05,
                        |p| {
                            p.spawn(paint.bold("Готово", 23., Hue::Word));
                            paint.key_on(p, "Esc", Hue::Paper, 1.);
                        },
                    )
                    .insert((Does(Act::Back), Spot(0, TABS.len())));
                });
                p.spawn(Node {
                    column_gap: px(12),
                    margin: UiRect::axes(px(0), px(18)),
                    ..default()
                })
                .with_children(|p| {
                    for (i, (to, name)) in TABS.into_iter().enumerate() {
                        let node = Node {
                            height: px(60),
                            padding: UiRect::horizontal(px(26)),
                            align_items: AlignItems::Center,
                            ..default()
                        };
                        let fill = if to == *tab { TOMATO } else { Hue::Deep };
                        let wait = 0.08 + 0.05 * i as f32;
                        let mut it = button(p, node, sticker(fill, 24., 0.), name, wait, |p| {
                            p.spawn(paint.bold(name, 24., fill.ink()));
                        });
                        it.insert((Opens(to), Spot(0, i)));
                        if to == *tab {
                            it.insert(First);
                        }
                    }
                });
                p.spawn((
                    List,
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.,
                        ..default()
                    },
                ));
                p.spawn((
                    Node {
                        height: px(92),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(24),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    p.spawn((
                        Node {
                            max_width: px(460),
                            ..default()
                        },
                        paint.text("", 21., Hue::Soft),
                        Note,
                    ))
                    .insert(TextLayout::default());
                    p.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::End,
                            flex_shrink: 0.,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|p| {
                        p.spawn((paint.bold("", 30., TOMATO), Speed::Frames));
                        p.spawn((paint.text("", 21., Hue::Soft), Speed::Card));
                    });
                });
            });
        });
    tab.set_changed();
}

pub fn switch_tab(
    mut commands: Commands,
    tab: Res<Tab>,
    paint: Res<Paint>,
    computer: Computer,
    list: Single<Entity, With<List>>,
    tabs: Query<(&Opens, &Children)>,
    mut skins: Query<&mut Skin, With<Painted>>,
    children: Query<&Children>,
    mut words: Query<&mut Ink>,
    mut notes: Query<&mut Text, With<Note>>,
    mut cards: Local<usize>,
) {
    // the drivers may answer after the page is open
    let known = computer.cards().len();
    if std::mem::replace(&mut *cards, known) == known && !tab.is_changed() {
        return;
    }
    for (to, body) in &tabs {
        let fill = if to.0 == *tab { TOMATO } else { Hue::Deep };
        for body in body {
            for word in children.iter_descendants(*body) {
                if let Ok(mut skin) = skins.get_mut(word) {
                    skin.set_if_neq(Skin(fill, 1.));
                }
                if let Ok(mut ink) = words.get_mut(word) {
                    ink.set_if_neq(Ink(fill.ink(), 1.));
                }
            }
        }
    }
    for mut note in &mut notes {
        note.0.clear();
    }
    let mut list = commands.entity(*list);
    list.despawn_children();
    list.with_children(|p| {
        for (i, row) in tab.rows().iter().enumerate() {
            spawn_row(p, &paint, &computer, row, i + 1);
        }
        if *tab == Tab::Computer {
            p.spawn((
                Node {
                    margin: UiRect::top(px(16)),
                    ..default()
                },
                paint.text("", 21., Hue::Word),
                Verdict,
            ))
            .insert(TextLayout::default());
        }
    });
}

fn spawn_row(
    parent: &mut ChildSpawnerCommands,
    paint: &Paint,
    computer: &Computer,
    row: &'static Row,
    line: usize,
) {
    parent
        .spawn((
            Line(row),
            Hovered::default(),
            Node {
                height: px(LINE),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn(paint.bold(row.label, 24., Hue::Word));
            let names: Vec<String> = match &row.kind {
                Kind::Percent { from, step, .. } => {
                    slider(p, paint, row, (*from, *step), line);
                    return;
                }
                Kind::Choice { names, .. } => names.iter().map(|n| (*n).to_owned()).collect(),
                Kind::Size => {
                    let sizes = computer.sizes();
                    sizes.iter().map(|s| format!("{}×{}", s.x, s.y)).collect()
                }
                Kind::Check => vec!["Проверить видеокарту".to_owned()],
                Kind::Card => match computer.cards() {
                    [] => vec![short(&computer.now.name)],
                    cards => {
                        let names = cards.iter().map(|name| short(name));
                        std::iter::once("Авто".to_owned()).chain(names).collect()
                    }
                },
            };
            p.spawn((
                Node {
                    padding: UiRect::all(px(5)),
                    column_gap: px(3),
                    border_radius: BorderRadius::all(px(18)),
                    ..default()
                },
                Skin(Hue::Deep, 1.),
                BackgroundColor(Color::NONE),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                for (i, name) in names.into_iter().enumerate() {
                    let node = Node {
                        height: px(40),
                        padding: UiRect::horizontal(px(15)),
                        align_items: AlignItems::Center,
                        ..default()
                    };
                    let whole = format!("{}: {name}", row.label);
                    button(p, node, printed(13.), whole, 0., |p| {
                        p.spawn(paint.bold(&name, 20., Hue::Word));
                    })
                    .insert((Pick(row, i), Chosen(None), Spot(line, i)));
                }
            });
        });
}

fn slider(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    row: &'static Row,
    (from, step): (u32, u32),
    line: usize,
) {
    p.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(16),
        ..default()
    })
    .with_children(|p| {
        p.spawn((
            Slider {
                track_click: TrackClick::Snap,
                ..default()
            },
            SliderRange::new(from as f32, 100.),
            SliderStep(step as f32),
            SliderValue(from as f32),
            Volume(row),
            Spot(line, 0),
            Hovered::default(),
            TabIndex(0),
            Name::new(row.label),
            Node {
                width: px(TRACK),
                height: px(44),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|p| {
            let track = |width: Val| Node {
                position_type: PositionType::Absolute,
                width,
                height: px(16),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            };
            p.spawn((
                track(percent(100)),
                Skin(Hue::Deep, 1.),
                BackgroundColor(Color::NONE),
                Pickable::IGNORE,
            ));
            p.spawn((
                track(px(0)),
                BackgroundColor(TOMATO.now(1.)),
                Fill(row),
                Pickable::IGNORE,
            ));
            p.spawn((
                SliderThumb,
                Fill(row),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(THUMB),
                    height: px(THUMB),
                    border: UiRect::all(px(5)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BoxShadow::new(shade(0.30), px(0), px(3), px(0), px(4)),
            ))
            .with_children(|p| sheets(p, TOMATO, THUMB / 2., 5.));
        });
        p.spawn((
            Node {
                width: px(76),
                justify_content: JustifyContent::End,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((paint.bold("", 22., Hue::Word), Value(row)));
        });
    });
}

/// The number of the chosen value in its row.
fn chosen(row: &Row, prefs: &Prefs, computer: &Computer) -> usize {
    match &row.kind {
        Kind::Choice { get, .. } => get(&prefs.0),
        Kind::Size => {
            let sizes = computer.sizes();
            let now = prefs.video.size.map(UVec2::from);
            now.map_or(0, |s| {
                sizes.iter().position(|o| *o == s).unwrap_or(usize::MAX)
            })
        }
        // a card that is gone is not looked for: the game takes one by itself
        Kind::Card => {
            let mut cards = computer.cards().iter();
            let place = cards.position(|name| Some(name) == prefs.video.card.as_ref());
            place.map_or(0, |i| i + 1)
        }
        Kind::Check => usize::MAX,
        Kind::Percent { .. } => 0,
    }
}

/// Shows the current values in all rows.
pub fn refresh(
    prefs: Res<Prefs>,
    computer: Computer,
    mut commands: Commands,
    mut picks: Query<(&Pick, &mut Chosen)>,
    mut values: Query<(&mut Text, &Value)>,
    sliders: Query<(Entity, &Volume, &SliderValue)>,
    mut fills: Query<(&mut Node, &Fill, Has<SliderThumb>)>,
) {
    for (pick, mut mark) in &mut picks {
        let on = chosen(pick.0, &prefs, &computer) == pick.1;
        mark.set_if_neq(Chosen(on.then_some(Hue::Chosen)));
    }
    let percent_of = |row: &Row| match &row.kind {
        Kind::Percent { get, .. } => get(&prefs.0),
        Kind::Choice { .. } | Kind::Size | Kind::Card | Kind::Check => 0,
    };
    for (mut text, value) in &mut values {
        let now = format!("{} %", percent_of(value.0));
        if text.0 != now {
            text.0 = now;
        }
    }
    for (e, slider, value) in &sliders {
        let now = percent_of(slider.0) as f32;
        if value.0 != now {
            commands.entity(e).insert(SliderValue(now));
        }
    }
    for (mut node, fill, thumb) in &mut fills {
        let Kind::Percent { from, .. } = fill.0.kind else {
            continue;
        };
        let part = (percent_of(fill.0) - from) as f32 / (100 - from) as f32;
        let along = part * (TRACK - THUMB);
        let want = if thumb {
            (node.width, px(along))
        } else {
            (px(along + THUMB / 2.), node.left)
        };
        if (node.width, node.left) != want {
            (node.width, node.left) = want;
        }
    }
}

pub fn judge(check: Res<Check>, mut verdicts: Query<&mut Text, With<Verdict>>) {
    for mut text in &mut verdicts {
        if text.0 != check.words() {
            check.words().clone_into(&mut text.0);
        }
    }
}

/// Tells about the row under the pointer, and how fast the game is right now.
pub fn tell(
    time: Res<Time<Real>>,
    card: Card,
    computer: Computer,
    lines: Query<(&Line, &Hovered)>,
    mut notes: Query<&mut Text, (With<Note>, Without<Speed>)>,
    mut speeds: Query<(&mut Text, &Speed)>,
    mut meter: Local<(f32, u32)>,
) {
    if let Some((line, _)) = lines.iter().find(|(_, h)| h.0) {
        let note = computer.note(line.0);
        for mut text in &mut notes {
            if text.0 != note {
                text.0.clone_from(&note);
            }
        }
    }
    // twice a second is enough to read it
    meter.0 += time.delta_secs();
    meter.1 += 1;
    if meter.0 < 0.5 {
        return;
    }
    let frames = meter.1 as f32 / meter.0;
    *meter = (0., 0);
    let gpu = card.time();
    for (mut text, what) in &mut speeds {
        text.0 = match what {
            Speed::Frames => format!("{frames:.0} кадров/с"),
            // not every card can tell
            Speed::Card if gpu <= 0. => String::new(),
            Speed::Card => format!("видеокарта {} мс", format!("{gpu:.1}").replace('.', ",")),
        };
    }
}

/// The arrow keys go over the lines and along them.
pub fn steer(
    keys: Res<ButtonInput<KeyCode>>,
    spots: Query<(Entity, &Spot, Has<Volume>)>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    let step = [
        (KeyCode::ArrowUp, (-1, 0)),
        (KeyCode::ArrowDown, (1, 0)),
        (KeyCode::ArrowLeft, (0, -1)),
        (KeyCode::ArrowRight, (0, 1)),
    ]
    .iter()
    .find_map(|(key, step)| keys.just_pressed(*key).then_some(*step));
    let Some((down, right)) = step else {
        return;
    };
    let (here, slider) = focus
        .get()
        .and_then(|e| spots.get(e).ok())
        .map_or((Spot(0, 0), false), |(_, s, slider)| (*s, slider));
    // a slider moves by the arrow keys itself
    if slider && right != 0 {
        return;
    }
    let Some(line) = here.0.checked_add_signed(down) else {
        return;
    };
    let in_line = spots.iter().filter(|(_, s, _)| s.0 == line);
    let goal = here.1 as isize + right;
    let next = in_line.min_by_key(|(_, s, _)| (s.1 as isize - goal).abs());
    if let Some((e, ..)) = next {
        focus.set(e, FocusCause::Navigated);
    }
    visible.0 = true;
}

pub fn activate(
    press: On<Activate>,
    picks: Query<&Pick>,
    tabs: Query<&Opens>,
    mut tab: ResMut<Tab>,
    computer: Computer,
    mut check: ResMut<Check>,
    mut prefs: ResMut<Prefs>,
    mut sounds: MessageWriter<Sound>,
) {
    if let Ok(Pick(row, i)) = picks.get(press.entity) {
        match &row.kind {
            Kind::Choice { set, .. } => set(&mut prefs.0, *i),
            Kind::Size => {
                let size = computer.sizes().get(*i).map(UVec2::to_array);
                // the monitor's own size is not written down: another monitor has another one
                prefs.video.size = size.filter(|_| *i > 0);
            }
            Kind::Card => {
                let named = i.checked_sub(1).and_then(|i| computer.cards().get(i));
                prefs.video.card = named.cloned();
            }
            Kind::Check if check.running() => {}
            Kind::Check => check.begin(),
            Kind::Percent { .. } => {}
        }
        sounds.write(Sound::Click);
    }
    if let Ok(to) = tabs.get(press.entity) {
        *tab = to.0;
        sounds.write(Sound::Click);
    }
}

pub fn slide(change: On<ValueChange<f32>>, sliders: Query<&Volume>, mut prefs: ResMut<Prefs>) {
    if let Ok(Volume(row)) = sliders.get(change.source)
        && let Kind::Percent {
            from,
            step,
            get,
            set,
        } = &row.kind
    {
        let steps = ((change.value - *from as f32) / *step as f32)
            .round()
            .max(0.);
        let value = (from + steps as u32 * step).min(100);
        if get(&prefs.0) != value {
            set(&mut prefs.0, value);
        }
    }
}
