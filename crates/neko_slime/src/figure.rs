use crate::{Body, Surface, skin};
use glam::{Vec2, Vec3};

/// Nodes of the longest cat: five cells and the four joints between them.
pub const MAX_NODES: usize = 9;
/// How round the inner side of a corner is.
const CORNER: f32 = 0.16;

/// Two neighbouring nodes. `corner` > 0 starts a new arm that meets the previous one with a rounded inner corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub a: usize,
    pub b: usize,
    pub corner: f32,
}

/// The resting shape of a cat in one orientation. The head is node 0 and stands at the origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub nodes: Vec<Vec3>,
    pub links: Vec<Link>,
}

impl Figure {
    /// `cells` are positions of whole cells (x, z), `joints` say which of them hold together.
    pub fn new(cells: &[Vec2], joints: &[(usize, usize)]) -> Self {
        let dir = |j: (usize, usize)| cells[j.1] - cells[j.0];
        let mut nodes: Vec<Vec3> = cells.iter().map(|c| Vec3::new(c.x, 0., c.y)).collect();
        let mut links = vec![];
        for (i, &(a, b)) in joints.iter().enumerate() {
            let middle = nodes.len();
            nodes.push((nodes[a] + nodes[b]) / 2.);
            let turns = joints[..i]
                .iter()
                .any(|&j| dir(j).dot(dir((a, b))).abs() < 0.1);
            links.push(Link {
                a,
                b: middle,
                corner: if turns { CORNER } else { 0. },
            });
            links.push(Link {
                a: middle,
                b,
                corner: 0.,
            });
        }
        assert!(nodes.len() <= MAX_NODES, "the figure is too long");
        Self { nodes, links }
    }

    pub fn cells(&self) -> usize {
        self.nodes.len().div_ceil(2)
    }

    /// Radius around the middle node that holds the whole cat.
    pub fn bound(&self) -> f32 {
        let mid = self.nodes[self.nodes.len() / 2];
        self.nodes
            .iter()
            .map(|n| n.distance(mid))
            .fold(0., f32::max)
            + 0.6
    }

    /// Does the link before `i` run straight into it?
    pub(crate) fn straight(&self, first: usize, second: usize) -> bool {
        let dir = |i: usize| {
            let l = self.links[i];
            (self.nodes[l.b] - self.nodes[l.a]).normalize()
        };
        self.links[second].corner == 0.
            && self.links[first].b == self.links[second].a
            && dir(first).dot(dir(second)) > 0.9
    }

    /// Closed mesh of the resting cat. The shader pulls its vertices onto the moving body.
    pub fn mesh(&self, voxel: f32) -> Surface {
        let body = Body::new(self.clone(), Vec3::ZERO, 0.);
        let pose = body.pose();
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for n in &self.nodes {
            lo = lo.min(*n);
            hi = hi.max(*n);
        }
        skin(
            |p| pose.distance(p),
            lo - Vec3::new(0.62, 0.1, 0.62),
            hi + Vec3::new(0.62, 0.95, 0.62),
            voxel,
        )
    }
}
