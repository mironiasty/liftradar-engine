//! Solid trees and houses, in place of the flat ones: the same shapes, so the two can be compared.
//! The fantasy countryside (fantasy.rs) stands the same way. Ported from the engine's liftModel.ts.

use super::shapes::{Color, Mesh, Shapes, build};

/// Every tree and house is PROP_SIZE units tall with its foot at the origin; an instance's size scales it. The foot
/// goes a little into the ground, so a prop on a slope doesn't float on its low side.
pub const PROP_SIZE: f64 = 12.0;
pub(crate) const SINK: f64 = 2.5;

/// A pine, as the flat one is drawn: a trunk under three tiers, snow on the top two if `snowy`.
fn draw_pine(s: Shapes, snowy: bool) {
    let size = PROP_SIZE;
    let w = size * 0.34;
    let sides = 8;
    s.rod_n([0.0, -SINK, 0.0], [0.0, size * 0.24, 0.0], size * 0.05, "trunk", size * 0.05, 6);
    // Each tier's top and height, as parts of the size, and half its width.
    let tiers: [(f64, f64, f64, Color); 3] = [(0.66, 0.52, w, "pineShade"), (0.84, 0.42, w * 0.78, "pine"), (1.0, 0.34, w * 0.56, "pine")];
    for (top, height, half, color) in tiers {
        let (bottom, peak) = ((top - height) * size, top * size);
        s.lathe([0.0, bottom, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [half, 0.0], [0.0, peak - bottom]], color, sides);
    }
    if !snowy {
        return;
    }
    // A cap on each of the top two tiers, a little wider than the tier where it sits.
    for ((top, height, half, _), from) in [(tiers[2], 0.84), (tiers[1], 0.56)] {
        let (peak, bottom) = (top * size, (top - height) * size);
        let y = from * size;
        let r = ((half * (peak - y)) / (peak - bottom)) * 1.06;
        s.lathe([0.0, y, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [r, 0.0], [0.0, peak - y + 0.25]], "snow", sides);
    }
}

/// A house, as the flat one is drawn: white walls, a window and a door at the front, a pitched roof.
fn draw_house(s: Shapes, roof: Color) {
    let size = PROP_SIZE;
    let w = size * 0.36;
    let depth = size * 0.3;
    let wall = size * 0.48;
    s.bx([-w, -SINK, -depth], [w, wall, depth], "wall", size * 0.03);
    s.bx([-w * 0.35 - size * 0.08, size * 0.17, depth - 0.3], [-w * 0.35 + size * 0.08, size * 0.35, depth + 0.3], "window", 0.2);
    s.bx([w * 0.42 - size * 0.08, 0.0, depth - 0.3], [w * 0.42 + size * 0.08, size * 0.3, depth + 0.3], "deck", 0.2);
    // The roof: its ridge runs front to back, so the front shows the gable, as the flat house does.
    s.prism(&[[-w * 1.4, wall - 0.4], [w * 1.4, wall - 0.4], [0.0, size * 0.92]], -depth - 0.8, depth + 0.8, roof);
}

pub fn pine() -> Mesh {
    build(|s| draw_pine(s, false))
}
pub fn snowy_pine() -> Mesh {
    build(|s| draw_pine(s, true))
}
/// The house with each of the flat houses' three roof colors, by their `shade`: under 0.4, under 0.75, the rest.
pub const HOUSE_ROOFS: [Color; 3] = ["roof", "roofOrange", "roofBrown"];
pub fn house(roof: Color) -> Mesh {
    build(|s| draw_house(s, roof))
}
