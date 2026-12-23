use crate::{
    Panel, Screen,
    game::Act,
    look::IVORY,
    materials::{Glass, GlassLook, Logo, LogoLook},
    scene::Picture,
    sky::Sky,
    sound::Sound,
};
use bevy::{
    input_focus::{
        FocusCause, InputFocus, InputFocusVisible,
        tab_navigation::{NavAction, TabIndex, TabNavigation},
    },
    picking::hover::Hovered,
    prelude::*,
    text::FontWeight,
    ui::{InteractionDisabled, Pressed},
    ui_widgets::{Activate, Button, TextInput},
};

#[derive(Clone, Copy)]
pub enum Icon {
    Pause = 1,
    Turn,
    Undo,
    Hint,
    Top,
    Left,
    Right,
    Go,
    Sun,
    Moon,
    Petals,
    Gear,
    Door,
    Star,
    /// A star not earned yet.
    Hollow,
    Island,
    Lock,
    Cat,
    Heart,
    HollowHeart,
    Pencil,
}

const ICONS: usize = Icon::Pencil as usize;

/// A pane of glass in all its moods: colour and how much of it covers the scene.
struct Shade {
    dark: Vec4,
    clear_night: Vec4,
    clear_day: Vec4,
}

impl Shade {
    fn now(&self, sky: &Sky) -> Vec4 {
        let clear = self.clear_night.lerp(self.clear_day, sky.day());
        self.dark.lerp(clear, sky.glass())
    }
}

const PANE: Shade = Shade {
    dark: Vec4::new(0.060, 0.042, 0.110, 0.58),
    clear_night: Vec4::new(0.150, 0.105, 0.240, 0.40),
    clear_day: Vec4::new(1.00, 0.96, 0.99, 0.62),
};
const PANEL: Shade = Shade {
    dark: Vec4::new(0.072, 0.052, 0.118, 0.78),
    clear_night: Vec4::new(0.150, 0.110, 0.230, 0.62),
    clear_day: Vec4::new(0.97, 0.92, 0.97, 0.76),
};
const PILL: Shade = Shade {
    dark: Vec4::new(0.34, 0.17, 0.42, 0.44),
    clear_night: Vec4::new(0.58, 0.34, 0.68, 0.30),
    clear_day: Vec4::new(0.98, 0.78, 0.88, 0.55),
};

/// Font and glass shared by the whole interface.
#[derive(Resource)]
pub struct Paint {
    font: Handle<Font>,
    logo: Handle<Logo>,
    small: Handle<Glass>,
    bar: Handle<Glass>,
    panel: Handle<Glass>,
    pill: Handle<Glass>,
    icons: Vec<Handle<Glass>>,
}

/// Words lie on glass and follow it: ivory on dark glass, plum on clear glass by day.
#[derive(Component, Clone, Copy, Default)]
pub struct Ink;

fn ink(sky: &Sky) -> Color {
    let rgb = sky.ink();
    Color::linear_rgb(rgb.x, rgb.y, rgb.z)
}

/// Repaints glass, icons and words when the hour or the kind of glass changes, and new words when they appear.
pub fn follow_sky(
    sky: Res<Sky>,
    paint: Res<Paint>,
    mut glasses: ResMut<Assets<Glass>>,
    mut words: Query<(Ref<Ink>, &mut TextColor)>,
    mut fills: Query<(Ref<Ink>, &mut BackgroundColor), Without<TextColor>>,
    mut lines: Query<(Ref<Ink>, &mut BorderColor), Without<TextColor>>,
) {
    let all = sky.is_changed();
    let now = ink(&sky);
    for (mark, mut color) in &mut words {
        if all || mark.is_added() {
            let alpha = color.0.alpha();
            color.0 = now.with_alpha(alpha);
        }
    }
    for (mark, mut color) in &mut fills {
        if all || mark.is_added() {
            let alpha = color.0.alpha();
            color.0 = now.with_alpha(alpha);
        }
    }
    for (mark, mut color) in &mut lines {
        if all || mark.is_added() {
            let alpha = color.bottom.alpha();
            *color = BorderColor::all(now.with_alpha(alpha));
        }
    }
    if !all {
        return;
    }
    for (handle, shade) in [
        (&paint.small, PANE),
        (&paint.bar, PANE),
        (&paint.panel, PANEL),
        (&paint.pill, PILL),
    ] {
        if let Some(mut glass) = glasses.get_mut(handle) {
            glass.look.tint = shade.now(&sky);
        }
    }
    let ink = sky.ink().extend(1.);
    for handle in &paint.icons {
        if let Some(mut glass) = glasses.get_mut(handle) {
            glass.look.tint = ink;
        }
    }
}

impl Paint {
    pub fn new(
        assets: &AssetServer,
        picture: &Picture,
        glasses: &mut Assets<Glass>,
        logos: &mut Assets<Logo>,
    ) -> Self {
        let mut glass = |radius: f32, icon: f32| {
            glasses.add(Glass {
                look: GlassLook {
                    tint: PANE.dark,
                    shape: Vec4::new(radius, 16., 16., icon),
                    screen: Vec4::ONE,
                },
                scene: picture.target.clone(),
            })
        };
        Self {
            font: assets.load("fonts/onest/Onest-Variable.ttf"),
            logo: logos.add(Logo {
                look: LogoLook::default(),
                night: assets.load("ui/logo_night.png"),
                day: assets.load("ui/logo_day.png"),
            }),
            small: glass(16., 0.),
            bar: glass(20., 0.),
            panel: glass(28., 0.),
            pill: glass(27., 0.),
            icons: (1..=ICONS).map(|i| glass(0., i as f32)).collect(),
        }
    }

    pub fn text(&self, text: &str, size: f32, weight: u16, alpha: f32) -> impl Bundle + use<> {
        (
            Text::new(text),
            TextFont {
                font: (&self.font).into(),
                font_size: size.into(),
                weight: FontWeight(weight),
                ..default()
            },
            TextColor(IVORY.with_alpha(alpha)),
            Ink,
            Pickable::IGNORE,
        )
    }

    /// The look of words for a field where the player writes.
    pub fn writing(&self, size: f32, weight: u16) -> impl Bundle + use<> {
        (
            TextFont {
                font: (&self.font).into(),
                font_size: size.into(),
                weight: FontWeight(weight),
                ..default()
            },
            TextColor(IVORY),
            Ink,
        )
    }

    /// The line under such a field.
    pub fn underline(&self) -> impl Bundle + use<> {
        (BorderColor::all(IVORY.with_alpha(0.55)), Ink)
    }

    /// A place where something will be one day.
    pub fn hollow(&self) -> impl Bundle + use<> {
        (BackgroundColor(IVORY.with_alpha(0.035)), Ink)
    }

    /// A small square with round corners at a point of its parent.
    pub fn dot(&self, at: Vec2, size: f32) -> impl Bundle + use<> {
        (
            Node {
                position_type: PositionType::Absolute,
                left: px(at.x),
                top: px(at.y),
                width: px(size),
                height: px(size),
                border_radius: BorderRadius::all(px(size * 0.32)),
                ..default()
            },
            BackgroundColor(IVORY.with_alpha(0.82)),
            Ink,
            Pickable::IGNORE,
        )
    }

    pub fn icon(&self, icon: Icon, size: f32) -> impl Bundle + use<> {
        (
            Node {
                width: px(size),
                height: px(size),
                ..default()
            },
            MaterialNode(self.icons[icon as usize - 1].clone()),
            Pickable::IGNORE,
        )
    }

    pub fn logo(&self) -> MaterialNode<Logo> {
        MaterialNode(self.logo.clone())
    }

    pub fn small(&self) -> MaterialNode<Glass> {
        MaterialNode(self.small.clone())
    }

    pub fn bar(&self) -> MaterialNode<Glass> {
        MaterialNode(self.bar.clone())
    }

    pub fn pill(&self) -> MaterialNode<Glass> {
        MaterialNode(self.pill.clone())
    }

    pub fn panel(&self) -> MaterialNode<Glass> {
        MaterialNode(self.panel.clone())
    }

    /// Three stars in a row, `full` of them shining.
    pub fn stars(&self, parent: &mut ChildSpawnerCommands, full: u8, size: f32) {
        parent
            .spawn((
                Node {
                    column_gap: px(size * 0.16),
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                for i in 0..3 {
                    let icon = if i < full { Icon::Star } else { Icon::Hollow };
                    p.spawn(self.icon(icon, size));
                }
            });
    }

    /// The name of a key in a thin frame.
    pub fn key(&self, parent: &mut ChildSpawnerCommands, name: &str) {
        parent
            .spawn((
                Node {
                    padding: UiRect::axes(px(7), px(1)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BorderColor::all(IVORY.with_alpha(0.34)),
                BackgroundColor(IVORY.with_alpha(0.07)),
                Ink,
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn(self.text(name, 16., 650, 0.92));
            });
    }
}

/// The button that is ready for Enter as soon as it appears.
#[derive(Component)]
pub struct First;

pub fn focus_first(first: Query<Entity, Added<First>>, mut focus: ResMut<InputFocus>) {
    if let Some(first) = first.iter().next() {
        focus.set(first, FocusCause::Navigated);
    }
}

/// What a button asks the game for.
#[derive(Component, Clone, Copy)]
pub struct Does(pub Act);

/// How a button answers to the pointer: its colour and how solid it is at rest.
#[derive(Component, Clone, Copy)]
pub struct Tone {
    pub color: Color,
    pub rest: f32,
}

pub const QUIET: Tone = Tone {
    color: IVORY,
    rest: 0.,
};
pub const SOFT: Tone = Tone {
    color: IVORY,
    rest: 0.07,
};
pub const WARM: Tone = Tone {
    color: Color::srgb(0.93, 0.62, 0.32),
    rest: 0.62,
};

/// A clickable area. The caller adds the content.
pub fn button(tone: Tone, radius: f32) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        TabIndex(0),
        tone,
        BackgroundColor(tone.color.with_alpha(tone.rest)),
        Radius(radius),
        Outline::new(px(2), px(2), Color::NONE),
    )
}

#[derive(Component)]
pub struct Radius(f32);

/// A wide button with a word on it and, if there is one, its key.
pub fn wide<'a>(
    parent: &'a mut ChildSpawnerCommands,
    paint: &Paint,
    label: &str,
    key: &str,
    tone: Tone,
    act: Act,
) -> EntityCommands<'a> {
    let mut it = parent.spawn((
        Node {
            height: px(54),
            min_width: px(150),
            padding: UiRect::horizontal(px(22)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: px(12),
            ..default()
        },
        button(tone, 14.),
        Does(act),
        Name::new(label.to_owned()),
    ));
    it.with_children(|p| {
        p.spawn(paint.text(label, 20., 650, 1.));
        if !key.is_empty() {
            paint.key(p, key);
        }
    });
    it
}

/// The way back to the first screen in the upper left corner.
pub fn back(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(super::home::EDGE),
            top: px(28),
            height: px(48),
            ..default()
        },
        paint.small(),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                height: percent(100),
                padding: UiRect::new(px(12), px(16), px(0), px(0)),
                align_items: AlignItems::Center,
                column_gap: px(9),
                ..default()
            },
            button(QUIET, 16.),
            Does(Act::Home),
            Name::new("В меню"),
        ))
        .with_children(|p| {
            p.spawn(paint.icon(Icon::Left, 22.));
            p.spawn(paint.text("В меню", 19., 620, 1.));
            paint.key(p, "Esc");
        });
    });
}

pub fn activate(
    press: On<Activate>,
    does: Query<&Does, Without<InteractionDisabled>>,
    mut acts: MessageWriter<Act>,
    mut sounds: MessageWriter<Sound>,
) {
    if let Ok(does) = does.get(press.entity) {
        acts.write(does.0);
        sounds.write(Sound::Click);
    }
}

pub fn paint_buttons(
    mut buttons: Query<
        (
            Entity,
            &Tone,
            &Radius,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            &mut Node,
            &mut BackgroundColor,
            &mut Outline,
        ),
        With<Button>,
    >,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    sky: Res<Sky>,
) {
    let plain = ink(&sky);
    for (e, tone, radius, hovered, pressed, off, mut node, mut back, mut ring) in &mut buttons {
        let add = match (off, pressed, hovered.0) {
            (true, ..) => 0.,
            (_, true, _) => 0.20,
            (_, _, true) => 0.11,
            _ => 0.,
        };
        // plain buttons are drawn with the colour of words, so they are seen on any glass
        let color = if tone.color == IVORY {
            plain
        } else {
            tone.color
        };
        let color = color.with_alpha((tone.rest + add).min(1.));
        back.set_if_neq(BackgroundColor(color));
        let round = BorderRadius::all(px(radius.0));
        if node.border_radius != round {
            node.border_radius = round;
        }
        let ring_color = if visible.0 && focus.get() == Some(e) {
            Color::srgb(1., 0.78, 0.50)
        } else {
            Color::NONE
        };
        if ring.color != ring_color {
            ring.color = ring_color;
        }
    }
}

/// While a name is being written, letters are only letters.
pub fn not_typing(fields: Query<(), With<TextInput>>) -> bool {
    fields.is_empty()
}

/// A button that lies in rows with others, and its place among them.
#[derive(Component)]
pub struct Tile(pub usize);

/// The tile from which the arrow keys go when no tile has the focus.
#[derive(Component)]
pub struct Start;

/// Buttons in one such row.
pub const COLUMNS: usize = 4;

/// The arrow keys walk over the rows.
pub fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    tiles: Query<(Entity, &Tile, Has<Start>)>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    let step = [
        (KeyCode::ArrowLeft, -1),
        (KeyCode::ArrowRight, 1),
        (KeyCode::ArrowUp, -(COLUMNS as isize)),
        (KeyCode::ArrowDown, COLUMNS as isize),
    ]
    .iter()
    .find_map(|(key, step)| keys.just_pressed(*key).then_some(*step));
    let Some(step) = step else {
        return;
    };
    let here = focus.get().and_then(|e| tiles.get(e).ok());
    let here = here.or_else(|| tiles.iter().find(|(_, _, start)| *start));
    let goal = here.map_or(Some(0), |(_, tile, _)| tile.0.checked_add_signed(step));
    if let Some((e, ..)) = tiles.iter().find(|(_, t, _)| Some(t.0) == goal) {
        focus.set(e, FocusCause::Navigated);
    }
    visible.0 = true;
}

/// Up and down walk through the buttons of a menu, the same way Tab does.
pub fn arrows(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    panel: Res<State<Panel>>,
    nav: TabNavigation,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    // levels and cats lie in rows, `walk` knows the way there
    let rows = matches!(*screen.get(), Screen::Map | Screen::Cats);
    if (rows || *screen.get() == Screen::Play) && *panel.get() == Panel::None {
        return;
    }
    let way = if keys.just_pressed(KeyCode::ArrowDown) {
        NavAction::Next
    } else if keys.just_pressed(KeyCode::ArrowUp) {
        NavAction::Previous
    } else {
        return;
    };
    if let Ok(next) = nav.navigate(&focus, way) {
        focus.set(next, FocusCause::Navigated);
        visible.0 = true;
    }
}
