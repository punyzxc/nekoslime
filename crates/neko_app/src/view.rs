//! One camera for every place: over the table it is slanted or straight from above, in the room it sits before the cushion.
use crate::{
    Screen, atlas::Atlas, hand::Mouse, place::Shot, scene::MainCamera, settings::Prefs,
    stage::Place,
};
use bevy::{post_process::dof::DepthOfField, prelude::*, window::PrimaryWindow};

#[derive(Resource, Default)]
pub struct View {
    /// 0 = slanted, 1 = straight from above, at an even pace.
    top: f32,
    /// 0 = the whole room, 1 = close to the cat of the collection, at an even pace.
    close: f32,
    /// How far the camera is from what it looks at.
    pub distance: f32,
    /// The pointer moves the head a little.
    glance: Vec2,
}

const TURN_TIME: f32 = 0.75;

fn smooth(u: f32) -> f32 {
    u * u * u * (u * (u * 6. - 15.) + 10.)
}

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

impl View {
    /// 0 = slanted, 1 = straight from above.
    pub fn top(&self) -> f32 {
        smooth(self.top)
    }
}

/// The dolly zoom keeps the box the same size while the angle changes.
fn table(u: f32) -> Shot {
    let lens = mix(26f32.ln(), 7f32.ln(), u).exp().to_radians();
    Shot {
        at: [0., 0., 0.20 - 0.10 * u],
        pitch: mix(52., 90., u),
        yaw: 0.,
        lens: lens.to_degrees(),
        distance: 3.28 / (lens / 2.).tan(),
        aspect: 1.62,
        near: 0.4,
        aperture: crate::look::APERTURE * (1. + 40. * u),
    }
}

/// Shots of the places that are described in files.
#[derive(Resource)]
pub struct Shots {
    pub room: Shot,
    /// The collection of cats, in the same room.
    pub cats: Shot,
}

pub fn move_camera(
    time: Res<Time<Real>>,
    prefs: Res<Prefs>,
    screen: Res<State<Screen>>,
    mouse: Res<Mouse>,
    (shots, atlas): (Res<Shots>, Res<Atlas>),
    window: Single<&Window, With<PrimaryWindow>>,
    mut view: ResMut<View>,
    camera: Single<
        (
            &mut Transform,
            &mut Projection,
            &Camera,
            Option<&mut DepthOfField>,
        ),
        With<MainCamera>,
    >,
) {
    let dt = time.delta_secs().min(0.05);
    let step = dt / TURN_TIME;
    view.top = if prefs.top_view {
        (view.top + step).min(1.)
    } else {
        (view.top - step).max(0.)
    };
    let goal = f32::from(u8::from(*screen.get() == Screen::Cats));
    view.close += (goal - view.close).clamp(-step, step);
    let here = Place::of(*screen.get()).unwrap_or(Place::Room);
    let shot = match here {
        Place::Table => table(view.top()),
        Place::Room => shots.room.mix(&shots.cats, smooth(view.close)),
        Place::Isles => atlas.shot(),
    };
    let look = mouse
        .0
        .filter(|_| here != Place::Table)
        .map_or(Vec2::ZERO, |m| {
            (m / window.size().max(Vec2::ONE) * 2. - 1.).clamp(Vec2::NEG_ONE, Vec2::ONE)
        });
    view.glance = view.glance.lerp(look, 1. - (-3. * dt).exp());
    view.distance = shot.distance;

    let (mut place, mut projection, camera, focus) = camera.into_inner();
    let size = camera.logical_viewport_size().unwrap_or(Vec2::new(16., 9.));
    let aspect = size.x / size.y.max(1.);
    let (at, lens) = (Vec3::from(shot.at), shot.lens.to_radians());
    let yaw = shot.yaw.to_radians() + view.glance.x * 0.030;
    let pitch = shot.pitch.to_radians() + view.glance.y * 0.018;
    let round = Quat::from_rotation_y(yaw);
    let up = round * Vec3::new(0., pitch.cos(), -pitch.sin());
    let back = round * Vec3::new(0., pitch.sin(), pitch.cos());
    *place = Transform::from_translation(at + back * shot.distance).looking_at(at, up);
    if here == Place::Isles {
        place.rotate_local_z(atlas.bank());
    }
    if let Projection::Perspective(p) = &mut *projection {
        // a narrow window must still show everything at both sides
        p.fov = 2. * ((lens / 2.).tan() * (shot.aspect / aspect).max(1.)).atan();
        p.aspect_ratio = aspect;
    }
    if let Some(mut focus) = focus {
        focus.focal_distance = shot.distance - shot.near;
        focus.aperture_f_stops = shot.aperture;
    }
}
