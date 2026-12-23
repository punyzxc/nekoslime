//! The settings: every part of the picture and every volume on its own.
use super::{
    Paint,
    panels::backdrop,
    widgets::{Does, Icon, Ink, QUIET, SOFT, Tone, WARM, button},
};
use crate::{
    Panel,
    game::Act,
    look::IVORY,
    settings::{Prefs, Sizes},
    sound::Sound,
};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{
        Activate, Slider, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick,
        ValueChange,
    },
};
use neko_storage::{GlassTone, Msaa, Quality, ScreenMode, Settings, Shadows, TimeOfDay};

#[derive(Resource, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Screen,
    Picture,
    Sound,
}

const TABS: [(Tab, &str); 3] = [
    (Tab::Screen, "Экран"),
    (Tab::Picture, "Картинка"),
    (Tab::Sound, "Звук"),
];

enum Kind {
    /// One of several values. `get` returns the number of the name; a number past the end means "own mix".
    Choice {
        names: &'static [&'static str],
        get: fn(&Settings) -> usize,
        set: fn(&mut Settings, usize),
    },
    /// Resolutions of this monitor, and its own one.
    Size,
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

const OFF_ON: &[&str] = &["Выкл", "Вкл"];
const LIMITS: [u32; 5] = [30, 60, 120, 144, 0];
const LAYERS: [u32; 4] = [1, 2, 4, 8];

macro_rules! switch {
    ($label:literal, $note:literal, $($field:ident).+) => {
        Row {
            label: $label,
            note: $note,
            kind: Kind::Choice {
                names: OFF_ON,
                get: |s| usize::from(s.$($field).+),
                set: |s, v| s.$($field).+ = v == 1,
            },
        }
    };
}
macro_rules! volume {
    ($label:literal, $field:ident) => {
        Row {
            label: $label,
            note: "",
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
        note: "N",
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
        label: "Стекло",
        note: "панели и кнопки",
        kind: Kind::Choice {
            names: &["Под время", "Тёмное", "Прозрачное"],
            get: |s| s.glass as usize,
            set: |s, v| {
                s.glass = match v {
                    0 => GlassTone::Auto,
                    1 => GlassTone::Dark,
                    _ => GlassTone::Clear,
                }
            },
        },
    },
    Row {
        label: "Имена над котиками",
        note: "если задержать мышь",
        kind: Kind::Choice {
            names: OFF_ON,
            get: |s| usize::from(!s.hide_names),
            set: |s, v| s.hide_names = v == 0,
        },
    },
    Row {
        label: "Режим экрана",
        note: "F11",
        kind: Kind::Choice {
            names: &["В окне", "Без рамки", "Полный экран"],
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
        note: "",
        kind: Kind::Size,
    },
    switch!("Вертикальная синхронизация", "кадры не рвутся", video.vsync),
    Row {
        label: "Предел кадров",
        note: "",
        kind: Kind::Choice {
            names: &["30", "60", "120", "144", "Без предела"],
            get: |s| {
                let limit = s.video.fps_limit;
                LIMITS.iter().position(|l| *l == limit).unwrap_or(4)
            },
            set: |s, v| s.video.fps_limit = LIMITS[v.min(4)],
        },
    },
    switch!(
        "Отдых без игры",
        "меньше кадров, пока вас нет",
        video.rest_when_idle
    ),
    switch!(
        "Рисовать в отдельном потоке",
        "после перезапуска",
        video.parallel
    ),
];

static PICTURE: &[Row] = &[
    Row {
        label: "Качество",
        note: "",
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
        note: "",
        kind: Kind::Percent {
            from: 50,
            step: 5,
            get: |s| s.video.render_scale,
            set: |s, v| s.video.render_scale = v,
        },
    },
    Row {
        label: "Сглаживание",
        note: "",
        kind: Kind::Choice {
            names: &["Выкл", "4×"],
            get: |s| s.video.msaa as usize,
            set: |s, v| s.video.msaa = if v == 0 { Msaa::Off } else { Msaa::X4 },
        },
    },
    Row {
        label: "Тени",
        note: "",
        kind: Kind::Choice {
            names: &["Выкл", "Мягче", "Чётче"],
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
        note: "сколько котиков видно друг сквозь друга",
        kind: Kind::Choice {
            names: &["1", "2", "4", "8"],
            get: |s| {
                let layers = s.video.jelly_layers;
                LAYERS.iter().position(|l| *l >= layers).unwrap_or(3)
            },
            set: |s, v| s.video.jelly_layers = LAYERS[v.min(3)],
        },
    },
    switch!("Пузырьки", "", video.bubbles),
    switch!("Размытие вдали", "", video.depth_of_field),
    switch!("Сияние света", "", video.bloom),
    switch!("Пар и пылинки", "", video.air),
    switch!("Листья у края", "", video.foliage),
    switch!("Размытие под стеклом", "", video.glass_blur),
];

static SOUND: &[Row] = &[
    volume!("Общая громкость", master),
    volume!("Котики и кнопки", effects),
    volume!("Вечер за окном", ambience),
    switch!(
        "Тишина в фоне",
        "когда открыто другое окно",
        audio.quiet_in_background
    ),
];

impl Tab {
    fn rows(self) -> &'static [Row] {
        match self {
            Tab::Screen => SCREEN,
            Tab::Picture => PICTURE,
            Tab::Sound => SOUND,
        }
    }
}

/// The button that opens a page of settings.
#[derive(Component)]
pub struct Opens(Tab);

#[derive(Component)]
pub struct List;
/// The text with the value of a row.
#[derive(Component)]
pub struct Value(&'static Row);
/// A button that moves a choice by one.
#[derive(Component)]
pub struct Step(&'static Row, i32);
#[derive(Component)]
pub struct Volume(&'static Row);
/// The filled part of a slider.
#[derive(Component)]
pub struct Fill(&'static Row);

const TRACK: f32 = 190.;
const THUMB: f32 = 18.;

pub fn open(mut commands: Commands, paint: Res<Paint>, mut tab: ResMut<Tab>) {
    commands
        .spawn(backdrop(Panel::Settings, 0.26))
        .with_children(|p| {
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(px(30), px(30), px(24), px(22)),
                    width: px(840),
                    height: px(730),
                    ..default()
                },
                paint.panel(),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    margin: UiRect::bottom(px(16)),
                    ..default()
                })
                .with_children(|p| {
                    p.spawn(Node {
                        flex_grow: 1.,
                        ..default()
                    })
                    .with_children(|p| {
                        p.spawn(paint.text("Настройки", 30., 700, 1.));
                    });
                    for (tab, name) in TABS {
                        p.spawn((
                            Node {
                                height: px(40),
                                padding: UiRect::horizontal(px(18)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            button(QUIET, 11.),
                            Opens(tab),
                            Name::new(name),
                        ))
                        .with_children(|p| {
                            p.spawn(paint.text(name, 19., 600, 1.));
                        });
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
                p.spawn(Node {
                    justify_content: JustifyContent::End,
                    ..default()
                })
                .with_children(|p| {
                    p.spawn((
                        Node {
                            height: px(46),
                            padding: UiRect::horizontal(px(24)),
                            align_items: AlignItems::Center,
                            column_gap: px(12),
                            ..default()
                        },
                        button(WARM, 13.),
                        Does(Act::Back),
                        Name::new("Готово"),
                    ))
                    .with_children(|p| {
                        p.spawn(paint.text("Готово", 20., 650, 1.));
                        paint.key(p, "Esc");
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
    list: Single<Entity, With<List>>,
    mut tabs: Query<(&Opens, &mut Tone)>,
) {
    if !tab.is_changed() {
        return;
    }
    for (t, mut tone) in &mut tabs {
        *tone = if t.0 == *tab {
            Tone {
                color: IVORY,
                rest: 0.14,
            }
        } else {
            QUIET
        };
    }
    let mut list = commands.entity(*list);
    list.despawn_children();
    list.with_children(|p| {
        for row in tab.rows() {
            spawn_row(p, &paint, row);
        }
    });
}

fn spawn_row(parent: &mut ChildSpawnerCommands, paint: &Paint, row: &'static Row) {
    parent
        .spawn(Node {
            height: px(47),
            align_items: AlignItems::Center,
            column_gap: px(12),
            border: UiRect::bottom(px(1)),
            ..default()
        })
        .insert((BorderColor::all(IVORY.with_alpha(0.08)), Ink))
        .with_children(|p| {
            p.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Baseline,
                column_gap: px(12),
                flex_grow: 1.,
                ..default()
            })
            .with_children(|p| {
                p.spawn(paint.text(row.label, 19., 570, 1.));
                if !row.note.is_empty() {
                    p.spawn(paint.text(row.note, 17., 470, 0.74));
                }
            });
            match row.kind {
                Kind::Choice { .. } | Kind::Size => {
                    let arrow = |p: &mut ChildSpawnerCommands, icon: Icon, by: i32| {
                        p.spawn((
                            Node {
                                width: px(34),
                                height: px(34),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            button(SOFT, 10.),
                            Step(row, by),
                            Name::new(format!("{} {}", row.label, if by < 0 { "<" } else { ">" })),
                        ))
                        .with_children(|p| {
                            p.spawn(paint.icon(icon, 18.));
                        });
                    };
                    arrow(p, Icon::Left, -1);
                    p.spawn(Node {
                        width: px(150),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|p| {
                        p.spawn((paint.text("", 19., 650, 1.), Value(row)));
                    });
                    arrow(p, Icon::Right, 1);
                }
                Kind::Percent { from, step, .. } => {
                    p.spawn((
                        Slider {
                            track_click: TrackClick::Snap,
                            ..default()
                        },
                        SliderRange::new(from as f32, 100.),
                        SliderStep(step as f32),
                        SliderValue(from as f32),
                        Volume(row),
                        Hovered::default(),
                        bevy::input_focus::tab_navigation::TabIndex(0),
                        Name::new(row.label),
                        Node {
                            width: px(TRACK),
                            height: px(30),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .with_children(|p| {
                        let line = |width: Val, alpha: f32| {
                            (
                                Node {
                                    position_type: PositionType::Absolute,
                                    width,
                                    height: px(5),
                                    border_radius: BorderRadius::all(px(3)),
                                    ..default()
                                },
                                Pickable::IGNORE,
                                alpha,
                            )
                        };
                        let (node, ignore, alpha) = line(percent(100), 0.16);
                        p.spawn((node, ignore, BackgroundColor(IVORY.with_alpha(alpha)), Ink));
                        let (node, ignore, _) = line(px(0), 1.);
                        p.spawn((node, ignore, BackgroundColor(WARM.color), Fill(row)));
                        p.spawn((
                            SliderThumb,
                            Fill(row),
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(THUMB),
                                height: px(THUMB),
                                border_radius: BorderRadius::all(px(THUMB / 2.)),
                                ..default()
                            },
                            BackgroundColor(IVORY),
                            Ink,
                        ));
                    });
                    p.spawn(Node {
                        width: px(64),
                        justify_content: JustifyContent::End,
                        ..default()
                    })
                    .with_children(|p| {
                        p.spawn((paint.text("", 19., 650, 1.), Value(row)));
                    });
                }
            }
        });
}

/// Shows the current values in all rows.
pub fn refresh(
    prefs: Res<Prefs>,
    mut commands: Commands,
    mut values: Query<(&mut Text, &Value)>,
    sliders: Query<(Entity, &Volume, &SliderValue)>,
    mut fills: Query<(&mut Node, &Fill, Has<SliderThumb>)>,
) {
    let percent_of = |row: &Row| match &row.kind {
        Kind::Percent { get, .. } => get(&prefs.0),
        Kind::Choice { .. } | Kind::Size => 0,
    };
    for (mut text, value) in &mut values {
        let now = match &value.0.kind {
            Kind::Choice { names, get, .. } => names
                .get(get(&prefs.0))
                .map_or("Своё".into(), |n| (*n).to_owned()),
            Kind::Size => prefs.video.size.map_or("Как у экрана".into(), |[w, h]| {
                format!("{w} × {h}")
            }),
            Kind::Percent { .. } => format!("{} %", percent_of(value.0)),
        };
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

pub fn activate(
    press: On<Activate>,
    steps: Query<&Step>,
    tabs: Query<&Opens>,
    mut tab: ResMut<Tab>,
    sizes: Res<Sizes>,
    mut prefs: ResMut<Prefs>,
    mut sounds: MessageWriter<Sound>,
) {
    if let Ok(Step(row, by)) = steps.get(press.entity)
        && matches!(row.kind, Kind::Size)
    {
        // the monitor's own size stands first, then all others from big to small
        let count = sizes.0.len() as i32 + 1;
        let now = prefs.video.size.and_then(|s| {
            let same = |x: &UVec2| x.to_array() == s;
            sizes.0.iter().position(same)
        });
        let next = (now.map_or(0, |i| i as i32 + 1) + by).rem_euclid(count);
        prefs.video.size = (next > 0).then(|| sizes.0[next as usize - 1].to_array());
        sounds.write(Sound::Click);
    }
    if let Ok(Step(row, by)) = steps.get(press.entity)
        && let Kind::Choice { names, get, set } = &row.kind
    {
        let count = names.len() as i32;
        let now = get(&prefs.0) as i32;
        // from "own mix" any arrow leads to the nearest ready set
        let next = if now >= count {
            count - 1
        } else {
            (now + by).rem_euclid(count)
        };
        set(&mut prefs.0, next as usize);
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
