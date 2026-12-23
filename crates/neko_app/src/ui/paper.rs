//! The look of the interface: an album with stickers. Pages are matt paper, whatever has a white cut edge can be pressed, and only the cats shine.
use crate::{
    collection::Gallery,
    look::srgb,
    materials::{Stuck, StuckLook},
    sky::Sky,
    sound::Sound,
};
use bevy::{
    asset::RenderAssetUsages,
    input_focus::{InputFocus, InputFocusVisible, tab_navigation::TabIndex},
    picking::hover::Hovered,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    text::{LineHeight, TextLayout},
    ui::{BoxShadow, InteractionDisabled, Pressed, ShadowStyle, UiTransform, Val2},
    ui_widgets::Button,
};

/// Signs of the interface. They are letters of the font, in the order of `signs.svg`.
#[derive(Clone, Copy)]
pub enum Icon {
    Paw,
    Island,
    Cat,
    Gear,
    Door,
    Go,
    Pause,
    Turn,
    Undo,
    Hint,
    Top,
    Left,
    Heart,
    Pencil,
    Sun,
    Moon,
    HollowHeart,
    Right,
    House,
    Pine,
    Beacon,
    Flower,
    World,
}

impl Icon {
    pub fn letter(self) -> String {
        char::from_u32(0xE000 + self as u32)
            .map(String::from)
            .unwrap_or_default()
    }
}

/// A colour of the album. The first ones follow the light in the room, paints are always the same.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hue {
    Paper,
    /// Paper a shade deeper: tracks, keys, whatever is printed.
    Deep,
    Word,
    /// Words that whisper.
    Soft,
    /// The value that is chosen among printed ones.
    Chosen,
    /// The white edge of a sticker.
    Cut,
    Is(&'static str),
}

pub const TOMATO: Hue = Hue::Is("EC5A42");
pub const CUSTARD: Hue = Hue::Is("FFC63F");
pub const RAMUNE: Hue = Hue::Is("3E9DB0");
pub const LEAF: Hue = Hue::Is("6FA244");
pub const SAKURA: Hue = Hue::Is("F48FA6");
const WHITE: Hue = Hue::Is("FFFDF6");
const BROWN: Hue = Hue::Is("4A2F2B");

impl Hue {
    /// `light`: 0 = blue night paper, 1 = cream day paper.
    pub fn now(self, light: f32) -> Color {
        let (night, day) = match self {
            Hue::Paper => ("2A3B63", "FFF3DA"),
            Hue::Deep => ("3A4D7B", "F2DFB8"),
            Hue::Word => ("FFF0D2", "4A2F2B"),
            Hue::Soft => ("B9C5E2", "86604F"),
            Hue::Chosen => ("6483C6", "FFFDF6"),
            Hue::Cut => ("FFF6E2", "FFFDF6"),
            Hue::Is(paint) => (paint, paint),
        };
        Color::LinearRgba(LinearRgba::from_vec4(srgb(night).lerp(srgb(day), light)))
    }

    /// The colour of words that are easy to read on this one.
    pub fn ink(self) -> Hue {
        match self {
            CUSTARD => BROWN,
            Hue::Cut => BROWN,
            Hue::Is(_) => WHITE,
            _ => Hue::Word,
        }
    }
}

/// The colour of a node and of its words; the last number is how solid it is.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Skin(pub Hue, pub f32);
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Ink(pub Hue, pub f32);

/// Fonts and pictures shared by the whole interface.
#[derive(Resource)]
pub struct Paint {
    bold: Handle<Font>,
    medium: Handle<Font>,
    /// A grid of dots, like in a notebook.
    dots: Handle<Image>,
    /// A round seam.
    pub ring: Handle<Image>,
    pub logo: Handle<Image>,
}

/// One dot in the middle of a tile; `K` pixels of the picture for one of the interface.
fn dots() -> Image {
    const K: f32 = 2.;
    const SIDE: u32 = 56;
    let data = (0..SIDE * SIDE)
        .flat_map(|i| {
            let at = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) + 0.5 - SIDE as f32 / 2.;
            let inside = (1.7 * K + 0.5 - at.length()).clamp(0., 1.);
            [255, 255, 255, (inside * 255.) as u8]
        })
        .collect();
    picture(UVec2::splat(SIDE), data)
}

fn picture(size: UVec2, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// An outline of dashes for a place that is still empty. `size` and `round` in pixels of the interface.
pub fn dashes(size: Vec2, round: f32) -> Image {
    const K: f32 = 2.;
    const WIDE: f32 = 4.;
    let whole = (size * K).as_uvec2();
    let half = size / 2. - WIDE / 2.;
    let r = round.min(half.min_element());
    let straight = half - r;
    let quarter = r * std::f32::consts::FRAC_PI_2;
    let around = 4. * (straight.x + straight.y + quarter);
    let count = (around / 15.).round();
    let data = (0..whole.x * whole.y)
        .flat_map(|i| {
            let p = (Vec2::new((i % whole.x) as f32, (i / whole.x) as f32) + 0.5) / K - size / 2.;
            let q = p.abs() - straight;
            let away = q.max(Vec2::ZERO).length() + q.max_element().min(0.) - r;
            // how far along the outline this point is, counted from the middle of the right side
            let along = if q.y <= 0. {
                p.y.abs()
            } else if q.x <= 0. {
                straight.y + quarter + (straight.x - p.x.abs())
            } else {
                straight.y + r * q.y.atan2(q.x)
            };
            let wave = (along / around * count).fract();
            let dash = ((wave - 0.5).abs() - 0.21) * around / count;
            let line = (0.5 - (away.abs() - WIDE / 2.) * K).clamp(0., 1.);
            let gap = (0.5 + dash * K).clamp(0., 1.);
            [255, 255, 255, (line * gap * 255.) as u8]
        })
        .collect();
    picture(whole, data)
}

impl Paint {
    pub fn new(assets: &AssetServer, images: &mut Assets<Image>) -> Self {
        let font = |name: &str| assets.load(format!("fonts/neko-maru/NekoMaru-{name}.ttf"));
        Self {
            bold: font("Bold"),
            medium: font("Medium"),
            dots: images.add(dots()),
            ring: images.add(dashes(Vec2::splat(272.), 136.)),
            logo: assets.load("ui/logo.png"),
        }
    }

    /// Bold words.
    pub fn bold(&self, text: &str, size: f32, hue: Hue) -> impl Bundle + use<> {
        (
            Text::new(text),
            self.writing(true, size, hue),
            Pickable::IGNORE,
        )
    }

    /// Words of the usual weight.
    pub fn text(&self, text: &str, size: f32, hue: Hue) -> impl Bundle + use<> {
        (
            Text::new(text),
            self.writing(false, size, hue),
            Pickable::IGNORE,
        )
    }

    /// How words look, also in a field where the player writes.
    pub fn writing(&self, bold: bool, size: f32, hue: Hue) -> impl Bundle + use<> {
        let font = if bold { &self.bold } else { &self.medium };
        (
            TextFont {
                font: font.into(),
                font_size: size.into(),
                ..default()
            },
            LineHeight::RelativeToFont(1.15),
            TextLayout::no_wrap(),
            TextColor(Color::NONE),
            Ink(hue, 1.),
        )
    }

    pub fn icon(&self, icon: Icon, size: f32, hue: Hue) -> impl Bundle + use<> {
        (
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.,
                ..default()
            },
            Text::new(icon.letter()),
            TextFont {
                font: (&self.bold).into(),
                font_size: size.into(),
                ..default()
            },
            LineHeight::RelativeToFont(1.),
            TextLayout::no_wrap(),
            TextColor(Color::NONE),
            Ink(hue, 1.),
            Pickable::IGNORE,
        )
    }

    /// Dots on a page. They are the first child, everything else lies on them.
    pub fn dots(&self) -> impl Bundle + use<> {
        (
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode {
                image: self.dots.clone(),
                image_mode: NodeImageMode::Tiled {
                    tile_x: true,
                    tile_y: true,
                    stretch_value: 0.5,
                },
                color: Color::NONE,
                ..default()
            },
            Ink(Hue::Word, 0.13),
            Pickable::IGNORE,
        )
    }

    /// Paws for the evening: `full` of three.
    pub fn paws(&self, p: &mut ChildSpawnerCommands, full: u8, size: f32, hue: Hue, empty: Hue) {
        p.spawn(row(size * 0.22)).with_children(|p| {
            for i in 0..3 {
                let mut paw = p.spawn(self.icon(Icon::Paw, size, hue));
                if i >= full {
                    paw.insert(Ink(empty, 0.24));
                }
            }
        });
    }

    /// A key of the keyboard.
    pub fn key(&self, p: &mut ChildSpawnerCommands, name: &str) {
        self.key_on(p, name, Hue::Deep, 1.);
    }

    /// The same on a coloured sticker.
    pub fn key_on(&self, p: &mut ChildSpawnerCommands, name: &str, hue: Hue, solid: f32) {
        p.spawn((
            Node {
                min_width: px(30),
                height: px(30),
                padding: UiRect::axes(px(8), px(0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(9)),
                flex_shrink: 0.,
                ..default()
            },
            Skin(hue, solid),
            BackgroundColor(Color::NONE),
            BoxShadow::new(shade(0.22), px(0), px(2), px(0), px(0)),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn(self.bold(name, 17., hue.ink()));
        });
    }
}

pub fn shade(alpha: f32) -> Color {
    Color::srgba(0.13, 0.09, 0.13, alpha)
}

/// The surface of a page. Its form is in the node of the caller.
pub fn page() -> impl Bundle {
    (
        Skin(Hue::Paper, 1.),
        BackgroundColor(Color::NONE),
        BoxShadow(vec![
            ShadowStyle {
                color: shade(0.30),
                x_offset: px(0),
                y_offset: px(18),
                spread_radius: px(0),
                blur_radius: px(34),
            },
            ShadowStyle {
                color: shade(0.34),
                x_offset: px(0),
                y_offset: px(5),
                spread_radius: px(0),
                blur_radius: px(0),
            },
        ]),
    )
}

/// Things side by side.
pub fn row(gap: f32) -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            column_gap: px(gap),
            ..default()
        },
        Pickable::IGNORE,
    )
}

pub fn column(gap: f32) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(gap),
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// Pushes its neighbours apart.
pub fn space() -> impl Bundle {
    (
        Node {
            flex_grow: 1.,
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// Something that can be pressed: a sticker with a cut edge, or a line printed on the page.
#[derive(Clone, Copy)]
pub struct Cut {
    pub fill: Hue,
    pub round: f32,
    /// How crooked it was stuck on, degrees.
    pub tilt: f32,
    pub edge: f32,
}

pub fn sticker(fill: Hue, round: f32, tilt: f32) -> Cut {
    Cut {
        fill,
        round,
        tilt,
        edge: 6.,
    }
}

/// No edge and no shadow; a shade of the paper appears under the pointer.
pub fn printed(round: f32) -> Cut {
    Cut {
        fill: Hue::Deep,
        round,
        tilt: 0.,
        edge: 0.,
    }
}

/// A number that follows its goal like something on a spring.
#[derive(Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    fn step(&mut self, goal: f32, stiff: f32, damp: f32, dt: f32) {
        self.speed += ((goal - self.at) * stiff - self.speed * damp) * dt;
        self.at += self.speed * dt;
    }

    fn calm(&self, goal: f32) -> bool {
        (self.at - goal).abs() < 0.002 && self.speed.abs() < 0.02
    }
}

/// The visible part of a button. The button itself never moves, or its lower edge would flicker under the pointer.
#[derive(Component)]
pub struct Body {
    cut: Cut,
    /// 1 = lifted by the pointer, -1 = pressed against the page.
    lift: Spring,
    /// 0 = not there yet, 1 = stuck on.
    stuck: Spring,
    wait: f32,
    drawn: bool,
}

/// The corner that comes off while the sticker is lifted.
#[derive(Component)]
pub struct Peel;

/// The paint of a sticker, inside of its white edge.
#[derive(Component)]
pub struct Painted;

/// The two sheets of a sticker: the white one is whole and the painted one lies on it. A border of the engine would be drawn
/// beside the paint, and the scene would shine through the seam between them like little steps.
/// The node itself keeps a border without a colour, so its content knows its place.
pub fn sheets(p: &mut ChildSpawnerCommands, fill: Hue, round: f32, edge: f32) {
    let sheet = |out: f32, round: f32| Node {
        position_type: PositionType::Absolute,
        left: px(-out),
        right: px(-out),
        top: px(-out),
        bottom: px(-out),
        border_radius: BorderRadius::all(px(round)),
        ..default()
    };
    p.spawn((
        sheet(edge, round),
        Skin(Hue::Cut, 1.),
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
    ));
    p.spawn((
        Painted,
        sheet(0., (round - edge).max(0.)),
        Skin(fill, 1.),
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
    ));
}

/// Tells a printed line that it is the chosen one, and which colour it has then.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Chosen(pub Option<Hue>);

/// Spawns a button. Outside things of `node` (place, size, margins) go to the button, inside things (padding, gaps) to its body.
pub fn button<'a>(
    p: &'a mut ChildSpawnerCommands,
    node: Node,
    cut: Cut,
    name: impl Into<String>,
    wait: f32,
    inside: impl FnOnce(&mut ChildSpawnerCommands),
) -> EntityCommands<'a> {
    let outer = Node {
        display: Display::Flex,
        position_type: node.position_type,
        left: node.left,
        right: node.right,
        top: node.top,
        bottom: node.bottom,
        width: node.width,
        height: node.height,
        min_width: node.min_width,
        margin: node.margin,
        flex_shrink: 0.,
        flex_grow: node.flex_grow,
        ..default()
    };
    let inner = Node {
        flex_grow: 1.,
        padding: node.padding,
        column_gap: node.column_gap,
        row_gap: node.row_gap,
        flex_direction: node.flex_direction,
        align_items: node.align_items,
        justify_content: node.justify_content,
        border: UiRect::all(px(cut.edge)),
        border_radius: BorderRadius::all(px(cut.round)),
        ..default()
    };
    let mut it = p.spawn((
        outer,
        Button,
        Hovered::default(),
        TabIndex(0),
        Name::new(name.into()),
    ));
    it.with_children(|p| {
        let mut body = p.spawn((
            Body {
                cut,
                lift: Spring::default(),
                stuck: Spring::default(),
                wait,
                drawn: false,
            },
            inner,
            UiTransform::from_scale(Vec2::ZERO),
            // the paint of a sticker is on its own sheet
            Skin(cut.fill, 0.),
            BackgroundColor(Color::NONE),
            Outline::new(px(4), px(3), Color::NONE),
            Pickable::IGNORE,
        ));
        if cut.edge > 0. {
            body.insert(BoxShadow(vec![]));
        }
        body.with_children(|p| {
            if cut.edge > 0. {
                sheets(p, cut.fill, cut.round, cut.edge);
            }
            inside(p);
            if cut.edge > 0. {
                p.spawn((
                    Peel,
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(-cut.edge - 1.),
                        bottom: px(-cut.edge - 1.),
                        width: px(0),
                        height: px(0),
                        border_radius: BorderRadius::new(px(13), px(0), px(cut.round), px(0)),
                        ..default()
                    },
                    BackgroundGradient::from(LinearGradient::new(
                        std::f32::consts::FRAC_PI_4 * 3.,
                        vec![
                            ColorStop::percent(Color::srgb(1., 0.995, 0.97), 46),
                            ColorStop::percent(Color::srgb(0.89, 0.81, 0.67), 52),
                        ],
                    )),
                    BoxShadow::new(shade(0.22), px(-2), px(-2), px(0), px(5)),
                    Pickable::IGNORE,
                ));
            }
        });
    });
    it
}

/// A crooked sticker would have a jagged edge: a breath of the same paper around it makes the line smooth.
const SOFT_EDGE: ShadowStyle = ShadowStyle {
    color: Color::srgb(1., 0.98, 0.93),
    x_offset: Val::Px(0.),
    y_offset: Val::Px(0.),
    spread_radius: Val::Px(0.2),
    blur_radius: Val::Px(1.3),
};

const STIFF: f32 = 520.;
const DAMP: f32 = 22.;

/// Buttons are alive: they lift under the pointer, slap when pressed, and are stuck on one after another when a page opens.
pub fn live(
    time: Res<Time<Real>>,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    buttons: Query<
        (
            Entity,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            Option<&Chosen>,
        ),
        With<Button>,
    >,
    mut bodies: Query<(
        &ChildOf,
        &Children,
        &mut Body,
        &mut UiTransform,
        &mut Skin,
        &mut Outline,
        Option<&mut BoxShadow>,
    )>,
    mut peels: Query<&mut Node, With<Peel>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (parent, children, mut body, mut place, mut skin, mut ring, shadow) in &mut bodies {
        let Ok((e, hovered, pressed, off, chosen)) = buttons.get(parent.0) else {
            continue;
        };
        let focused = visible.0 && focus.get() == Some(e);
        let ring_color = if focused {
            CUSTARD.now(1.)
        } else {
            Color::NONE
        };
        if ring.color != ring_color {
            ring.color = ring_color;
        }
        let cut = body.cut;
        let goal = match (off, pressed, hovered.0 || focused) {
            (true, ..) => 0.,
            (_, true, _) => -1.,
            (_, _, true) => 1.,
            _ => 0.,
        };
        if cut.edge == 0. {
            let solid = match (chosen, goal > 0., goal < 0.) {
                (Some(Chosen(Some(_))), ..) => 1.,
                (_, true, _) => 0.62,
                (_, _, true) => 1.,
                _ => 0.,
            };
            let fill = chosen.and_then(|c| c.0).unwrap_or(cut.fill);
            skin.set_if_neq(Skin(fill, solid));
        }
        if body.drawn && body.lift.calm(goal) && body.stuck.calm(1.) {
            continue;
        }
        let body = &mut *body;
        body.wait -= dt;
        // small steps, so a slow frame does not make the springs jump
        for _ in 0..4 {
            let press = if goal < 0. { 3. } else { 1. };
            body.lift
                .step(goal, STIFF * press, DAMP * press.sqrt(), dt / 4.);
            if body.wait <= 0. {
                body.stuck.step(1., 420., 23., dt / 4.);
            }
        }
        body.drawn = true;
        let (up, down) = (body.lift.at.max(0.), (-body.lift.at).max(0.));
        let stuck = body.stuck.at;
        let sticks = f32::from(u8::from(cut.edge > 0.));
        // a printed line only gives way a little
        let grow = 1. + 0.03 * up * sticks;
        let squash = Vec2::new(1. + 0.02 * down, 1. - 0.09 * down) * (0.4 + 0.6 * sticks)
            + 0.6 * (1. - sticks);
        let turn = cut.tilt - 1.6 * up * sticks + (1. - stuck) * 9. * sticks;
        place.set_if_neq(UiTransform {
            translation: Val2::px(0., (-6. * up + 3. * down) * sticks),
            scale: grow * squash * stuck.max(0.),
            rotation: Rot2::degrees(turn),
        });
        if let Some(mut shadow) = shadow {
            let high = 1. + 2. * up - 0.9 * down;
            shadow.0 = vec![
                ShadowStyle {
                    color: shade(0.24),
                    x_offset: px(0),
                    y_offset: px(8. * high),
                    spread_radius: px(0),
                    blur_radius: px(8. + 7. * high),
                },
                ShadowStyle {
                    color: shade(0.34 - 0.16 * up),
                    x_offset: px(0),
                    y_offset: px(4. * high),
                    spread_radius: px(0),
                    blur_radius: px(0),
                },
                SOFT_EDGE,
            ];
        }
        let fold = px((26. * body.lift.at).max(0.).round());
        for child in children {
            if let Ok(mut node) = peels.get_mut(*child)
                && node.width != fold
            {
                (node.width, node.height) = (fold, fold);
            }
        }
    }
}

/// Something that lands on the page once and stays: a badge, a label, a cat.
#[derive(Component)]
pub struct Slap {
    tilt: f32,
    wait: f32,
    at: Spring,
    /// Makes a sound when it touches the paper.
    loud: bool,
}

impl Slap {
    pub fn new(tilt: f32, wait: f32, loud: bool) -> (Self, UiTransform) {
        let it = Self {
            tilt,
            wait,
            at: Spring::default(),
            loud,
        };
        (it, UiTransform::from_scale(Vec2::ZERO))
    }
}

pub fn slap(
    time: Res<Time<Real>>,
    mut things: Query<(&mut Slap, &mut UiTransform)>,
    mut sounds: MessageWriter<Sound>,
) {
    let dt = time.delta_secs().min(0.05);
    for (mut slap, mut place) in &mut things {
        if slap.at.calm(1.) {
            continue;
        }
        let slap = &mut *slap;
        slap.wait -= dt;
        if slap.wait > 0. {
            continue;
        }
        for _ in 0..4 {
            slap.at.step(1., 330., 19., dt / 4.);
        }
        if slap.loud && slap.at.at > 0.9 {
            slap.loud = false;
            sounds.write(Sound::Click);
        }
        // comes from above: big at first, then flat on the paper
        let far = 1. - slap.at.at;
        *place = UiTransform {
            translation: Val2::ZERO,
            scale: Vec2::splat((1. + 0.55 * far).max(0.) * (slap.at.at * 5.).clamp(0., 1.)),
            rotation: Rot2::degrees(slap.tilt + far * 14.),
        };
    }
}

/// A page that comes from behind the edge of the window.
#[derive(Component)]
pub struct SlideIn(Spring, f32);

impl SlideIn {
    pub fn from(far: f32) -> (Self, UiTransform) {
        let place = UiTransform::from_translation(Val2::px(far, 0.));
        (Self(Spring::default(), far), place)
    }
}

pub fn slide_in(time: Res<Time<Real>>, mut pages: Query<(&mut SlideIn, &mut UiTransform)>) {
    let dt = time.delta_secs().min(0.05);
    for (mut page, mut place) in &mut pages {
        if page.0.calm(1.) {
            continue;
        }
        for _ in 0..4 {
            // it stops softly and never shows what is behind its edge
            page.0.step(1., 190., 27., dt / 4.);
        }
        let left = (1. - page.0.at).max(0.) * page.1;
        place.translation = Val2::px(left, 0.);
    }
}

/// Colours of everything that follows the light, and of whatever has just appeared.
pub fn follow_sky(
    sky: Res<Sky>,
    mut skins: Query<(Ref<Skin>, &mut BackgroundColor)>,
    mut words: Query<(Ref<Ink>, &mut TextColor)>,
    mut pictures: Query<(Ref<Ink>, &mut ImageNode), Without<TextColor>>,
    mut stuck: ResMut<Assets<Stuck>>,
    mut last: Local<Option<f32>>,
) {
    let light = sky.paper();
    let all = last.replace(light) != Some(light);
    let color = |hue: Hue, solid: f32| hue.now(light).with_alpha(solid);
    for (skin, mut to) in &mut skins {
        if all || skin.is_changed() {
            to.0 = color(skin.0, skin.1);
        }
    }
    for (ink, mut to) in &mut words {
        if all || ink.is_changed() {
            to.0 = color(ink.0, ink.1);
        }
    }
    for (ink, mut to) in &mut pictures {
        if all || ink.is_changed() {
            to.color = color(ink.0, ink.1);
        }
    }
    if all {
        let cut = Hue::Cut.now(light).to_linear().to_vec4();
        for (_, look) in stuck.iter_mut() {
            look.look.cut = cut;
        }
    }
}

/// The picture of a cat with a white edge around it, `wide` pixels from side to side.
pub fn cat_sticker(
    gallery: &Gallery,
    stuck: &mut Assets<Stuck>,
    cat: usize,
    wide: f32,
) -> impl Bundle + use<> {
    let place = Gallery::place(cat);
    let whole = gallery.size;
    // a little air around the cat, for the edge and the shadow
    let air = 0.07;
    let tall = wide * place.height() / place.width();
    let material = stuck.add(Stuck {
        look: StuckLook {
            place: Vec4::new(
                place.min.x / whole.x,
                place.min.y / whole.y,
                place.width() / whole.x,
                place.height() / whole.y,
            ),
            cut: Hue::Cut.now(1.).to_linear().to_vec4(),
            form: Vec4::new(air, 4.5 / wide, tall / wide, 0.),
        },
        picture: gallery.picture.clone(),
    });
    (
        Node {
            width: px(wide * (1. + 2. * air)),
            height: px(tall * (1. + 2. * air)),
            flex_shrink: 0.,
            ..default()
        },
        MaterialNode(material),
        Pickable::IGNORE,
    )
}

/// The empty place where a sticker will be.
pub fn ghost(images: &mut Assets<Image>, size: Vec2, round: f32) -> impl Bundle + use<> {
    (
        Node {
            width: px(size.x),
            height: px(size.y),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            ..default()
        },
        ImageNode {
            image: images.add(dashes(size, round)),
            color: Color::NONE,
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        Ink(Hue::Word, 0.30),
    )
}
