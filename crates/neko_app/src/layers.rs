//! Draws the see-through cats. Whoever stands in front of another cat shows it, so the picture is taken again before every layer.
//!
//! The engine makes a layer out of every cat and copies the whole picture each time. Here cats that do not cover each other
//! share a layer, and only the place around a cat is copied. What comes out is the same picture.
use crate::{cats::Cats, collection::Gallery, folk::Folk, materials::JellyMaterial, room::Pals};
use bevy::{
    core_pipeline::{
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::{Core3d, Core3dSystems},
    },
    ecs::schedule::ScheduleCleanupPolicy,
    mesh::MeshTag,
    pbr::{
        ScreenSpaceTransmission, Transmissive3d, ViewTransmissionTexture, main_transmissive_pass_3d,
    },
    prelude::*,
    render::{
        Extract, RenderApp,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        render_phase::ViewSortedRenderPhases,
        render_resource::{
            Extent3d, Origin3d, RenderPassDescriptor, StoreOp, TexelCopyTextureInfo, TextureAspect,
        },
        renderer::{RenderContext, ViewQuery},
        sync_world::MainEntityHashMap,
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
};
use neko_slime::Piece;

/// `HAZE` of `jelly.wesl`: how far a look through the body is spread, for a portrait cat and for a cat of the table.
const HAZE: [f32; 2] = [0.0110, 0.0034];
/// It is spread this much wider from top to bottom.
const DOWN: f32 = 1.7;

/// Where a cat is in the world, and how far around the place behind it one looks through it.
struct Reach {
    boxes: Vec<[Vec3; 2]>,
    /// In parts of the height of the picture.
    haze: f32,
}

impl Reach {
    fn new(piece: &Piece, loaf: bool) -> Self {
        let boxes = piece.reach();
        let all = boxes.iter().fold([Vec3::MAX, Vec3::MIN], |a, b| {
            [a[0].min(b[0]), a[1].max(b[1])]
        });
        // no way through a body is longer than the body
        let way = all[0].distance(all[1]);
        let haze = HAZE[usize::from(!loaf)] * (0.15 + way) * DOWN;
        Self { boxes, haze }
    }
}

#[derive(Resource, Default)]
struct Reaches(MainEntityHashMap<Reach>);

fn extract(
    cats: Extract<Option<Res<Cats>>>,
    pals: Extract<Option<Res<Pals>>>,
    gallery: Extract<Option<Res<Gallery>>>,
    folk: Extract<Option<Res<Folk>>>,
    jellies: Extract<Res<Assets<JellyMaterial>>>,
    bodies: Extract<
        Query<(
            Entity,
            &MeshTag,
            &MeshMaterial3d<JellyMaterial>,
            &ViewVisibility,
        )>,
    >,
    mut reaches: ResMut<Reaches>,
) {
    reaches.0.clear();
    let (Some(cats), Some(pals), Some(gallery), Some(folk)) = (
        cats.as_ref(),
        pals.as_ref(),
        gallery.as_ref(),
        folk.as_ref(),
    ) else {
        return;
    };
    let all = [
        (&cats.buffer, cats.pieces()),
        (&pals.buffer, &pals.pieces[..]),
        (&gallery.buffer, &gallery.pieces[..]),
        (&folk.buffer, &folk.pieces[..]),
    ];
    for (entity, tag, material, seen) in &bodies {
        let Some(material) = jellies.get(material).filter(|_| seen.get()) else {
            continue;
        };
        let look = &material.extension;
        let here = all.iter().find(|(buffer, _)| **buffer == look.pieces);
        if let Some(piece) = here.and_then(|(_, pieces)| pieces.get(tag.value as usize)) {
            reaches
                .0
                .insert(entity.into(), Reach::new(piece, look.loaf));
        }
    }
}

/// A part of the picture in pixels: the first and the last corner.
type Part = [Vec2; 2];

fn meet(a: &Part, b: &Part) -> bool {
    a[0].cmplt(b[1]).all() && b[0].cmplt(a[1]).all()
}

fn wider(part: &Part, by: f32) -> Part {
    [part[0] - by, part[1] + by]
}

/// What a box covers. Nothing if a part of it is behind the camera: then nobody can tell.
fn project([lo, hi]: &[Vec3; 2], clip: &Mat4, size: Vec2) -> Option<Part> {
    let mut part = [Vec2::MAX, Vec2::MIN];
    for i in 0..8 {
        let pick = |bit: u32, a: f32, b: f32| if i >> bit & 1 == 0 { a } else { b };
        let corner = Vec3::new(
            pick(0, lo.x, hi.x),
            pick(1, lo.y, hi.y),
            pick(2, lo.z, hi.z),
        );
        let p = *clip * corner.extend(1.);
        if p.w < 0.01 {
            return None;
        }
        let at = (p.truncate().truncate() / p.w * Vec2::new(0.5, -0.5) + 0.5) * size;
        part = [part[0].min(at), part[1].max(at)];
    }
    Some(part)
}

/// A cat on the picture.
#[derive(Clone, Default)]
struct Shade {
    /// What it covers.
    parts: Vec<Part>,
    /// How far around that it looks.
    haze: f32,
}

impl Shade {
    fn new(reach: Option<&Reach>, clip: &Mat4, size: Vec2) -> Self {
        let parts = reach.and_then(|r| r.boxes.iter().map(|b| project(b, clip, size)).collect());
        Self {
            // whoever is not known may be everywhere
            parts: parts.unwrap_or_else(|| vec![[Vec2::ZERO, size]]),
            // and a little more, because neighbouring pixels are mixed
            haze: reach.map_or(0., |r| r.haze) * size.y + 3.,
        }
    }

    fn sees(&self, other: &Self) -> bool {
        let mut own = self.parts.iter().map(|p| wider(p, self.haze));
        own.any(|a| other.parts.iter().any(|b| meet(&a, b)))
    }

    /// The part of the picture that it needs, in whole pixels.
    fn frame(&self, size: UVec2) -> Option<(UVec2, UVec2)> {
        let all = self.parts.iter().fold([Vec2::MAX, Vec2::MIN], |a, b| {
            [a[0].min(b[0]), a[1].max(b[1])]
        });
        let [lo, hi] = wider(&all, self.haze);
        let lo = lo.max(Vec2::ZERO).floor().as_uvec2();
        let hi = hi.ceil().max(Vec2::ZERO).as_uvec2().min(size);
        (lo.cmplt(hi).all()).then(|| (lo, hi - lo))
    }
}

/// From the farthest cat to the nearest one: the layer of each. It lies above every cat that is seen through it.
fn layers(shades: &[Shade], most: usize) -> Vec<usize> {
    let mut all: Vec<usize> = vec![];
    for (i, shade) in shades.iter().enumerate() {
        let behind = (0..i).filter(|j| shade.sees(&shades[*j]));
        let layer = behind.map(|j| all[j] + 1).max().unwrap_or(0);
        all.push(layer.min(most.max(1) - 1));
    }
    all
}

fn draw(
    world: &World,
    view: ViewQuery<(
        &ExtractedCamera,
        &ExtractedView,
        &ScreenSpaceTransmission,
        &ViewTarget,
        Option<&ViewTransmissionTexture>,
        &ViewDepthStencilTexture,
    )>,
    phases: Res<ViewSortedRenderPhases<Transmissive3d>>,
    reaches: Res<Reaches>,
    mut ctx: RenderContext,
) {
    let entity = view.entity();
    let (camera, eye, settings, target, behind, depth) = view.into_inner();
    let Some(phase) = phases.get(&eye.retained_view_entity) else {
        return;
    };
    let Some(size) = camera
        .physical_target_size
        .filter(|_| !phase.items.is_empty())
    else {
        return;
    };
    let clip = eye
        .clip_from_world
        .unwrap_or_else(|| eye.clip_from_view * eye.world_from_view.to_matrix().inverse());
    let shades: Vec<_> = phase
        .items
        .values()
        .map(|item| {
            let reach = reaches.0.get(&item.entity.1);
            Shade::new(reach, &clip, size.as_vec2())
        })
        .collect();
    let layers = layers(&shades, settings.steps);

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.time_span(ctx.command_encoder(), "jelly");
    for layer in 0..=layers.iter().copied().max().unwrap_or(0) {
        let mine = || (0..shades.len()).filter(|i| layers[*i] == layer);
        if let Some(behind) = behind.filter(|_| settings.steps > 0) {
            for (at, part) in mine().filter_map(|i| shades[i].frame(size)) {
                let of = |texture| TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: Origin3d {
                        x: at.x,
                        y: at.y,
                        z: 0,
                    },
                    aspect: TextureAspect::All,
                };
                ctx.command_encoder().copy_texture_to_texture(
                    of(target.main_texture()),
                    of(&behind.texture),
                    Extent3d {
                        width: part.x,
                        height: part.y,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("jelly"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for i in mine() {
            if let Err(e) = phase.render_range(&mut pass, world, entity, i..i + 1) {
                error!("a cat was not drawn: {e:?}");
            }
        }
    }
    span.end(ctx.command_encoder());
}

pub fn plugin(app: &mut App) {
    let render = app.sub_app_mut(RenderApp);
    let gone = render.remove_systems_in_set(
        Core3d,
        main_transmissive_pass_3d,
        ScheduleCleanupPolicy::RemoveSystemsOnly,
    );
    assert!(
        matches!(gone, Ok(1)),
        "the engine draws see-through things in another way now"
    );
    render
        .init_resource::<Reaches>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Core3d,
            draw.after(main_opaque_pass_3d)
                .before(main_transparent_pass_3d)
                .in_set(Core3dSystems::MainPass),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shade(x: f32, y: f32) -> Shade {
        Shade {
            parts: vec![[Vec2::new(x, y), Vec2::new(x + 10., y + 10.)]],
            haze: 2.,
        }
    }

    #[test]
    fn haze_is_the_same_as_in_the_shader() {
        let text = include_str!("../../../assets/shaders/jelly.wesl");
        let of = |l: &str| {
            let number = l.strip_prefix("const HAZE: f32 = ")?;
            number.split(';').next()?.parse().ok()
        };
        let numbers: Vec<f32> = text.lines().filter_map(of).collect();
        assert_eq!(numbers, HAZE);
    }

    #[test]
    fn a_cat_lies_above_everybody_behind_it_and_shares_a_layer_with_the_others() {
        let row = [
            shade(0., 0.),
            shade(40., 0.),
            shade(8., 5.),
            shade(80., 0.),
            shade(16., 8.),
        ];
        assert_eq!(layers(&row, 8), [0, 0, 1, 0, 2]);
        assert_eq!(layers(&row, 2), [0, 0, 1, 0, 1]);
        // the look through a body goes a little around it
        assert!(shade(11., 0.).sees(&shade(0., 0.)));
        assert!(!shade(13., 0.).sees(&shade(0., 0.)));
    }

    #[test]
    fn only_the_visible_place_around_a_cat_is_copied() {
        let size = UVec2::new(100, 50);
        assert_eq!(
            shade(20., 20.).frame(size),
            Some((UVec2::new(18, 18), UVec2::new(14, 14)))
        );
        assert_eq!(
            shade(-5., 45.).frame(size),
            Some((UVec2::new(0, 43), UVec2::new(7, 7)))
        );
        assert_eq!(shade(-50., 0.).frame(size), None);
        assert_eq!(shade(0., 70.).frame(size), None);
        let nobody_knows = Shade::new(None, &Mat4::IDENTITY, size.as_vec2());
        assert_eq!(nobody_knows.frame(size), Some((UVec2::ZERO, size)));
    }
}
