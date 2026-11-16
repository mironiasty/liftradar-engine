//! The scene a phone draws: what it uploads once (the land, the meshes and where the fixed ones
//! stand, the runs), and each frame's camera, sun, chairs and figures. Put together as
//! web/src/animation/player.ts does; the drawing itself is the phone's.

use crate::kits::{figure_for, lift_look, prop_kit, roof_of};
use crate::look;
use crate::whereabouts::{Hold, Whereabout, Whereabouts};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Mutex;
use trailrider_core::camera::{FOLLOW_PITCH, FOVY, Rig, View, WIDE_PITCH, fit_distance, view_projection};
use trailrider_core::heights::{HeightGrid, raise_flat_land};
use trailrider_core::lift_scene::{LiftStyle, Lifts};
use trailrider_core::look::{cartoon_unit, model_palette, rgb};
use trailrider_core::models::{self, FigurePose, PROP_SIZE};
use trailrider_core::motion::{CYCLE_RATE, HOLD_S, Motion, Pace, Shot, ShotTuning};
use trailrider_core::plan::DayPlan;
use trailrider_core::props::{PisteTest, Prop, scatter_pines, scatter_props};
use trailrider_core::ski::PisteColour;
use trailrider_core::sun::{sun_light, sun_position};
use trailrider_core::terrain_look::terrain_look;
use trailrider_core::{Activity, Day, DayKind, DayMeta};

/// Which world the day is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum World {
    Cartoon,
    Fantasy,
    /// Winter mountains lit as in nature (docs/realistic-plan.md), for ski days only: a ride asked
    /// for in it is drawn as cartoon.
    Realistic,
}

/// What the land is: snow on a ski day, the street map on a ride or a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Ground {
    Snow,
    Street,
}

/// How fast the replay goes: a multiple of real time, or the whole day in a set length.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum PaceSetting {
    Speed { factor: f64 },
    Fixed { seconds: f64 },
}

/// The land: `n` by `n` heights, row by row (row south, column east), `spacing` metres apart,
/// centred on the scene's origin (x east, y up, z south, metres).
#[derive(Debug, Clone, uniffi::Record)]
pub struct Terrain {
    pub n: u32,
    pub spacing: f32,
    /// f32s (see `bytes`).
    pub heights: Vec<u8>,
}

/// One piste on the snow's picture, in its pixels (north up). An area is filled, then edged; a
/// line is drawn edge first, wide, then fill, narrower; both with round joins and caps.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PisteShape {
    /// x, y after each other.
    pub points: Vec<f32>,
    pub area: bool,
    pub fill: u32,
    pub edge: u32,
    pub edge_width: f32,
    pub fill_width: f32,
}

/// A ride's street map, repainted (trailrider-core's `street_map`), and what may stand on each pixel.
#[derive(Debug, Clone)]
pub(crate) struct StreetMap {
    pub size: u32,
    pub rgba: Vec<u8>,
    pub props: Vec<u8>,
}

/// A ride's street map as one picture over the land: `size` by `size` RGBA pixels, row by row from
/// the north-west, over the same square as the pistes' picture. Its alpha is each pixel's distance
/// from land in pixels of the map, up to 255: 0 is land.
#[derive(Debug, Clone, uniffi::Record)]
pub struct StreetPicture {
    pub size: u32,
    pub rgba: Vec<u8>,
}

/// The pistes as one picture over the land: white where there are none, the snow tinted by it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PisteMap {
    pub size: u32,
    /// Easier ones first, so the harder one shows where they overlap.
    pub shapes: Vec<PisteShape>,
}

/// How big a mesh's model unit is: a cartoon unit (the lift's), or the solid props', which
/// matches the flat ones in the wide view and so is known only once the picture's size is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Sizing {
    Lift,
    Prop,
}

/// A mesh drawn where its instances stand: 8 floats each, `x, y, z, yaw, pitch, stretch, size, 0`.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeshLayer {
    pub mesh: String,
    pub sizing: Sizing,
    pub instances: Vec<u8>,
}

/// This frame's instances of a mesh that moves (the chairs), as in MeshLayer, in lift units.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MovingLayer {
    pub mesh: String,
    pub instances: Vec<u8>,
}

/// A run as the trails and grooves read it: its samples among the points, and when it starts.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Run {
    pub offset: u32,
    pub count: u32,
    pub start: f32,
}

/// The day's figure: its mesh, posed on `bones` bones, `height` model units tall at a middling
/// pose, `unit` metres a model unit, `scale` the figure's model units to the lift's.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FigureInfo {
    pub name: String,
    pub mesh: Vec<u8>,
    pub bones: u32,
    pub height: f32,
    pub unit: f32,
    pub scale: f32,
}

/// One frame of the replay.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Frame {
    /// Column-major, for OpenGL's clip space (depth -1 to 1).
    pub view_proj: Vec<f32>,
    /// The same for Metal's, Vulkan's and WebGPU's (depth 0 to 1).
    pub view_proj_unit_depth: Vec<f32>,
    pub eye: Vec<f32>,
    /// Toward the sun, and its light: white at midday, warmer when it's low.
    pub sun_dir: Vec<f32>,
    pub sun_color: Vec<f32>,
    pub fog_near: f32,
    pub fog_far: f32,
    /// Replay seconds since the day's start, as the runs' `start` counts them.
    pub time: f32,
    /// Metres a solid prop's model unit is.
    pub prop_unit: f32,
    /// Half a groove's width in the snow, in metres; 0 on a ride, which has trails instead.
    pub groove_half_m: f32,
    /// Pieces of trail drawn behind each run's head; 0 on a ski day.
    pub trail_count: u32,
    pub chairs: Vec<MovingLayer>,
    /// The figures: `x, y, z, yaw, r, g, b, 0` each, and their bones, 16 floats a bone, column-major.
    pub figures: Vec<u8>,
    pub bones: Vec<u8>,
    /// Where the replay is, in real seconds, of how many, and how much of the day is done.
    pub clip_s: f64,
    pub total_s: f64,
    pub done_fraction: f64,
    pub playing: bool,
    /// The lift or piste the chip names, in `whereabouts()`; -1 for none.
    pub whereabout: i32,
}

struct Live {
    lifts: Lifts,
    motion: Motion,
    rig: Rig,
    /// The user's orbit (no gestures yet: as the web app's starts).
    cam: View,
    wide: View,
    wide_distance: f64,
    prop_unit: f64,
    size: (f64, f64),
    pace: PaceSetting,
    playing: bool,
    seek: Option<f64>,
    /// A set-length replay's pace and shot, for its seconds (and the shot for its aspect).
    fitted: Option<(f64, Pace)>,
    shot: Option<(f64, f64, Shot)>,
    time: f64,
    sway: f64,
    real: f64,
    /// The lift or piste on the chip, held as it plays.
    hold: Hold,
}

/// A day ready to draw. Its getters are for uploading once; `frame` moves it on.
#[derive(uniffi::Object)]
pub struct Scene {
    meta: DayMeta,
    ground: Ground,
    world: World,
    terrain: Terrain,
    terrain_look: Option<Vec<u8>>,
    pistes: Option<PisteMap>,
    street: Option<StreetPicture>,
    layers: Vec<MeshLayer>,
    cables: Vec<f32>,
    points: Vec<f32>,
    runs: Vec<Run>,
    longest_run: usize,
    figure: models::Figure,
    figure_name: &'static str,
    figure_unit: f64,
    jackets: Vec<[f64; 3]>,
    px_m: f64,
    half_m: f64,
    lng_lat: [f64; 2],
    day_start: f64,
    duration: f64,
    places: Whereabouts,
    live: Mutex<Live>,
}

const PISTE_ORDER: [PisteColour; 5] = [PisteColour::Green, PisteColour::Blue, PisteColour::Red, PisteColour::Orange, PisteColour::Black];

fn instance(at: [f64; 3], yaw: f64, pitch: f64, stretch: f64, size: f64) -> [f32; 8] {
    [at[0] as f32, at[1] as f32, at[2] as f32, yaw as f32, pitch as f32, stretch as f32, size as f32, 0.0]
}

/// Each tree and house turned its own way, the same on every load (meshes.ts's `turn`).
fn turn_of([x, _, z]: [f64; 3]) -> f64 {
    (((x * 12.9898 + z * 78.233).sin() * 43758.5453) % 1.0) * PI * 2.0
}

impl Scene {
    pub(crate) fn build(
        day: &Day,
        plan: &DayPlan,
        mut grid: HeightGrid,
        activity: Activity,
        world: World,
        street: Option<StreetMap>,
    ) -> Scene {
        let meta = &day.meta;
        let ride = meta.kind;
        let world = if ride.is_some() && world == World::Realistic { World::Cartoon } else { world };
        let px_m = cartoon_unit(plan.half_m, None);
        if matches!(ride, Some(DayKind::Road | DayKind::Run)) {
            raise_flat_land(&mut grid.heights, look::number(&["rides", "hillScale"]));
        }
        let n = grid.n;
        let terrain = Terrain { n: n as u32, spacing: ((2.0 * plan.half_m) / (n as f64 - 1.0)) as f32, heights: bytes(&grid.heights) };
        let style = LiftStyle { all_kinds: world == World::Realistic, ..LiftStyle::default() };
        let lifts = Lifts::build_styled(
            meta,
            &plan.samples,
            &day.altitude,
            plan.centre,
            plan.ground_scale,
            grid.clone(),
            plan.day_start,
            px_m,
            1,
            style,
        );
        let motion = Motion::build(meta, plan, grid.clone(), &lifts, px_m);

        // A ski day's pines, clear of the pistes; a ride's trees and houses where its street map has
        // forest and towns (none without the map).
        let pistes_half = plan.half_m / plan.ground_scale;
        let piste_px = look::number(&["pistes", "mapPx"]);
        let street = street.filter(|_| ride.is_some());
        let props: Vec<Prop> = if ride.is_some() {
            street.as_ref().map_or_else(Vec::new, |map| {
                scatter_props(&grid, motion.points(), &map.props, map.size as usize, plan.ground_scale, px_m, motion.view_yaw)
            })
        } else {
            let test = meta
                .pistes
                .as_ref()
                .filter(|p| !p.is_empty())
                .map(|pistes| PisteTest::new(pistes, plan.centre, plan.ground_scale, (2.0 * plan.half_m) / piste_px));
            let paths = lifts.paths();
            scatter_pines(&grid, motion.points(), &paths, plan.ground_scale, px_m, motion.view_yaw, test.as_ref())
        };

        let mut layers: BTreeMap<(&'static str, bool), Vec<f32>> = BTreeMap::new();
        let mut put = |mesh: &'static str, prop: bool, inst: [f32; 8]| layers.entry((mesh, prop)).or_default().extend(inst);
        if ride.is_none() {
            let cable_height = look::number(&["lift3d", "cableHeight"]);
            for pylon in &lifts.pylons {
                let stretch = (pylon.top[1] - pylon.foot[1]) / px_m - cable_height;
                put(lift_look(pylon.kind, pylon.variant, world).pylon, false, instance(pylon.top, pylon.yaw, pylon.pitch, stretch, 1.0));
            }
            for station in &lifts.stations {
                let kit = lift_look(station.kind, station.variant, world);
                let mesh = if station.middle { kit.middle_station } else { kit.station };
                put(mesh, false, instance(station.at, station.yaw, station.pitch.unwrap_or(0.0), 0.0, 1.0));
            }
        }
        let kit = prop_kit(world);
        for prop in &props {
            let mesh = match prop.shade() {
                Some(shade) if prop.is_house() => kit.houses[roof_of(shade)],
                _ if ride.is_some() => kit.tree,
                _ => kit.snowy_tree,
            };
            put(mesh, true, instance(prop.foot, turn_of(prop.foot), 0.0, 0.0, prop.size / PROP_SIZE));
        }
        // The realistic map's texture over the land, from its heights and where its trees stand.
        let terrain_look = (world == World::Realistic).then(|| {
            let trees: Vec<[f64; 2]> = props.iter().filter(|p| !p.is_house()).map(|p| [p.foot[0], p.foot[2]]).collect();
            terrain_look(&grid.heights, n, 2.0 * plan.half_m, &trees)
        });
        let layers = layers
            .into_iter()
            .map(|((mesh, prop), instances)| MeshLayer {
                mesh: mesh.to_owned(),
                sizing: if prop { Sizing::Prop } else { Sizing::Lift },
                instances: bytes(&instances),
            })
            .collect();

        let pistes = meta.pistes.as_ref().filter(|p| !p.is_empty() && ride.is_none()).map(|pistes| {
            let size = piste_px;
            let px = size / (2.0 * pistes_half);
            let [cx, cy] = plan.centre;
            let flat = |points: &[[f64; 2]]| -> Vec<f32> {
                points.iter().flat_map(|[x, y]| [((x - cx + pistes_half) * px) as f32, ((y - cy + pistes_half) * px) as f32]).collect()
            };
            let width = (look::number(&["pistes", "widthM"]) / plan.ground_scale) * px;
            let edge_by = look::number(&["pistes", "edge"]);
            let shared_by = look::number(&["pistes", "sharedEdge"]);
            let colour = |c: PisteColour| look::color(&["pistes", c.as_str()]);
            let darker = |[r, g, b]: [f64; 3], by: f64| [r * by, g * by, b * by];
            let mut sorted: Vec<_> = pistes.iter().collect();
            sorted.sort_by_key(|p| PISTE_ORDER.iter().position(|&c| c == p.colour));
            let mut shapes = Vec::new();
            for piste in sorted {
                let fill = colour(piste.colour);
                let edge = match piste.also {
                    Some(also) => darker(colour(also), shared_by),
                    None => darker(fill, edge_by),
                };
                let shared = piste.also.is_some();
                if let Some(areas) = &piste.areas {
                    for ring in areas {
                        shapes.push(PisteShape {
                            points: flat(ring),
                            area: true,
                            fill: look::argb(fill),
                            edge: look::argb(edge),
                            edge_width: (width * if shared { 0.25 } else { 0.08 }).max(1.0) as f32,
                            fill_width: 0.0,
                        });
                    }
                } else if let Some(line) = &piste.line {
                    shapes.push(PisteShape {
                        points: flat(line),
                        area: false,
                        fill: look::argb(fill),
                        edge: look::argb(edge),
                        edge_width: (width * if shared { 1.3 } else { 1.0 }).max(2.0) as f32,
                        fill_width: (width * 0.84 * if shared { 0.85 } else { 1.0 }).max(1.0) as f32,
                    });
                }
            }
            PisteMap { size: size as u32, shapes }
        });

        let figure_name = figure_for(activity, ride, world);
        let figure = models::figure(figure_name).expect("every sport has a figure");
        let figure_unit = if ride.is_some() { px_m.min(look::number(&["rides", "riderMaxM"])) } else { px_m };
        let jackets = match ride {
            Some(DayKind::Road) => vec![look::color(&["rides", "road", "jacket"])],
            Some(DayKind::Mountain) => vec![look::color(&["rides", "mountain", "jacket"])],
            _ => vec![look::color(&["skierLook", "torso"])],
        };
        let summary = motion.summary();
        let runs = summary.packed.iter().map(|r| Run { offset: r.offset as u32, count: r.count as u32, start: r.start as f32 }).collect();
        let longest_run = summary.longest_run;
        let duration = motion.duration;
        let wide = View { target: [0.0, motion.mean_y, 0.0], distance: plan.half_m * 2.5, yaw: motion.view_yaw, pitch: WIDE_PITCH };
        let cam = View { target: wide.target, distance: 0.0, yaw: 0.0, pitch: FOLLOW_PITCH };
        Scene {
            meta: meta.clone(),
            ground: if ride.is_some() { Ground::Street } else { Ground::Snow },
            world,
            terrain,
            terrain_look,
            pistes,
            street: street.map(|map| StreetPicture { size: map.size, rgba: map.rgba }),
            layers,
            cables: if ride.is_some() { Vec::new() } else { lifts.cable_segments.clone() },
            points: motion.points().to_vec(),
            runs,
            longest_run,
            figure,
            figure_name,
            figure_unit,
            jackets,
            px_m,
            half_m: plan.half_m,
            lng_lat: plan.lng_lat,
            day_start: plan.day_start,
            duration,
            live: Mutex::new(Live {
                lifts,
                motion,
                rig: Rig::new(),
                cam,
                wide,
                wide_distance: 0.0,
                prop_unit: px_m,
                size: (0.0, 0.0),
                pace: PaceSetting::Fixed { seconds: 45.0 },
                playing: true,
                seek: None,
                fitted: None,
                shot: None,
                time: 0.0,
                sway: 0.0,
                real: 0.0,
                hold: Hold::default(),
            }),
            places: Whereabouts::default(),
        }
    }

    /// With the lifts and pistes a ski day was on, for the chip over the video.
    pub(crate) fn with_places(mut self, places: Whereabouts) -> Scene {
        self.places = places;
        self
    }

    fn live(&self) -> std::sync::MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Light direction and color for the land: low sun is warmer and casts long shadows (sun.ts).
/// A WebGPU-style matrix (depth 0 to 1) for OpenGL's clip space (depth -1 to 1).
fn for_gl(m: [f64; 16]) -> Vec<f32> {
    let mut out = m;
    for c in 0..4 {
        out[c * 4 + 2] = 2.0 * m[c * 4 + 2] - m[c * 4 + 3];
    }
    out.iter().map(|&v| v as f32).collect()
}

fn eye_of(v: &View) -> [f64; 3] {
    [
        v.target[0] + v.distance * v.pitch.cos() * v.yaw.sin(),
        v.target[1] + v.distance * v.pitch.sin(),
        v.target[2] + v.distance * v.pitch.cos() * v.yaw.cos(),
    ]
}

fn f32s(v: [f64; 3]) -> Vec<f32> {
    v.iter().map(|&x| x as f32).collect()
}

#[uniffi::export]
impl Scene {
    pub fn ground(&self) -> Ground {
        self.ground
    }

    pub fn world(&self) -> World {
        self.world
    }

    pub fn terrain(&self) -> Terrain {
        self.terrain.clone()
    }

    /// The realistic map's texture over the land, `n` × `n` RGBA8 for the terrain's `n` (texel i, j
    /// over the land's ((i + 0.5) / n, (j + 0.5) / n)): openness to the sky, hollows close by and
    /// wider around, forest density (core/trailrider-core/src/terrain_look.rs). None in other worlds.
    pub fn terrain_look(&self) -> Option<Vec<u8>> {
        self.terrain_look.clone()
    }

    pub fn pistes(&self) -> Option<PisteMap> {
        self.pistes.clone()
    }

    /// A ride's street map, if it was provided; none on a ski day.
    pub fn street_map(&self) -> Option<StreetPicture> {
        self.street.clone()
    }

    /// The meshes that stand still: pylons, stations, trees and houses.
    pub fn layers(&self) -> Vec<MeshLayer> {
        self.layers.clone()
    }

    /// Every mesh `frame`'s chairs can name, so they can all be uploaded at the start.
    pub fn chair_meshes(&self) -> Vec<String> {
        let live = self.live();
        let mut names: Vec<String> = Vec::new();
        for kind in live.lifts.kinds() {
            let kit = lift_look(kind.kind, kind.variant, self.world);
            names.extend([kit.chair.to_owned(), kit.ridden_chair.to_owned()]);
        }
        names
    }

    /// A model's vertices, 16 floats each, three a triangle: position and stretch, normal and
    /// bone, color (r, g, b) and tint, outline direction and 0. Empty for a name it doesn't build.
    pub fn mesh(&self, name: String) -> Vec<u8> {
        models::mesh(&name).map(|m| bytes(&painted(m.data))).unwrap_or_default()
    }

    /// `mesh` with less detail, in the same layout, for where it's only a few pixels on screen:
    /// the same size, colors and outline, a fraction of the vertices.
    pub fn far_mesh(&self, name: String) -> Vec<u8> {
        models::far_mesh(&name).map(|m| bytes(&painted(m.data))).unwrap_or_default()
    }

    /// The lifts' cables: two points a straight piece, `x, y, z, 0` each.
    pub fn cables(&self) -> Vec<u8> {
        bytes(&self.cables)
    }

    /// The cable's color in this world.
    pub fn cable_color(&self) -> Vec<f32> {
        f32s(if self.world == World::Fantasy { look::color(&["fantasyMap", "rope"]) } else { look::color(&["lift", "cable"]) })
    }

    /// The runs' samples on the land, `x, y, z, km/h` each.
    pub fn points(&self) -> Vec<u8> {
        bytes(&self.points)
    }

    pub fn runs(&self) -> Vec<Run> {
        self.runs.clone()
    }

    /// The pieces of trail behind each run's head, most: what a ride draws a frame.
    pub fn longest_run(&self) -> u32 {
        self.longest_run as u32
    }

    /// Seconds between samples.
    pub fn sample_s(&self) -> f32 {
        self.meta.sample_s as f32
    }

    pub fn figure(&self) -> FigureInfo {
        FigureInfo {
            name: self.figure_name.to_owned(),
            mesh: bytes(&painted(self.figure.mesh.data.clone())),
            bones: self.figure.bones as u32,
            height: self.figure.height as f32,
            unit: self.figure_unit as f32,
            scale: look::number(&["skierMesh", "scale"]) as f32,
        }
    }

    /// Metres a lift's model unit is.
    pub fn lift_unit(&self) -> f32 {
        self.px_m as f32
    }

    pub fn set_pace(&self, pace: PaceSetting) {
        self.live().pace = pace;
    }

    pub fn set_playing(&self, playing: bool) {
        self.live().playing = playing;
    }

    /// Jumps to a fraction of the replay, 0 to 1.
    pub fn seek(&self, fraction: f64) {
        self.live().seek = Some(fraction.clamp(0.0, 1.0));
    }

    /// The next frame, `dt` real seconds after the last, in a picture `width` by `height` (in the
    /// sizes the look's pixels mean: density-independent pixels).
    /// The lifts and pistes `Frame::whereabout` names, none unless a ski day was recognised.
    pub fn whereabouts(&self) -> Vec<Whereabout> {
        self.places.list.clone()
    }

    pub fn frame(&self, dt: f64, width: f64, height: f64) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        let figure_scale = look::number(&["figureScale"]);
        let mut guard = self.live();
        let live = &mut *guard;
        let (w, h) = (width.max(1.0), height.max(1.0));
        if live.size != (w, h) {
            // The wide view pulled back until the whole day fits; solid props then match the flat
            // ones' size in it. The orbit starts as close as the follow camera comes.
            let first = live.wide_distance == 0.0;
            live.wide.distance = fit_distance(&live.wide, &live.motion.framed, w, h);
            live.wide_distance = live.wide.distance;
            live.prop_unit = (figure_scale * live.wide_distance * (FOVY / 2.0).tan() * 2.0) / h;
            if first {
                live.cam.distance = (live.wide_distance * figure_scale) / look::number(&["toon", "followZoom"]);
            }
            live.size = (w, h);
            live.shot = None;
        }
        live.real += dt;

        let quick_seconds = match live.pace {
            PaceSetting::Fixed { seconds } => Some(seconds),
            PaceSetting::Speed { .. } => None,
        };
        let factor = match live.pace {
            PaceSetting::Speed { factor } => factor,
            PaceSetting::Fixed { .. } => 1.0,
        };
        if let Some(seconds) = quick_seconds
            && live.fitted.as_ref().is_none_or(|(s, _)| *s != seconds)
        {
            live.fitted = Some((seconds, live.motion.pace(&live.lifts, seconds)));
            live.shot = None;
        }
        let quick = quick_seconds.and(live.fitted.as_ref().map(|(_, p)| p));
        let total_s = match (quick, quick_seconds) {
            (Some(pace), Some(seconds)) => pace.total + Motion::hold_of(seconds),
            _ => self.duration / factor + HOLD_S,
        };
        let clip_of = |t: f64| quick.map_or(t / factor, |p| p.clip_at(t));
        let time_of = |clip: f64| quick.map_or(clip * factor, |p| p.time_at(clip));
        let mut time = live.time;
        if let Some(fraction) = live.seek.take() {
            time = time_of(fraction * total_s);
        }
        if live.playing {
            live.sway += dt;
            time = time_of(clip_of(time) + dt);
            if clip_of(time) > total_s {
                time = 0.0;
            }
        }
        let t = time.min(self.duration);
        let rate = quick.map_or(factor, |p| p.rate_at(t));
        let clip_now = clip_of(time).min(total_s);
        let quick_total = quick.map(|p| p.total);
        live.time = time;

        let view = match (quick_seconds, quick_total) {
            (Some(seconds), Some(quick_total)) => {
                let aspect = w / h;
                if live.shot.as_ref().is_none_or(|(s, a, _)| *s != seconds || *a != aspect) {
                    let pace = &live.fitted.as_ref().expect("fitted above").1;
                    live.shot = Some((seconds, aspect, live.motion.shot(&live.lifts, pace, aspect, ShotTuning::default())));
                }
                let clip = live.fitted.as_ref().expect("fitted above").1.clip_at(t);
                let shot = live.shot.as_ref().expect("made above").2.at(clip);
                let (cam, wide) = (live.cam, live.wide);
                live.rig.planned(&cam, &wide, &shot, clip, quick_total, dt)
            }
            _ => {
                let (at, heading) = live.motion.followed(&live.lifts, t);
                let cam = live.cam;
                live.rig.follow(&cam, at, heading, dt)
            }
        };

        // The chairs, each kind's empty ones and the one you ride.
        let sway = live.sway;
        let mut chairs: BTreeMap<&'static str, Vec<f32>> = BTreeMap::new();
        if self.ground == Ground::Snow {
            for chair in live.lifts.place_chairs(t, 0, sway, true, if live.playing { dt } else { 0.0 }) {
                let kit = lift_look(chair.kind, chair.variant, self.world);
                let mesh = if chair.occupied { kit.ridden_chair } else { kit.chair };
                chairs.entry(mesh).or_default().extend(instance(chair.at, chair.yaw, chair.pitch, chair.stretch.unwrap_or(0.0), 1.0));
            }
        }

        // The figures, each posed by the core, in their day's jacket.
        let cycle = live.real * CYCLE_RATE;
        let placed = live.motion.place_figures(&live.lifts, t, dt, rate, cycle);
        let bones = self.figure.bones;
        let mut figures = Vec::with_capacity(placed.len() * 8);
        let mut bone_data = vec![0.0f32; placed.len() * bones * 16];
        for (k, f) in placed.iter().enumerate() {
            let tint = self.jackets[f.day.unwrap_or(0) % self.jackets.len()];
            figures.extend([
                f.at[0] as f32,
                f.at[1] as f32,
                f.at[2] as f32,
                f.pose.yaw as f32,
                tint[0] as f32,
                tint[1] as f32,
                tint[2] as f32,
                0.0,
            ]);
            let turn = (f.pose.body - f.pose.yaw).sin().atan2((f.pose.body - f.pose.yaw).cos());
            let pose = FigurePose { crouch: f.pose.crouch.clamp(0.0, 1.0), lean: f.pose.lean, turn, slope: f.pose.pitch, phase: f.phase };
            self.figure.pose(&pose, &mut bone_data[k * bones * 16..(k + 1) * bones * 16]);
        }

        let [lng, lat] = self.lng_lat;
        let sun = sun_position(&self.meta.date, lat, lng, self.day_start + t, f64::from(self.meta.utc_offset_s) / 3600.0);
        let (sun_dir, sun_color) = sun.map_or(([0.0, 1.0, 0.0], [1.0, 1.0, 1.0]), |s| {
            let light = sun_light(s.elevation, s.azimuth);
            (light.dir, light.color)
        });
        let ride = self.ground == Ground::Street;
        let groove =
            if ride { 0.0 } else { look::number(&["toon", "trackHalfPx"]) * self.px_m * (view.distance / live.wide_distance).sqrt() };
        Frame {
            view_proj: for_gl(view_projection(&view, w / h)),
            view_proj_unit_depth: view_projection(&view, w / h).iter().map(|&v| v as f32).collect(),
            eye: f32s(eye_of(&view)),
            sun_dir: f32s(sun_dir),
            sun_color: f32s(sun_color),
            fog_near: (live.wide.distance * trailrider_core::look::look().shading.fog_near) as f32,
            fog_far: (live.wide.distance * trailrider_core::look::look().shading.fog_far) as f32,
            time: t as f32,
            prop_unit: live.prop_unit as f32,
            groove_half_m: groove as f32,
            trail_count: if ride { self.longest_run as u32 } else { 0 },
            chairs: chairs
                .into_iter()
                .map(|(mesh, instances)| MovingLayer { mesh: mesh.to_owned(), instances: bytes(&instances) })
                .collect(),
            figures: bytes(&figures),
            bones: bytes(&bone_data),
            clip_s: clip_now,
            total_s,
            done_fraction: live.motion.done_at(t),
            playing: live.playing,
            whereabout: {
                let (sample, playing) = (live.motion.sample_at(t), live.playing);
                live.hold.at(&self.places, sample, playing, clip_now * 1000.0)
            },
        }
    }

    /// Half the side of the land, in metres.
    pub fn half_m(&self) -> f32 {
        self.half_m as f32
    }
}

/// Floats as the GPU takes them: f32s, little-endian, one after the other. Big arrays cross to
/// the phones this way, not as lists of boxed numbers.
fn bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A mesh's vertices with each palette index replaced by its color (models.ts's `painted`).
fn painted(mut data: Vec<f32>) -> Vec<f32> {
    let palette: Vec<[f64; 3]> = model_palette().iter().map(|(_, hex)| rgb(hex).expect("checked when read")).collect();
    for vertex in data.as_chunks_mut::<{ models::MESH_FLOATS }>().0 {
        let [r, g, b] = palette[vertex[8] as usize];
        vertex[8] = r as f32;
        vertex[9] = g as f32;
        vertex[10] = b as f32;
    }
    data
}
