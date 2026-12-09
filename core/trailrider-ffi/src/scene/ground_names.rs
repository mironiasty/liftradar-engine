//! The pistes' and lifts' names on the snow for the phones (trailrider_core::ground_text lays them out; their renderers
//! draw them with shared/shaders/ground_text.wgsl): the phone draws the names' characters
//! (`Scene::piste_name_characters`) in its own font into an atlas (GlyphAtlas), `Scene::ground_text` lays them
//! out once, and each frame says how much each size shows (Frame's `ground_ems`, `ground_fades`). A piste or
//! lift with its name on the snow at the sizes shown has no pill.

use super::{LabelKind, ResortFrame};
use trailrider_core::ground_text::{self, Atlas, GroundName, Paint};

/// The phone's font's glyphs for the names on the snow (trailrider_core::ground_text's Atlas), white on
/// transparent: `characters` in a grid of `columns`, each in a cell `cell_w` × `cell_h` pixels, its origin (the
/// baseline's left) `pad_px` in from the cell's left and `baseline_px` down from its top, `em_px` an em;
/// `advances` each's width, ems. `alpha`: the atlas's coverage, a byte a pixel, rows from the top.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GlyphAtlas {
    pub characters: String,
    pub advances: Vec<f32>,
    pub columns: u32,
    pub cell_w: u32,
    pub cell_h: u32,
    pub em_px: f32,
    pub baseline_px: f32,
    pub pad_px: f32,
    pub alpha: Vec<u8>,
}

/// The names on the snow, to upload once: the atlas as a distance field (`field`, RGBA, `width` ×
/// `height`: 0.5 on a glyph's edge, more inside, `spread_px` atlas pixels from it 0 or 1), and `count`
/// glyphs, ground_text::GLYPH_FLOATS f32s each (ground_text.wgsl's instance).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GroundText {
    pub width: u32,
    pub height: u32,
    pub field: Vec<u8>,
    pub spread_px: f32,
    pub em_px: f32,
    pub glyphs: Vec<u8>,
    pub count: u32,
}

/// The names laid out from `atlas`, and for each of `r.labels` at which sizes it's on the snow (a bit each,
/// ground_text::EMS_M's order). None when there's nothing to write.
pub(super) fn ground_text(r: &ResortFrame, atlas: &GlyphAtlas) -> Option<(GroundText, Vec<u8>)> {
    let lines: Vec<(usize, Paint, Vec<[f64; 2]>)> = r
        .labels
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let (paint, line) = match l.kind {
                LabelKind::Piste => (Paint::Piste(l.colour), r.piste_lines[l.line?].as_ref()?),
                LabelKind::Lift => (Paint::Lift, r.lift_lines.get(l.line?)?),
                _ => return None,
            };
            Some((k, paint, line.iter().map(|p| [p[0], p[2]]).collect()))
        })
        .collect();
    let names: Vec<GroundName> =
        lines.iter().map(|(k, paint, line)| GroundName { name: &r.labels[*k].name, paint: *paint, line }).collect();
    let font = Atlas {
        characters: &atlas.characters,
        advances: &atlas.advances,
        columns: atlas.columns,
        cell_w: atlas.cell_w,
        cell_h: atlas.cell_h,
        em_px: atlas.em_px,
        baseline_px: atlas.baseline_px,
        pad_px: atlas.pad_px,
        alpha: &atlas.alpha,
    };
    let laid = ground_text::lay_out(&names, &font)?;
    let mut on_ground = vec![0u8; r.labels.len()];
    for ((k, _, _), bits) in lines.iter().zip(&laid.written) {
        on_ground[*k] = *bits;
    }
    let text = GroundText {
        width: laid.width,
        height: laid.height,
        field: laid.field.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        spread_px: laid.spread_px,
        em_px: atlas.em_px,
        count: (laid.glyphs.len() / ground_text::GLYPH_FLOATS) as u32,
        glyphs: laid.glyphs.iter().flat_map(|v| v.to_le_bytes()).collect(),
    };
    Some((text, on_ground))
}

/// Which labels have no pill: those on the snow at sizes that, all told, show at least half.
pub(super) fn on_ground(ground: &[u8], fades: &[f64; 3]) -> Vec<usize> {
    ground
        .iter()
        .enumerate()
        .filter(|(_, bits)| (0..3).filter(|t| *bits & (1 << t) != 0).map(|t| fades[t]).sum::<f64>() >= 0.5)
        .map(|(k, _)| k)
        .collect()
}
