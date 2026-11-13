//! The body parts every figure shares, each drawn in its bone's frame: y along the bone from its
//! joint, z the front. The posed figures and the rider on the chair are built from them, so all of
//! them are the same person. Ported from the engine's parts.ts.

use super::shapes::{Color, Part, Shapes};
use crate::math::Vec3;
use std::f64::consts::PI;

pub const SHIN: f64 = 5.4;
pub const THIGH: f64 = 5.4;
pub const TORSO: f64 = 6.0;
pub const UPPER_ARM: f64 = 3.4;
pub const FOREARM: f64 = 3.8; // short and chunky
pub const SHOULDER: Vec3 = [2.7, 5.0, 0.0]; // on the torso, from the hip, the left one at -x

/// A limb along +y from its joint, `length` long, rounded at the far end.
pub fn limb(s: Shapes, length: f64, r0: f64, r1: f64, color: Color) {
    s.rod_to([0.0, 0.0, 0.0], [0.0, length, 0.0], r0, color, r1);
    s.ball([0.0, length, 0.0], r1, color);
}

/// The hips, in shorts or trousers. Drawn with the torso's bone, from the hip.
pub fn hips(s: Shapes, color: Color) {
    s.ball([0.0, 0.0, -0.2], 2.8, color);
}

/// The torso, in the figure's jacket or shirt (a tint part), from the hip.
pub fn torso(s: Shapes) {
    s.rod_n([0.0, 0.6, 0.0], [0.0, 5.4, 0.0], 2.9, "torso", 3.1, 12);
    s.ball([0.0, 5.4, 0.0], 3.1, "torso");
}

/// The middle every figure shares: hips in `leg` and the (tinted) torso on the torso bone, and a
/// head of `kind` on the head bone.
pub fn trunk(torso_bone: usize, head_bone: usize, leg: Color, kind: Head) -> [Part<'static>; 3] {
    [Part::new(torso_bone, move |s| hips(s, leg)), Part::tinted(torso_bone, torso), Part::new(head_bone, move |s| head(s, kind))]
}

/// What a figure's parts are made of, in each world. The fantasy figures are the same figures with
/// the same parts, each swapped for its counterpart here, and nothing added: the mapping stays one
/// to one. Heads go the same way, every helmet or headband becoming the hood.
#[derive(Clone, Copy, Debug)]
pub struct Dress {
    pub ski: Color,
    pub boot: Color,
    pub leg: Color,
    pub shin: Color,
    pub glove: Color,
    pub pole: Color,
    pub basket: Color,
    pub shoe: Color,
    pub board: Color,
    pub fantasy: bool,
    /// The realistic map's grown-up body (real_figures.rs) rather than the cartoon one.
    pub realistic: bool,
}

pub const MODERN: Dress = Dress {
    ski: "ski",
    boot: "gear",
    leg: "leg",
    shin: "skin",
    glove: "gear",
    pole: "pole",
    basket: "gear",
    shoe: "shoe",
    board: "board",
    fantasy: false,
    realistic: false,
};

pub const FANTASY: Dress = Dress {
    ski: "woodSki",
    boot: "boot",
    leg: "trousers",
    shin: "trousers",
    glove: "glove",
    pole: "staff",
    basket: "glove",
    shoe: "boot",
    board: "woodSki",
    fantasy: true,
    realistic: false,
};

/// The realistic map's skier on a lift, dressed as on the slope (real_figures.rs).
pub const REAL: Dress = Dress {
    ski: "realSki",
    boot: "realBoot",
    leg: "realTrousers",
    shin: "realTrousers",
    glove: "realGlove",
    pole: "realPole",
    basket: "realGlove",
    shoe: "realBoot",
    board: "realBoard",
    fantasy: false,
    realistic: true,
};

impl Dress {
    /// A skier's head in this world.
    pub fn helmet(&self) -> Head {
        if self.fantasy { Head::Hood } else { Head::Helmet }
    }
}

/// A head: `Helmet` a ski helmet that comes down at the back, so from behind it hides the face;
/// `Bike` a bike helmet with a white stripe and slim glasses; `Band` dark hair under a pink
/// headband, with slim glasses; `FullFace` a mountain biker's helmet round the whole head, with a
/// chin guard, a peak, and big goggles in the opening; `Hood` the fantasy figures' hood, deep,
/// pointed at the back, its rim round the face, with eyes where the lenses were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Helmet,
    Bike,
    Band,
    FullFace,
    Hood,
}

/// A round face from the neck, with blue lenses in a dark frame, under `kind`.
pub fn head(s: Shapes, kind: Head) {
    s.rod([0.0, -0.5, 0.0], [0.0, 2.0, 0.2], 1.2, "skin");
    let (y, z) = (4.2, 0.6);
    s.ball([0.0, y, z], 3.0, "skin");
    match kind {
        Head::Hood => {
            s.lathe([0.0, -0.6, -0.2], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.4, 0.0], [3.1, 1.4], [0.0, 1.4]], "hood", 14); // the cowl round the neck
            s.ball_n([0.0, y + 0.35, z - 0.7], 3.6, "hood", PI * 0.72, 14);
            s.rod_n([0.0, y + 2.4, z - 2.4], [0.0, y + 1.2, z - 5.0], 1.5, "hood", 0.3, 8); // the point, hanging back
            for side in [-1.0, 1.0] {
                s.bx([side * 2.75 - 0.4, y - 2.6, z + 0.2], [side * 2.75 + 0.4, y + 2.2, z + 2.4], "hood", 0.4); // the rim round the face
                s.ball_n([side * 1.05, y + 0.1, z + 2.75], 0.42, "eye", PI, 8);
            }
            s.bx([-2.75, y + 1.9, z + 0.4], [2.75, y + 2.7, z + 2.6], "hood", 0.4);
            return;
        }
        Head::Helmet => {
            s.ball_n([0.0, y + 0.2, z - 0.4], 3.45, "helmet", PI * 0.68, 12);
            s.bx([-2.4, y - 1.5, z + 1.8], [2.4, y + 0.2, z + 3.45], "gear", 0.6);
            s.bx([-2.0, y - 1.2, z + 3.0], [2.0, y - 0.1, z + 3.6], "lens", 0.4);
            return;
        }
        Head::FullFace => {
            // The shell sits back, so the face only shows in front, where the goggles cover it.
            s.ball_n([0.0, y + 0.1, z - 0.55], 3.55, "mtbHelmet", PI, 14);
            s.bx([-2.3, y - 3.3, z + 1.2], [2.3, y - 1.25, z + 3.75], "mtbHelmet", 1.0); // the chin guard
            s.bx([-1.1, y - 2.6, z + 3.5], [1.1, y - 1.8, z + 3.9], "gear", 0.3); // its vent
            s.bx_tilt([-2.7, y + 2.1, z + 1.2], [2.7, y + 2.55, z + 4.7], "mtbHelmet", 0.25, 0.28); // the peak
            s.bx([-2.7, y - 1.3, z + 2.2], [2.7, y + 1.1, z + 3.75], "gear", 0.7);
            s.bx([-2.25, y - 0.95, z + 3.3], [2.25, y + 0.75, z + 3.95], "lens", 0.5);
            return;
        }
        Head::Bike => {
            s.ball_n([0.0, y + 0.4, z - 0.5], 3.5, "helmet", PI * 0.55, 12);
            s.bx([-0.55, y + 3.1, z - 2.6], [0.55, y + 3.75, z + 1.6], "snow", 0.3); // the stripe along the top
        }
        Head::Band => {
            s.ball_n([0.0, y + 0.1, z - 0.3], 3.15, "helmet", PI * 0.6, 12);
            s.lathe([0.0, y + 0.8, z - 0.1], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.22, 0.0], [3.22, 0.65], [0.0, 0.65]], "pole", 16);
        }
    }
    s.bx([-2.4, y - 0.9, z + 2.0], [2.4, y + 0.15, z + 3.35], "gear", 0.45);
    s.bx([-2.0, y - 0.65, z + 2.95], [2.0, y - 0.05, z + 3.5], "lens", 0.25);
}
