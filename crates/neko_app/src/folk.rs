//! Cats of the islands: whoever has been helped home lives on a cushion there, and the favourite one walks over the stones to the chosen level.
use crate::{
    Screen,
    atlas::Atlas,
    cats::{dye, jelly},
    game::{Act, Game, Library},
    isles::Raised,
    look,
    materials::JellyMaterial,
    place::Float,
    props,
    room::{BIG, portrait_size},
    settings::Prefs,
    sky::Sky,
    sound::{Little, Sound},
    stage::Travel,
    ui::toast::Toast,
};
use bevy::{
    camera::visibility::NoFrustumCulling, light::NotShadowCaster, mesh::MeshTag, prelude::*,
    render::storage::ShaderBuffer,
};
use neko_content::{CatDef, Content};
use neko_slime::{Dice, Loaf, Piece};
use std::collections::VecDeque;

/// How big they are against the cats of the room.
const SMALL: f32 = 0.205;
/// The walker is a little bigger: it is the one to look at.
const WALKER: f32 = 0.225;
const FALL: f32 = 5.2;

fn body() -> Loaf {
    BIG.scaled(SMALL)
}

/// The jelly of one small body: how it crouches, stretches, leans and shivers.
struct Puppet {
    foot: Vec3,
    /// Height, 1 = at rest, and its speed.
    tall: Vec2,
    /// How far the top is from its place, and its speed.
    lean: Vec2,
    sway: Vec2,
    live: f32,
    jump: Option<Jump>,
}

#[derive(Clone, Copy)]
struct Jump {
    from: Vec3,
    to: Vec3,
    high: f32,
    /// Seconds to gather strength.
    crouch: f32,
    long: f32,
    age: f32,
    flying: bool,
}

impl Puppet {
    fn new(foot: Vec3) -> Self {
        Self {
            foot,
            tall: Vec2::X,
            lean: Vec2::ZERO,
            sway: Vec2::ZERO,
            live: 0.,
            jump: None,
        }
    }

    fn leap(&mut self, to: Vec3, high: f32, crouch: f32, hurry: f32) {
        self.jump = Some(Jump {
            from: self.foot,
            to,
            high,
            crouch: crouch / hurry,
            long: (8. * high / FALL).sqrt() / hurry,
            age: 0.,
            flying: false,
        });
    }

    fn poke(&mut self) {
        self.tall.y -= 4.2;
        self.live = 1.;
    }

    /// One step of its life. Returns what is heard.
    fn step(&mut self, rest: f32, dt: f32) -> Option<Little> {
        self.live *= (-2.6 * dt).exp();
        let (mut goal, mut stiff, mut damp) = (rest, 260., 11.);
        let mut speed = Vec3::ZERO;
        let mut heard = None;
        if let Some(jump) = &mut self.jump {
            jump.age += dt;
            let u = (jump.age - jump.crouch) / jump.long;
            let way = jump.to - jump.from;
            if u < 0. {
                goal = 0.62;
                (stiff, damp) = (1100., 44.);
            } else if u < 1. {
                if !jump.flying {
                    jump.flying = true;
                    self.tall.y = 4.5;
                    heard = Some(Little::Hop);
                }
                self.foot = jump.from + way * u + Vec3::Y * 4. * jump.high * u * (1. - u);
                speed = way / jump.long;
                let up = (4. * jump.high * (1. - 2. * u) + way.y) / jump.long;
                goal = 1. + 0.10 * up.abs().min(2.4);
                (stiff, damp) = (520., 26.);
            } else {
                let deep = (4. * jump.high - way.y).max(0.1) / jump.long;
                self.foot = jump.to;
                self.tall = Vec2::new(0.94, (-5.0 * deep).max(-9.));
                self.live = 1.;
                self.lean.y += way.x * 1.0;
                self.sway.y += way.z * 1.0;
                self.jump = None;
                return Some(Little::Land);
            }
        }
        self.tall.y += ((goal - self.tall.x) * stiff - self.tall.y * damp) * dt;
        self.tall.x = (self.tall.x + self.tall.y * dt).clamp(0.45, 1.40);
        // the top stays behind when the foot runs away
        for (lean, speed) in [(&mut self.lean, speed.x), (&mut self.sway, speed.z)] {
            let lag = (-0.016 * speed).clamp(-0.035, 0.035);
            lean.y += ((lag - lean.x) * 170. - lean.y * 7.) * dt;
            lean.x = (lean.x + lean.y * dt).clamp(-0.06, 0.06);
        }
        heard
    }
}

/// How somebody looks.
struct Look {
    cat: usize,
    size: f32,
    color: Vec4,
    eyes: [f32; 2],
    mouth: f32,
    mark: f32,
    trim: Vec4,
}

impl Look {
    fn new(cat: usize, def: &CatDef, size: f32) -> Self {
        let size = size * (0.55 + 0.45 * portrait_size(def)) / SMALL;
        let color = dye(def.portrait);
        let f = &def.face;
        Self {
            cat,
            size,
            color,
            eyes: f.eyes.map(f32::from),
            mouth: f32::from(f.mouth),
            mark: f32::from(f.mark),
            trim: Vec4::new(f.spacing, f.height, f.size * 1.12, 1.5),
        }
    }
}

/// Everything that is the same for all of them in this frame.
struct Hour {
    time: f32,
    day: f32,
    bubbles: bool,
}

fn pose(
    piece: &mut Piece,
    it: &Puppet,
    look: &Look,
    up: Vec3,
    seed: f32,
    asleep: bool,
    hour: &Hour,
) {
    let loaf = body();
    piece.set_loaf(&loaf, look.size, seed);
    let (tall, girth) = (it.tall.x, it.tall.x.powf(-0.5).min(1.36));
    let foot = it.foot + up;
    piece.set_body(foot, tall, Vec2::new(it.lean.x, it.sway.x), girth, it.live);
    piece.tilt(0.02 * (hour.time * 0.8 + seed).sin());
    let (moon, sun) = (look::ISLES_MOON, look::ISLES_SUN);
    piece.set_light(moon.0.lerp(sun.0, hour.day), moon.1.lerp(sun.1, hour.day));
    // light goes a short way through such a small body, and by day the bright grass shines through it
    let dense = look::ISLES_DENSE.0.lerp(look::ISLES_DENSE.1, hour.day);
    piece.color = look.color * Vec4::new(1., 1., 1., dense);
    let eyes = if asleep { [2.; 2] } else { look.eyes };
    piece.look = Vec4::new(
        eyes[0],
        eyes[1],
        if asleep { 0. } else { look.mouth },
        look.mark,
    );
    piece.trim = look.trim;
    let blink = (hour.time + seed * 1.7) % 3.9 < 0.12;
    piece.face.y = if it.tall.x < 0.74 {
        2.
    } else if blink {
        1.
    } else {
        0.
    };
    piece.face.z = hour.time;
    let k = look.size;
    let inside = [
        (Vec3::new(-0.085, 0.060, 0.045), 0.0150),
        (Vec3::new(0.092, 0.055, 0.040), 0.0105),
        (Vec3::new(0.030, 0.135, 0.030), 0.0070),
    ];
    for (to, (at, r)) in piece.bubbles.iter_mut().zip(inside) {
        let at = at * k * Vec3::new(girth, tall, girth);
        *to = (foot + at).extend(if hour.bubbles { r * k } else { 0. });
    }
}

/// Somebody who lives on an island.
struct Resident {
    level: usize,
    /// The island it lives on and its seat there.
    isle: usize,
    seat: Vec3,
    look: Look,
    it: Puppet,
    here: bool,
    /// Seconds until it moves by itself, or until it comes.
    next: f32,
}

#[derive(Resource)]
pub struct Folk {
    pub pieces: Vec<Piece>,
    pub buffer: Handle<ShaderBuffer>,
    all: Vec<Resident>,
    walker: Puppet,
    walker_look: Option<Look>,
    /// Where the walker stands, and the stones it still has to touch.
    stands: Option<(usize, usize)>,
    way: VecDeque<Vec3>,
    floats: Vec<Float>,
    dice: Dice,
}

/// Which place in the buffer a body takes.
#[derive(Component)]
pub struct Small(usize);

/// Who lives where a level was: one of its guests, everybody only once if it is possible. `walker` already walks over the stones.
pub fn mascots(content: &Content, levels: &[usize], walker: usize) -> Vec<usize> {
    let mut used = vec![];
    for (i, level) in levels.iter().enumerate() {
        let guests = &content.levels[*level].guests;
        let all = || guests.iter().map(|g| g.cat).filter(|c| *c != walker);
        let fresh = all().find(|c| !used.contains(c));
        let any = || all().nth(i % all().count().max(1));
        used.push(fresh.or_else(any).unwrap_or(guests[0].cat));
    }
    used
}

/// A cat sits a little into its cushion.
const SINK: f32 = 0.012;

impl Folk {
    pub fn new(
        buffers: &mut Assets<ShaderBuffer>,
        content: &Content,
        game: &Game,
        atlas: &Atlas,
    ) -> Self {
        let mut all = vec![];
        for (i, isle) in atlas.isles.iter().enumerate() {
            for (level, seat) in isle.levels.iter().zip(&isle.seats) {
                let seat = *seat - Vec3::Y * SINK;
                all.push(Resident {
                    level: *level,
                    isle: i,
                    seat,
                    look: Look::new(0, &content.cats[0], SMALL),
                    it: Puppet::new(seat),
                    // whoever came on another evening already lives here
                    here: game.progress(content, *level).solved,
                    next: 0.,
                });
            }
        }
        let pieces = vec![Piece::nobody(); all.len() + 1];
        Self {
            buffer: buffers.add(ShaderBuffer::from(
                bytemuck::cast_slice::<_, [f32; 4]>(&pieces).to_vec(),
            )),
            pieces,
            all,
            walker: Puppet::new(Vec3::ZERO),
            walker_look: None,
            stands: None,
            way: VecDeque::new(),
            floats: atlas.isles.iter().map(|i| i.float.clone()).collect(),
            dice: Dice(0x15_1E5),
        }
    }

    pub fn spawn(
        &self,
        commands: &mut Commands,
        root: Entity,
        meshes: &mut Assets<Mesh>,
        jellies: &mut Assets<JellyMaterial>,
    ) {
        let mesh = meshes.add(props::cat(body().mesh(0.0125)));
        let material = jellies.add(jelly(&self.buffer, true));
        for i in 0..self.pieces.len() {
            commands.spawn((
                Small(i),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                MeshTag::new(i as u32),
                Transform::default(),
                Visibility::Hidden,
                NoFrustumCulling,
                NotShadowCaster,
                ChildOf(root),
            ));
        }
    }

    /// The map opens: whoever was helped home since the last time comes now, one after another.
    /// Returns the levels of the newcomers.
    fn gather(&mut self, content: &Content, game: &Game) -> Vec<usize> {
        let mut new = vec![];
        let mut wait = 1.5;
        for one in &mut self.all {
            let home = game.progress(content, one.level).solved;
            if home && !one.here {
                one.it = Puppet::new(one.seat + Vec3::new(0.75, 1.5, 0.5));
                one.next = -wait;
                wait += 0.35;
                new.push(one.level);
            } else {
                one.it = Puppet::new(one.seat);
                one.next = 2. + 9. * self.dice.roll();
            }
            one.here = home;
        }
        new
    }

    /// Who lives on the cushion of a level: its number among the cats, if it has come already.
    pub fn who(&self, level: usize) -> Option<usize> {
        let one = self.all.iter().find(|r| r.level == level && r.here);
        one.map(|r| r.look.cat)
    }

    /// Somebody touched the cat of this level.
    pub fn poke(&mut self, level: usize) -> bool {
        let one = self.all.iter_mut().find(|r| r.level == level && r.here);
        one.is_some_and(|r| {
            r.it.poke();
            true
        })
    }
}

/// A chosen cat is glad.
pub fn greet(
    mut acts: MessageReader<Act>,
    atlas: Res<Atlas>,
    mut folk: ResMut<Folk>,
    mut sounds: MessageWriter<Sound>,
) {
    for act in acts.read() {
        if let Act::Stop(stop) = act
            && let Some(level) = atlas.isle().and_then(|i| i.levels.get(usize::from(*stop)))
            && folk.poke(*level)
        {
            sounds.write(Sound::Press);
        }
    }
}

/// The map opens.
pub fn gather(
    library: Res<Library>,
    game: Res<Game>,
    mut folk: ResMut<Folk>,
    mut atlas: ResMut<Atlas>,
    travel: Res<Travel>,
    mut toasts: MessageWriter<Toast>,
    mut told: Local<bool>,
) {
    atlas.arrive(game.upcoming(&library), travel.from == Some(Screen::Play));
    let folk = &mut *folk;
    let new = folk.gather(&library, &game);
    let cat = game.profile.pair(&library).0;
    if folk.walker_look.as_ref().is_none_or(|l| l.cat != cat) {
        folk.walker_look = Some(Look::new(cat, &library.cats[cat], WALKER));
        for (i, isle) in atlas.isles.iter().enumerate() {
            let homes = folk.all.iter_mut().filter(|r| r.isle == i);
            for (one, cat) in homes.zip(mascots(&library, &isle.levels, cat)) {
                one.look = Look::new(cat, &library.cats[cat], SMALL);
            }
        }
    }
    // says what the cats on the cushions mean, in the moment when one of them comes
    let names = new.iter().filter_map(|level| folk.who(*level));
    let names = names.map(|cat| game.profile.name_of(&library.cats[cat]));
    let names = names.collect::<Vec<_>>();
    match names.as_slice() {
        // nobody to speak about: how to look around, once in an evening
        [] if !*told => {
            *told = true;
            let hint = "Потяни мышью, чтобы осмотреться. Колесо приближает";
            toasts.write(Toast::new(hint));
        }
        [] => {}
        [one] => {
            toasts.write(Toast::new(format!("{one} поселяется на острове")));
        }
        many => {
            let who = many.join(", ");
            toasts.write(Toast::new(format!("На острове поселяются: {who}")));
        }
    }
    // it already waits at its stone, and the last level shows where it comes from
    let isle = atlas.near;
    let stops = &atlas.isles[isle].stops;
    let last = atlas.isles[isle]
        .levels
        .iter()
        .position(|l| *l == game.level);
    let from = last.unwrap_or(atlas.stop);
    if let Some(stop) = stops.get(from) {
        folk.walker = Puppet::new(*stop);
        folk.stands = Some((isle, from));
        folk.way.clear();
    }
}

pub fn live(
    time: Res<Time>,
    (sky, prefs, travel): (Res<Sky>, Res<Prefs>, Res<Travel>),
    (atlas, raised): (Res<Atlas>, Res<Raised>),
    (library, game): (Res<Library>, Res<Game>),
    mut folk: ResMut<Folk>,
    mut bodies: Query<(&Small, &mut Transform, &mut Visibility)>,
    mut sounds: MessageWriter<Sound>,
    mut dived: Local<bool>,
) {
    let folk = &mut *folk;
    let hour = Hour {
        time: time.elapsed_secs(),
        day: sky.day(),
        bubbles: prefs.video.bubbles,
    };
    let dt = time.delta_secs().min(0.05);
    let asleep = hour.day < 0.35;
    let up: Vec<_> = folk
        .floats
        .iter()
        .map(|f| f.now(hour.time, &raised))
        .collect();
    let mut heard = |what: Little, near: f32| {
        sounds.write(Sound::Little { what, near });
    };

    // the walker comes along to another island where somebody waits for it
    if let (Some((isle, _)), Some(at)) = (folk.stands, atlas.at)
        && isle != at
        && atlas.arrived()
        && atlas.awake(at, |l| game.is_open(&library, l))
    {
        let stone = atlas.isles[at].stops[atlas.stop];
        folk.way.clear();
        folk.walker = Puppet::new(stone + Vec3::new(-0.8, 1.6, 0.6));
        folk.walker.leap(stone, 0.5, 0., 1.);
        folk.stands = Some((at, atlas.stop));
    }
    // the walker follows the choice, stone by stone
    if let Some((isle, stop)) = folk.stands
        && atlas.at == Some(isle)
        && stop != atlas.stop
        && atlas.arrived()
    {
        let stops = &atlas.isles[isle].stops;
        let step = |i: usize| stops[i];
        if stop < atlas.stop {
            folk.way.extend((stop + 1..=atlas.stop).map(step));
        } else {
            folk.way.extend((atlas.stop..stop).rev().map(step));
        }
        folk.stands = Some((isle, atlas.stop));
    }
    // it jumps for joy when the level opens
    if travel.to_level() && !*dived && folk.way.is_empty() && folk.walker.jump.is_none() {
        let foot = folk.walker.foot;
        folk.walker.leap(foot, 0.22, 0.10, 1.);
    }
    *dived = travel.to_level();
    if folk.walker.jump.is_none()
        && let Some(to) = folk.way.pop_front()
    {
        let hurry = 1. + 0.22 * folk.way.len() as f32;
        folk.walker.leap(to, 0.24, 0.09, hurry.min(2.4));
    }
    let steps = 4;
    let part = dt / steps as f32;
    let breath = |seed: f32, slow: f32| 1. + 0.018 * (hour.time * slow + seed * 2.1).sin();
    for _ in 0..steps {
        if let Some(what) = folk.walker.step(breath(0.3, 2.6), part) {
            heard(what, 0.85);
        }
    }
    if let (Some((isle, _)), Some(look)) = (folk.stands, &folk.walker_look) {
        let last = folk.pieces.len() - 1;
        pose(
            &mut folk.pieces[last],
            &folk.walker,
            look,
            up[isle],
            4.4,
            false,
            &hour,
        );
    }

    for (i, one) in folk.all.iter_mut().enumerate() {
        if !one.here {
            continue;
        }
        let seed = i as f32 * 1.37;
        if one.next < 0. {
            // on its way home
            one.next += dt;
            if one.next >= 0. {
                one.it.leap(one.seat, 0.55, 0., 1.);
                one.next = 6. + 9. * folk.dice.roll();
            }
        } else if one.it.jump.is_none() && !asleep {
            one.next -= dt;
            if one.next <= 0. {
                one.next = 5. + 11. * folk.dice.roll();
                if folk.dice.roll() < 0.5 {
                    one.it.leap(one.seat, 0.075, 0.12, 1.);
                } else {
                    one.it.lean.y += 0.55 * (folk.dice.roll() - 0.5).signum();
                    one.it.live = 0.6;
                }
            }
        }
        let slow = if asleep { 1.1 } else { 2.1 };
        for _ in 0..steps {
            let what = one.it.step(breath(seed, slow), part);
            // only a cat that comes home is heard, not everybody who stretches
            if what == Some(Little::Land) && one.it.tall.y < -8. {
                heard(Little::Land, 1.);
                heard(Little::Mew, 0.7);
            }
        }
        pose(
            &mut folk.pieces[i],
            &one.it,
            &one.look,
            up[one.isle],
            seed,
            asleep,
            &hour,
        );
    }

    for (small, mut place, mut visible) in &mut bodies {
        let one = folk.all.get(small.0);
        // whoever is still on the way waits above the clouds
        let shown = one.map_or(folk.stands.is_some(), |r| r.here && r.next >= 0.);
        visible.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // cats are drawn from the farthest to the nearest one
        place.translation = one.map_or(folk.walker.foot, |r| r.it.foot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leap_ends_exactly_on_its_stone() {
        for hurry in [1., 1.7, 2.4] {
            let mut it = Puppet::new(Vec3::ZERO);
            let to = Vec3::new(0.7, 0.05, -0.2);
            it.leap(to, 0.24, 0.09, hurry);
            let (mut hops, mut lands, mut highest) = (0, 0, 0f32);
            for _ in 0..480 {
                match it.step(1., 1. / 240.) {
                    Some(Little::Hop) => hops += 1,
                    Some(Little::Land) => lands += 1,
                    _ => {}
                }
                highest = highest.max(it.foot.y);
                assert!((0.45..=1.40).contains(&it.tall.x));
            }
            assert_eq!((hops, lands, it.foot), (1, 1, to));
            assert!((0.2..0.32).contains(&highest), "{highest}");
            assert!((it.tall.x - 1.).abs() < 0.02, "it never calms down");
        }
    }
}
