//! The scene a phone draws: what it uploads once (the land, the meshes and where the fixed ones
//! stand, the runs), and each frame's camera, sun, chairs and figures. Put together as
//! web/src/animation/player.ts does; the drawing itself is the phone's.

use crate::kits::{figure_for, lift_look, prop_kit, roof_of};
use crate::look;
use crate::whereabouts::{Hold, Whereabout, Whereabouts};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Mutex;

mod ground_names;
mod route;
use ground_names::{GlyphAtlas, GroundText};
pub use route::{
    LegKind, RouteAnswer, RouteEndOnScreen, RouteFrom, RouteHardest, RouteKind, RouteLeg, RouteLift, RouteOptions, RouteProblem, RouteWay,
};
use trailrider_core::camera::{FOLLOW_PITCH, FOVY, Rig, View, WIDE_PITCH, best_resort_view, fit_distance, view_projection};
use trailrider_core::heights::{HeightGrid, raise_flat_land};
use trailrider_core::lift_scene::{LiftStyle, Lifts, STATION_UNKNOWN, Station};
use trailrider_core::look::{cartoon_unit, model_palette, rgb};
use trailrider_core::models::{self, FigurePose, PROP_SIZE};
use trailrider_core::motion::{CYCLE_RATE, HOLD_S, Motion, Pace, Shot, ShotTuning};
use trailrider_core::plan::DayPlan;
use trailrider_core::props::{PisteTest, Prop, scatter_pines, scatter_props};
use trailrider_core::ski::{LiftFacts, LiftInfo, LiftKind, Piste, PisteColour, PisteInfo, ResortView, piste_run};
use trailrider_core::sun::{sun_light, sun_position};
use trailrider_core::terrain_look::terrain_look;
use trailrider_core::towns::{self, PlaceClass, PlaceLabel, Road, Villages};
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
    /// A resort on its own: the names to write over the land this frame (places', and lifts' and pistes'
    /// where `set_labels` turned them on, by the zoom), none on a day.
    pub labels: Vec<ScreenLabel>,
    /// A resort on its own: the sizes of the pistes' and lifts' names on the snow (`ground_text`'s glyphs' ems,
    /// metres), and how much each shows this frame, 0 to 1 (at most two at once, crossfading as the zoom changes;
    /// trailrider_core::ground_text::shown); and how much the pistes' names show, and the lifts' (`set_labels`'s
    /// pistes and lifts). Once the phone has asked for them, the pistes and lifts have no pills in `labels`. All
    /// 0 on a day, or till the phone has asked for them.
    pub ground_ems: Vec<f32>,
    pub ground_fades: Vec<f32>,
    pub ground_kinds: Vec<f32>,
    /// A resort on its own: how many times what's marked (a picked lift or piste) has changed; when it isn't
    /// what it was the frame before, `picked_cables` and `picked_piste` say what's marked now. 0 on a day.
    pub marked: u32,
    /// A resort on its own, its camera where it was the frame before and not on its way anywhere (no
    /// glide, no turning by itself): only the chairs move, so the phone can draw it less often (the
    /// web's resort view draws it at 20 fps) till a finger or a glide moves it. False on a day.
    pub still: bool,
    /// A resort on its own: where the phone is (`set_you`), for its dot over the picture. None on a day,
    /// and till the phone says where it is.
    pub you: Option<YouOnScreen>,
    /// A resort on its own, a way shown (`show_route`): where it ends, for the phone's flag. None else.
    pub route_end: Option<RouteEndOnScreen>,
}

/// Where the phone is, as its location says: degrees, and how far off it may be, in metres.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct You {
    pub lat: f64,
    pub lon: f64,
    pub accuracy_m: f64,
}

/// The phone's place on the picture (density-independent pixels, as `frame`'s size), for the phone to
/// draw its dot there, and a ring `radius` pixels round it for how far off it may be.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct YouOnScreen {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// On the resort's land; off it, nothing else here counts (x, y, radius 0, not in view).
    pub on_land: bool,
    /// On the picture: in front of the camera and inside its edges.
    pub in_view: bool,
    /// Behind a hill from where the camera is: the phone draws the dot faded.
    pub hidden: bool,
}

/// Whose a name over the land is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LabelKind {
    Place,
    Lift,
    Piste,
    /// A lift station's status mark, with no name: a green dot where its lift runs, a red ring with ×
    /// where it doesn't (`open`), as on liftradar's 2D map. Only where the details files say (ResortLoader's
    /// `provide_details`), at every such station whatever the zoom, under the names, never moved or left
    /// out for them: the names move off them instead.
    Station,
}

/// Which names are written over a resort's land: the places', the lifts', the pistes'. Each that's on
/// shows by the zoom, as a map's names do: the places' from afar, every lift's closer (12 m a pixel),
/// every piste's closer still (5 m a pixel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct LabelLayers {
    pub places: bool,
    pub lifts: bool,
    pub pistes: bool,
}

/// The local hours (in quarters, 11.5 is half past eleven) between which the sun is over the horizon at
/// a resort today, for a slider of the sun's hour.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Daylight {
    pub from: f64,
    pub to: f64,
}

/// A name over the land, where it stands on the picture (density-independent pixels, as `frame`'s
/// size): the phone writes it there, centred. A lift's and a piste's name is its number where the map
/// has no name.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ScreenLabel {
    pub kind: LabelKind,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// A place's: a town or a village; a hamlet's name is written smaller. Always for a lift and a piste.
    pub major: bool,
    /// A lift's type as the map has it (OpenSkiData's), for its picture.
    pub lift_type: Option<String>,
    /// A piste's colour on the signs: green, blue, red, black, orange.
    pub colour: Option<String>,
    /// A station's: its lift runs (true) or doesn't (false).
    pub open: Option<bool>,
}

struct Live {
    lifts: Lifts,
    /// A day's motion; none for a resort on its own.
    motion: Option<Motion>,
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
    /// A resort on its own: whether the camera has been taken (it turns by itself till then), and the
    /// first view's distance, which bounds the zoom.
    touched: bool,
    first_distance: f64,
    /// A zoom on its way (a double tap's, a two-finger tap's): what's left of it as a logarithm, round a point
    /// `x`, `y` of a picture `w` by `h`.
    glide: Option<Glide>,
    /// A resort on its own: the camera and the picture's size as the last frame had them, for `still`.
    drawn: Option<(View, f64, f64)>,
    /// A resort on its own: the sun's local hour, the names written, what a tap picked (marked in the
    /// scene) and how many times that has changed (Frame's `marked`).
    hour: f64,
    layers: LabelLayers,
    picked: Option<(PickedKind, usize)>,
    marked: u32,
    /// A resort on its own: where the phone is (`set_you`), and where the camera is gliding to
    /// (`orbit_look_at`, `orbit_locate`).
    you: Option<You>,
    fly: Option<Fly>,
    /// A resort on its own: the ways to a lift last found (`route`), and the one marked on the land
    /// (`show_route`), while nothing is picked.
    routes: Vec<trailrider_core::ski::Route>,
    shown_route: Option<usize>,
    /// For each of the resort's labels, at which sizes its name is on the snow (ground_names' bits), once the
    /// phone has asked for them (`ground_text`); empty till then.
    ground: Vec<u8>,
}

/// Where the camera is gliding to: a point on the land (x, z), and, for `orbit_locate`, how far off and
/// turned which way it ends.
#[derive(Clone, Copy)]
struct Fly {
    at: [f64; 2],
    distance: Option<f64>,
    yaw: Option<f64>,
}

#[derive(Clone, Copy)]
struct Glide {
    log_left: f64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// A zoom glides this fast (the web's resort view's GLIDE_S).
const GLIDE_S: f64 = 0.25;

impl Live {
    /// The ground under the fingers moved `dx`, `dy` pixels in a picture `height` high (as the web's orbit).
    fn pan(&mut self, dx: f64, dy: f64, height: f64) {
        let k = self.cam.distance / height.max(1.0);
        let (sin, cos) = self.cam.yaw.sin_cos();
        self.cam.target[0] -= (dx * cos + dy * sin) * k;
        self.cam.target[2] -= (-dx * sin + dy * cos) * k;
    }

    /// `scale` times closer round `x`, `y` of a picture `w` by `h`, as a map zooms: the land there stays
    /// where it is (zoomed, then moved back by what the zoom pushed it from the middle). Never closer or
    /// further than 0.02 to 4 times the first view's distance.
    fn zoom_at(&mut self, scale: f64, x: f64, y: f64, w: f64, h: f64) {
        if self.first_distance <= 0.0 || !scale.is_finite() || scale <= 0.0 {
            return;
        }
        let before = self.cam.distance;
        self.cam.distance = (before / scale).clamp(self.first_distance * 0.02, self.first_distance * 4.0);
        let applied = before / self.cam.distance;
        let (fx, fy) = (x - w / 2.0, y - h / 2.0);
        self.pan((1.0 - applied) * fx, (1.0 - applied) * fy, h);
    }
}

/// What a resort seen on its own frames and is seen from (the web's resort.ts): its outline's points
/// and the lifts' stations on the land, the stations and pistes it should show, the lifts' climbs.
struct ResortFrame {
    framed: Vec<[f64; 3]>,
    seen: Vec<[f64; 3]>,
    ups: Vec<[f64; 2]>,
    grid: HeightGrid,
    centre: [f64; 2],
    ground_scale: f64,
    pitch: f64,
    /// Radians a second the camera turns until touched.
    turn: f64,
    tree_m: f64,
    /// The land's half width, local units, for the picked piste's mask over it.
    half: f64,
    /// What a tap can pick, in the scene: each lift's line a little over the ground, each piste's line or
    /// outer ring on it, with what the map says of them.
    lift_lines: Vec<Vec<[f64; 3]>>,
    piste_lines: Vec<Option<Vec<[f64; 3]>>>,
    piste_rings: Vec<Option<Vec<[f64; 3]>>>,
    lifts: Vec<(LiftFacts, LiftInfo)>,
    pistes: Vec<(PisteColour, PisteInfo)>,
    /// Each lift's kind, whether it runs and whether only as in preparation (ResortView::set_status), for the
    /// ways to a lift.
    lift_kinds: Vec<LiftKind>,
    lift_open: Vec<Option<bool>>,
    lift_preparation: Vec<bool>,
    /// The lifts and pistes as a network for the ways to a lift (ski::route), made at the first one asked
    /// for, with the piste each of its ways is.
    network: std::sync::OnceLock<(trailrider_core::ski::Network, Vec<usize>)>,
    /// The pistes as the map has them and what it says of them, for a picked one's run and mask.
    piste_shapes: Vec<Piste>,
    piste_infos: Vec<PisteInfo>,
    /// The names: the places', the lifts', the pistes', each where it stands on the land.
    labels: Vec<MapLabel>,
    /// The land's square, for where a place in degrees is on it.
    square: towns::Square,
}

impl ResortFrame {
    /// The ground's height at `x`, `z` in the scene.
    fn ground(&self, x: f64, z: f64) -> f64 {
        let [cx, cy] = self.centre;
        self.grid.at(cx + x / self.ground_scale, cy + z / self.ground_scale)
    }

    /// Where a place in degrees is in the scene (x, z), if it's on the land.
    fn on_land(&self, lat: f64, lon: f64) -> Option<[f64; 2]> {
        if !lat.is_finite() || !lon.is_finite() {
            return None;
        }
        let at = self.square.ground(trailrider_core::to_mercator(lon, lat));
        self.square.holds(at).then_some(at)
    }
}

/// A name to write, where it stands in the scene.
struct MapLabel {
    kind: LabelKind,
    name: String,
    at: [f64; 3],
    /// Within a kind, the higher first: a place's size (0 a hamlet … 3 a city), a lift's length in km.
    rank: f64,
    /// A place's: how far it's written, as many times the whole resort's view.
    reach: f64,
    lift_type: Option<String>,
    colour: Option<PisteColour>,
    /// A station's: its lift runs or doesn't.
    open: Option<bool>,
    /// A piste's: which of ResortFrame's piste_lines it's on; a lift's, which of its lift_lines: for its name
    /// written on the snow along it.
    line: Option<usize>,
}

/// What a tap picked in a resort's view: a lift or a piste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PickedKind {
    Lift,
    Piste,
}

/// A lift or piste a tap picked, with what the map (OpenSkiData) says of it, for the phone to show.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Picked {
    pub kind: PickedKind,
    /// A lift's index, as `route_lifts` and `route` have it (none for a piste).
    pub lift: Option<u32>,
    pub name: Option<String>,
    /// Its number on the signs.
    pub reference: Option<String>,
    /// A lift's type as the map has it: chair_lift, gondola, cable_car, platter, t-bar, magic_carpet, funicular…
    pub lift_type: Option<String>,
    pub seats: Option<u32>,
    /// People an hour.
    pub capacity: Option<f64>,
    pub bubble: bool,
    /// A piste's colour (green, blue, red, black, orange) and its difficulty as the map has it.
    pub colour: Option<String>,
    pub difficulty: Option<String>,
    /// Along it with the climb, metres. A piste's: the longest way down through the pieces the tap marks
    /// (its name, number and colour: ski::piste_run), its own when they've no line; none when it has neither.
    pub length_m: Option<f64>,
    pub rise_m: Option<f64>,
    pub duration_s: Option<f64>,
}

/// How near a tap must be to a lift's line, then a piste's, in density-independent pixels (the web's resortPick.ts).
const PICK_LIFT_PX: f64 = 12.0;
const PICK_PISTE_PX: f64 = 9.0;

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
    /// A resort on its own instead of a day (ResortLoader): no route, an orbit camera.
    resort: Option<ResortFrame>,
    live: Mutex<Live>,
}

const PISTE_ORDER: [PisteColour; 5] = [PisteColour::Green, PisteColour::Blue, PisteColour::Red, PisteColour::Orange, PisteColour::Black];

fn instance(at: [f64; 3], yaw: f64, pitch: f64, stretch: f64, size: f64) -> [f32; 8] {
    [at[0] as f32, at[1] as f32, at[2] as f32, yaw as f32, pitch as f32, stretch as f32, size as f32, 0.0]
}

/// A station's instance, its lift's status last (models.wgsl paints its canopy in it).
fn station_instance(station: &Station) -> [f32; 8] {
    let mut out = instance(station.at, station.yaw, station.pitch.unwrap_or(0.0), 0.0, 1.0);
    out[7] = f32::from(station.status);
    out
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
                put(mesh, false, station_instance(station));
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

        let pistes = meta
            .pistes
            .as_ref()
            .filter(|p| !p.is_empty() && ride.is_none())
            .map(|pistes| piste_map(pistes, plan.centre, pistes_half, plan.ground_scale, piste_px));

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
                motion: Some(motion),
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
                touched: false,
                first_distance: 0.0,
                drawn: None,
                glide: None,
                hour: look::number(&["resort", "hour"]),
                layers: PLACES_ONLY,
                picked: None,
                ground: Vec::new(),
                marked: 0,
                you: None,
                fly: None,
                routes: Vec::new(),
                shown_route: None,
            }),
            places: Whereabouts::default(),
            resort: None,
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

    /// What's marked in a resort's view: a lift or piste a tap picked, or none; Frame's `marked` counts
    /// each change, so the phone fetches the new marks once.
    fn mark(&self, picked: Option<(PickedKind, usize)>) {
        let mut live = self.live();
        if live.picked != picked {
            live.picked = picked;
            live.marked = live.marked.wrapping_add(1);
        }
    }
}

/// The pistes as one picture over the land, `size` pixels a side, over half-width `half` (local units)
/// round `centre`: easier ones first, so the harder one shows where they overlap.
/// The roads round a resort as the piste map's lines (painted first, so the pistes go over them),
/// the smaller ones first: grey of cleared tarmac, a darker edge.
fn road_shapes(
    roads: &[Road],
    origin: [f64; 2],
    unit_m: f64,
    centre: [f64; 2],
    half: f64,
    ground_scale: f64,
    size: f64,
) -> Vec<PisteShape> {
    let px = size / (2.0 * half);
    let [cx, cy] = centre;
    let mut sorted: Vec<&Road> = roads.iter().collect();
    sorted.sort_by_key(|r| r.class);
    sorted
        .into_iter()
        .map(|road| {
            let points = road
                .line
                .iter()
                .flat_map(|&[mx, my]| {
                    let (x, y) = ((mx - origin[0]) * unit_m, (my - origin[1]) * unit_m);
                    [((x - cx + half) * px) as f32, ((y - cy + half) * px) as f32]
                })
                .collect();
            let width = road.class.width_m() / ground_scale * px;
            PisteShape {
                points,
                area: false,
                fill: ROAD_FILL,
                edge: ROAD_EDGE,
                edge_width: (width * 1.3).max(2.0) as f32,
                fill_width: width.max(1.5) as f32,
            }
        })
        .collect()
}

/// The villages as the piste map's areas, under the roads: each one's smoothed outline (Villages::outlines).
fn village_shapes(villages: &Villages, half_m: f64, size: f64) -> Vec<PisteShape> {
    let px = size / (2.0 * half_m);
    villages
        .outlines()
        .into_iter()
        .map(|ring| PisteShape {
            points: ring.iter().flat_map(|&[x, z]| [((x + half_m) * px) as f32, ((z + half_m) * px) as f32]).collect(),
            area: true,
            fill: VILLAGE_FILL,
            edge: VILLAGE_FILL,
            edge_width: 1.0,
            fill_width: 0.0,
        })
        .collect()
}

/// A village's patch on the snow, as the piste map's ARGB: pale cream. The land's shader washes the snow
/// with a picture's hue whatever its lightness (as a piste's), but only partly where it's this near white,
/// so the patch stays light, its edge faint.
const VILLAGE_FILL: u32 = 0xFFF6_F0E6;

/// The names to write this frame (as the web's mapLabels.ts), of the layers that are on, at the zoom the
/// camera is at: the places' always, every lift's closer than LABEL_ZOOM_LIFTS metres a pixel, every
/// piste's closer than LABEL_ZOOM_PISTES; the stations' marks only further than STATION_MARKS_ZOOM, where
/// their roofs, in the same colours, are too small to tell. Those in front of the camera and on the picture, not behind the
/// land, nor too far (a place's by its size, a lift's or a piste's a few times the camera's distance);
/// the places first, then the lifts (the longer first), then the pistes, each nearer first. A place's
/// name is left out where it would cover one already written; a lift's or a piste's is moved up or down
/// a line instead (left out only where no line is free). A name isn't repeated close by.
/// `on_snow`: the pistes' and lifts' names are written on the snow, so they have no pills.
fn screen_labels(r: &ResortFrame, view: &View, layers: LabelLayers, w: f64, h: f64, wide: f64, on_snow: bool) -> Vec<ScreenLabel> {
    if r.labels.is_empty() {
        return Vec::new();
    }
    let metres_per_px = view.distance * 2.0 * (FOVY / 2.0).tan() / h;
    let on = |kind: LabelKind| match kind {
        LabelKind::Place => layers.places,
        LabelKind::Lift => layers.lifts && metres_per_px < LABEL_ZOOM_LIFTS,
        LabelKind::Piste => layers.pistes && metres_per_px < LABEL_ZOOM_PISTES,
        LabelKind::Station => metres_per_px >= STATION_MARKS_ZOOM,
    };
    let m = view_projection(view, w / h);
    let eye = eye_of(view);
    let [cx, cy] = r.centre;
    let ground = |x: f64, z: f64| r.grid.at(cx + x / r.ground_scale, cy + z / r.ground_scale);
    let mut seen: Vec<(f64, &MapLabel, f64, f64)> = Vec::new();
    for label in &r.labels {
        if !on(label.kind) || (on_snow && matches!(label.kind, LabelKind::Piste | LabelKind::Lift)) {
            continue;
        }
        let rise = match label.kind {
            LabelKind::Place => 30.0,
            LabelKind::Lift => 12.0,
            LabelKind::Piste => 8.0,
            LabelKind::Station => STATION_RISE_M,
        };
        let p = [label.at[0], label.at[1] + rise, label.at[2]];
        let far = (p[0] - eye[0]).hypot(p[2] - eye[2]).hypot(p[1] - eye[1]);
        let reach = if label.kind == LabelKind::Place { wide * label.reach } else { view.distance * LABEL_FAR };
        if far > reach {
            continue;
        }
        let cw = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        if cw <= 1e-6 {
            continue;
        }
        let sx = ((m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / cw + 1.0) / 2.0 * w;
        let sy = (1.0 - (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / cw) / 2.0 * h;
        if !(0.0..=w).contains(&sx) || !(0.0..=h).contains(&sy) {
            continue;
        }
        // Behind the land: a step of the way to the eye under the ground.
        let hidden = (1..LABEL_STEPS).any(|k| {
            let t = f64::from(k) / f64::from(LABEL_STEPS);
            let q = [p[0] + (eye[0] - p[0]) * t, p[1] + (eye[1] - p[1]) * t, p[2] + (eye[2] - p[2]) * t];
            ground(q[0], q[2]) > q[1]
        });
        if !hidden {
            seen.push((far, label, sx, sy));
        }
    }
    // The stations' marks first, so they're drawn under the names.
    let order = |kind: LabelKind| if kind == LabelKind::Station { 0 } else { kind as u8 + 1 };
    seen.sort_by(|a, b| order(a.1.kind).cmp(&order(b.1.kind)).then(b.1.rank.total_cmp(&a.1.rank)).then(a.0.total_cmp(&b.0)));
    let mut boxes: Vec<[f64; 4]> = Vec::new();
    let mut out: Vec<ScreenLabel> = Vec::new();
    let mut marks = 0;
    for (_, label, where_x, at) in seen {
        let MapLabel { kind, name, .. } = label;
        if *kind == LabelKind::Station {
            out.push(ScreenLabel {
                kind: *kind,
                name: String::new(),
                x: where_x as f32,
                y: at as f32,
                major: false,
                lift_type: None,
                colour: None,
                open: label.open,
            });
            // The names move off it, as off one another.
            boxes.push([where_x - STATION_HALF_PX, at - STATION_HALF_PX, where_x + STATION_HALF_PX, at + STATION_HALF_PX]);
            marks += 1;
            continue;
        }
        let major = *kind != LabelKind::Place || label.rank > 0.0;
        if out.iter().any(|o| o.name == *name && (f64::from(o.x) - where_x).hypot(f64::from(o.y) - at) < LABEL_REPEAT_PX) {
            continue;
        }
        // The pill's half width: the text, its padding, and a lift's picture or a piste's dot before it.
        let half_w = name.chars().count() as f64 * if *kind == LabelKind::Place && major { 4.2 } else { 3.6 }
            + 10.0
            + match kind {
                LabelKind::Lift => 9.0,
                LabelKind::Piste => 6.0,
                LabelKind::Place | LabelKind::Station => 0.0,
            };
        // Kept whole on the picture: one near its edge moved in.
        let x = where_x.max(half_w + 4.0).min(w - half_w - 4.0);
        let nudges: &[f64] = if *kind == LabelKind::Place { &[0.0] } else { &LABEL_NUDGE };
        let free = nudges
            .iter()
            .map(|dy| [x - half_w - 2.0, at + dy - 11.0, x + half_w + 2.0, at + dy + 11.0])
            .find(|b| !boxes.iter().any(|o| b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3]));
        let Some(b) = free else { continue };
        boxes.push(b);
        out.push(ScreenLabel {
            kind: *kind,
            name: name.clone(),
            x: x as f32,
            y: ((b[1] + b[3]) / 2.0) as f32,
            major,
            lift_type: label.lift_type.clone(),
            colour: label.colour.map(|c| c.as_str().to_owned()),
            open: None,
        });
        if out.len() - marks >= MOST_LABELS {
            break;
        }
    }
    out
}

/// The places' names only: what's written till `set_labels` says otherwise (as the web's viewer).
const PLACES_ONLY: LabelLayers = LabelLayers { places: true, lifts: false, pistes: false };
/// The zoom (metres a density-independent pixel, at the camera's target) closer than which every lift's
/// name, and every piste's, is written (the web's LABEL_ZOOM).
const LABEL_ZOOM_LIFTS: f64 = 12.0;
const LABEL_ZOOM_PISTES: f64 = 5.0;
/// The zoom closer than which the stations' marks are left out: their roofs show their lift's status
/// (the web's STATION_MARKS_ZOOM).
const STATION_MARKS_ZOOM: f64 = 3.0;
/// Steps of the way to the eye tested against the land.
const LABEL_STEPS: u32 = 40;
/// A station's mark this far over it, clear of its roof (the web's RISE_M.station).
const STATION_RISE_M: f64 = 14.0;
/// A station's status ball: how far its foot is over the station's, its radius, metres, how many CSS pixels
/// across it is at least, from afar, and the metres a pixel at it closer than which it shrinks away, gone at 4/5
/// of that, where the roofs show the status (models.wgsl).
const STATUS_BALL_RISE_M: f64 = 16.0;
const STATUS_BALL_M: f64 = 3.0;
const STATUS_BALL_PX: f64 = 14.0;
const STATUS_BALL_FROM: f64 = 5.0;
/// Half the room a station's mark takes, which the names keep off (it's drawn 12 across).
const STATION_HALF_PX: f64 = 7.0;
/// At most this many names at once.
const MOST_LABELS: usize = 150;
/// A lift's or piste's name isn't written further than this many times the camera's distance (the fog's there).
const LABEL_FAR: f64 = 4.0;
/// Where a lift's or piste's name goes when where it stands is taken: up or down this many pixels.
const LABEL_NUDGE: [f64; 5] = [0.0, -22.0, 22.0, -44.0, 44.0];
/// A name isn't written twice this close (pixels): a piste in many pieces, a lift's two sections.
const LABEL_REPEAT_PX: f64 = 220.0;
/// The sun counts as up from this high (2°): lower, the land is mostly in shadow.
const DAYLIGHT_RAD: f64 = 2.0 * PI / 180.0;
/// The picked piste's mask, this many pixels a side over the land (the web's PICKED_PX).
const PICKED_PX: f64 = 2048.0;

/// Where the phone is on the picture (`Frame::you`).
fn you_on_screen(r: &ResortFrame, view: &View, you: You, w: f64, h: f64) -> YouOnScreen {
    let off = YouOnScreen { x: 0.0, y: 0.0, radius: 0.0, on_land: false, in_view: false, hidden: false };
    let Some([x, z]) = r.on_land(you.lat, you.lon) else { return off };
    let p = [x, r.ground(x, z) + YOU_RISE_M, z];
    let m = view_projection(view, w / h);
    let cw = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    if cw <= 1e-6 {
        return YouOnScreen { on_land: true, ..off };
    }
    let sx = ((m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / cw + 1.0) / 2.0 * w;
    let sy = (1.0 - (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / cw) / 2.0 * h;
    let eye = eye_of(view);
    let far = (p[0] - eye[0]).hypot(p[1] - eye[1]).hypot(p[2] - eye[2]);
    let metres_per_px = far * 2.0 * (FOVY / 2.0).tan() / h;
    let hidden = (1..LABEL_STEPS).any(|k| {
        let t = f64::from(k) / f64::from(LABEL_STEPS);
        let q = [p[0] + (eye[0] - p[0]) * t, p[1] + (eye[1] - p[1]) * t, p[2] + (eye[2] - p[2]) * t];
        r.ground(q[0], q[2]) > q[1]
    });
    YouOnScreen {
        x: sx as f32,
        y: sy as f32,
        radius: (you.accuracy_m.max(0.0) / metres_per_px.max(1e-9)) as f32,
        on_land: true,
        in_view: (0.0..=w).contains(&sx) && (0.0..=h).contains(&sy),
        hidden,
    }
}

/// The phone's dot this far over the ground, so the snow doesn't hide it.
const YOU_RISE_M: f64 = 2.0;
/// A camera gliding to a point (`orbit_look_at`) is there this close, in metres.
const FLY_DONE_M: f64 = 0.5;
/// The locate button (`orbit_locate`) looks at the phone from this far, in metres: a slope and the lifts
/// beside it.
const LOCATE_M: f64 = 1200.0;
/// … and works out which way the slope runs over this far each side of it, in metres.
const SLOPE_M: f64 = 40.0;
/// Flatter than this (rise over run) there is no slope to face: the camera keeps its turn.
const FLAT: f64 = 0.02;

/// The camera's yaw that has it below `x`, `z` on the slope, looking up it (eye_of puts the eye at
/// (sin yaw, cos yaw) from what it looks at: downhill); None on the flat.
fn uphill_yaw(ground: impl Fn(f64, f64) -> f64, x: f64, z: f64) -> Option<f64> {
    let gx = (ground(x + SLOPE_M, z) - ground(x - SLOPE_M, z)) / (2.0 * SLOPE_M);
    let gz = (ground(x, z + SLOPE_M) - ground(x, z - SLOPE_M)) / (2.0 * SLOPE_M);
    (gx.hypot(gz) >= FLAT).then(|| (-gx).atan2(-gz))
}

/// `to` as an angle within half a turn of `from`, so a glide goes the short way round.
fn nearest_turn(from: f64, to: f64) -> f64 {
    from + (to - from + PI).rem_euclid(2.0 * PI) - PI
}

/// The point halfway along a line, by its length on the ground.
fn midway(line: &[[f64; 3]]) -> Option<[f64; 3]> {
    let legs: Vec<f64> = line.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][2] - p[0][2])).collect();
    let mut left = legs.iter().sum::<f64>() / 2.0;
    for (k, &leg) in legs.iter().enumerate() {
        if left <= leg {
            let (a, b, f) = (line[k], line[k + 1], if leg > 0.0 { left / leg } else { 0.0 });
            return Some([a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]);
        }
        left -= leg;
    }
    line.last().copied()
}

/// Where a ring's name goes: a point inside it (x, z), as far from its edges as a few hundred tried are
/// (a long bent area's middle can be outside it). None for a ring with nothing inside.
fn inside(ring: &[[f64; 3]]) -> Option<[f64; 2]> {
    if ring.len() < 3 {
        return None;
    }
    let (mut x0, mut x1, mut z0, mut z1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in ring {
        (x0, x1, z0, z1) = (x0.min(p[0]), x1.max(p[0]), z0.min(p[2]), z1.max(p[2]));
    }
    let pairs = || (0..ring.len()).map(|i| (ring[i], ring[(i + ring.len() - 1) % ring.len()]));
    let holds = |x: f64, z: f64| {
        pairs().filter(|(a, b)| (a[2] > z) != (b[2] > z) && x < (b[0] - a[0]) * (z - a[2]) / (b[2] - a[2]) + a[0]).count() % 2 == 1
    };
    let edge = |x: f64, z: f64| {
        pairs()
            .map(|(b, a)| {
                let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
                let len = dx * dx + dz * dz;
                let t = if len > 0.0 { (((x - a[0]) * dx + (z - a[2]) * dz) / len).clamp(0.0, 1.0) } else { 0.0 };
                (x - a[0] - dx * t).hypot(z - a[2] - dz * t)
            })
            .fold(f64::INFINITY, f64::min)
    };
    const N: u32 = 24;
    let mut best: Option<(f64, [f64; 2])> = None;
    for i in 0..=N {
        for j in 0..=N {
            let step = |lo: f64, hi: f64, k: u32| lo + (hi - lo) * (f64::from(k) + 0.5) / f64::from(N + 1);
            let (x, z) = (step(x0, x1, i), step(z0, z1, j));
            if !holds(x, z) {
                continue;
            }
            let d = edge(x, z);
            if best.is_none_or(|(b, _)| d > b) {
                best = Some((d, [x, z]));
            }
        }
    }
    best.map(|(_, at)| at)
}

/// A road on the snow, as the piste map's ARGB: cleared tarmac, and its edge.
const ROAD_FILL: u32 = 0xFF73_6F69;
const ROAD_EDGE: u32 = 0xFF4E_4B47;

fn piste_map(pistes: &[Piste], centre: [f64; 2], half: f64, ground_scale: f64, size: f64) -> PisteMap {
    let px = size / (2.0 * half);
    let [cx, cy] = centre;
    let flat = |points: &[[f64; 2]]| -> Vec<f32> {
        points.iter().flat_map(|[x, y]| [((x - cx + half) * px) as f32, ((y - cy + half) * px) as f32]).collect()
    };
    let width = (look::number(&["pistes", "widthM"]) / ground_scale) * px;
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
        if let Some(resort) = &self.resort {
            return self.resort_frame(live, resort, dt, w, h);
        }
        let day = live.motion.as_mut().expect("a day has its motion");
        if live.size != (w, h) {
            // The wide view pulled back until the whole day fits; solid props then match the flat
            // ones' size in it. The orbit starts as close as the follow camera comes.
            let first = live.wide_distance == 0.0;
            live.wide.distance = fit_distance(&live.wide, &day.framed, w, h);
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
            live.fitted = Some((seconds, day.pace(&live.lifts, seconds)));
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
                    live.shot = Some((seconds, aspect, day.shot(&live.lifts, pace, aspect, ShotTuning::default())));
                }
                let clip = live.fitted.as_ref().expect("fitted above").1.clip_at(t);
                let shot = live.shot.as_ref().expect("made above").2.at(clip);
                let (cam, wide) = (live.cam, live.wide);
                live.rig.planned(&cam, &wide, &shot, clip, quick_total, dt)
            }
            _ => {
                let (at, heading) = day.followed(&live.lifts, t);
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
        let placed = day.place_figures(&live.lifts, t, dt, rate, cycle);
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
            done_fraction: day.done_at(t),
            playing: live.playing,
            whereabout: {
                let (sample, playing) = (day.sample_at(t), live.playing);
                live.hold.at(&self.places, sample, playing, clip_now * 1000.0)
            },
            labels: Vec::new(),
            ground_ems: Vec::new(),
            ground_fades: Vec::new(),
            ground_kinds: Vec::new(),
            marked: 0,
            still: false,
            you: None,
            route_end: None,
        }
    }

    /// Half the side of the land, in metres.
    pub fn half_m(&self) -> f32 {
        self.half_m as f32
    }

    /// How much of each piste the realistic map tints its difficulty colour (look.json's
    /// `resort.pisteFill`: up to 1 how much, above 1 deeper too): 0 on a day, which shows only their edges.
    pub fn piste_fill(&self) -> f32 {
        if self.resort.is_some() { look::number(&["resort", "pisteFill"]) as f32 } else { 0.0 }
    }

    /// A resort on its own: the lift or piste under a tap at `x`, `y` in a picture `width` by `height`
    /// (density-independent pixels, as `frame`'s), seen as the last frame was: the nearest lift within
    /// 12 pixels of its line, else the nearest piste within 9 of its line, else a piste drawn as an area the
    /// tap is inside (the web's resortPick.ts). None on a day, or on neither.
    pub fn pick(&self, x: f64, y: f64, width: f64, height: f64) -> Option<Picked> {
        let r = self.resort.as_ref()?;
        let (w, h) = (width.max(1.0), height.max(1.0));
        let m = view_projection(&self.live().cam, w / h);
        let project = |p: &[f64; 3]| -> Option<(f64, f64)> {
            let cw = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
            if cw <= 1e-6 {
                return None;
            }
            let cx = (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / cw;
            let cy = (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / cw;
            Some(((cx + 1.0) / 2.0 * w, (1.0 - cy) / 2.0 * h))
        };
        let distance = |line: &[[f64; 3]]| -> f64 {
            let mut best = f64::INFINITY;
            let mut last: Option<(f64, f64)> = None;
            for p in line {
                let s = project(p);
                match (s, last) {
                    (Some(s), Some(l)) => {
                        let (dx, dy) = (s.0 - l.0, s.1 - l.1);
                        let len = dx * dx + dy * dy;
                        let t = if len > 0.0 { (((x - l.0) * dx + (y - l.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
                        best = best.min((x - (l.0 + dx * t)).hypot(y - (l.1 + dy * t)));
                    }
                    (Some(s), None) => best = best.min((x - s.0).hypot(y - s.1)),
                    _ => {}
                }
                last = s;
            }
            best
        };
        let nearest = |lines: &mut dyn Iterator<Item = (usize, f64)>, within: f64| {
            lines.filter(|&(_, d)| d < within).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
        };
        let lift = nearest(&mut r.lift_lines.iter().enumerate().map(|(k, l)| (k, distance(l))), PICK_LIFT_PX);
        if let Some(k) = lift {
            self.mark(Some((PickedKind::Lift, k)));
            let (facts, info) = &r.lifts[k];
            return Some(Picked {
                kind: PickedKind::Lift,
                lift: Some(k as u32),
                name: info.name.clone(),
                reference: info.reference.clone(),
                lift_type: facts.lift_type.clone(),
                seats: facts.seats,
                capacity: facts.capacity,
                bubble: facts.bubble,
                colour: None,
                difficulty: None,
                length_m: Some(info.length_m),
                rise_m: info.rise_m,
                duration_s: info.duration_s,
            });
        }
        let inside = |ring: &[[f64; 3]]| -> bool {
            let points: Vec<Option<(f64, f64)>> = ring.iter().map(project).collect();
            if points.iter().any(Option::is_none) || points.len() < 3 {
                return false;
            }
            let points: Vec<(f64, f64)> = points.into_iter().flatten().collect();
            let mut holds = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (a, b) = (points[i], points[j]);
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    holds = !holds;
                }
                j = i;
            }
            holds
        };
        let piste = nearest(&mut r.piste_lines.iter().enumerate().filter_map(|(k, l)| l.as_ref().map(|l| (k, distance(l)))), PICK_PISTE_PX)
            .or_else(|| r.piste_rings.iter().position(|ring| ring.as_ref().is_some_and(|ring| inside(ring))));
        self.mark(piste.map(|k| (PickedKind::Piste, k)));
        let piste = piste?;
        let (colour, info) = &r.pistes[piste];
        let run = piste_run(&r.piste_shapes, &r.piste_infos, &r.piste_lines, piste);
        Some(Picked {
            kind: PickedKind::Piste,
            lift: None,
            name: info.name.clone(),
            reference: info.reference.clone(),
            lift_type: None,
            seats: None,
            capacity: None,
            bubble: false,
            colour: Some(colour.as_str().to_owned()),
            difficulty: info.difficulty.clone(),
            length_m: run.down_m.or(info.length_m),
            rise_m: None,
            duration_s: None,
        })
    }

    /// A resort on its own: what was picked is no longer marked (as a tap on nothing does), for when its
    /// card is closed.
    pub fn unpick(&self) {
        self.mark(None);
    }

    /// A resort on its own: the picked lift's cables (two points a straight piece, `x, y, z, 0` each, as
    /// `cables`), the pieces the core says are its own, to draw over the others wider and amber; with
    /// nothing picked, the shown way's (`show_route`): its lifts' and its walks'. Empty when neither (Frame's
    /// `marked` says when this changes).
    pub fn picked_cables(&self) -> Vec<u8> {
        let live = self.live();
        if live.picked.is_none()
            && let Some(shown) = live.shown_route.and_then(|k| live.routes.get(k))
        {
            return bytes(&self.route_cables(&live, shown));
        }
        let Some((PickedKind::Lift, k)) = live.picked else { return Vec::new() };
        let kept: Vec<f32> = live
            .lifts
            .cable_lifts
            .iter()
            .enumerate()
            .filter(|(_, owner)| **owner == Some(k))
            .flat_map(|(piece, _)| self.cables.get(piece * 8..piece * 8 + 8).unwrap_or(&[]).iter().copied())
            .collect();
        bytes(&kept)
    }

    /// A resort on its own: the picked piste as a mask over the land (white on black, every shape filled
    /// and edged in `fill`, its lines a little wider than painted, so the pistes' own picture's edges bound
    /// it), PICKED_PX a side over the same square as `pistes`; the land's shader draws the piste there in
    /// its colour in full. All its pieces: every piste with its name, number and colour (ski::piste_run; one
    /// of no name nor number alone). With nothing picked, the shown way's pistes (`show_route`). None when
    /// neither.
    pub fn picked_piste(&self) -> Option<PisteMap> {
        let r = self.resort.as_ref()?;
        {
            let live = self.live();
            if live.picked.is_none()
                && let Some(shown) = live.shown_route.and_then(|k| live.routes.get(k))
            {
                return route::route_mask(r, shown);
            }
        }
        let Some((PickedKind::Piste, k)) = self.live().picked else { return None };
        let run: Vec<&Piste> =
            piste_run(&r.piste_shapes, &r.piste_infos, &r.piste_lines, k).pieces.iter().map(|&j| &r.piste_shapes[j]).collect();
        let px = PICKED_PX / (2.0 * r.half);
        let [cx, cy] = r.centre;
        let flat = |points: &[[f64; 2]]| -> Vec<f32> {
            points.iter().flat_map(|[x, y]| [((x - cx + r.half) * px) as f32, ((y - cy + r.half) * px) as f32]).collect()
        };
        let width = (look::number(&["pistes", "widthM"]) / r.ground_scale) * px;
        let mut shapes = Vec::new();
        for piste in run {
            for ring in piste.areas.iter().flatten() {
                let edge = (width * 0.3).max(2.0) as f32;
                shapes.push(PisteShape {
                    points: flat(ring),
                    area: true,
                    fill: 0xFFFF_FFFF,
                    edge: 0xFFFF_FFFF,
                    edge_width: edge,
                    fill_width: 0.0,
                });
            }
            if let Some(line) = &piste.line {
                let wide = (width * 1.6).max(3.0) as f32;
                shapes.push(PisteShape {
                    points: flat(line),
                    area: false,
                    fill: 0xFFFF_FFFF,
                    edge: 0xFFFF_FFFF,
                    edge_width: wide,
                    fill_width: wide,
                });
            }
        }
        Some(PisteMap { size: PICKED_PX as u32, shapes })
    }

    /// A resort on its own: which names are written over the land, from the next frame (the places' only
    /// till this is called).
    pub fn set_labels(&self, layers: LabelLayers) {
        self.live().layers = layers;
    }

    /// A resort on its own: every character of its pistes' and lifts' names, once each, for the phone's atlas
    /// (`ground_text`). Empty on a day.
    pub fn piste_name_characters(&self) -> String {
        let mut out = String::new();
        for label in self.resort.iter().flat_map(|r| &r.labels).filter(|l| matches!(l.kind, LabelKind::Piste | LabelKind::Lift)) {
            for c in label.name.chars() {
                if !out.contains(c) {
                    out.push(c);
                }
            }
        }
        out
    }

    /// A resort on its own: its pistes' and lifts' names on the snow, from the phone's font's glyphs (`atlas`, of
    /// `piste_name_characters`), to upload once and draw with ground_text.wgsl as the frames' `ground_fades` say.
    /// From the next frame, the pistes and lifts have no pills. None on a day or with nothing to write.
    pub fn ground_text(&self, atlas: GlyphAtlas) -> Option<GroundText> {
        let r = self.resort.as_ref()?;
        let (text, on_ground) = ground_names::ground_text(r, &atlas)?;
        self.live().ground = on_ground;
        Some(text)
    }

    /// A resort on its own: the sun as at this local hour today (11.5: half past eleven), from the next
    /// frame; the look's, 11.5, till this is called. Shadows and light move with it.
    pub fn set_hour(&self, hour: f64) {
        if hour.is_finite() {
            self.live().hour = hour.clamp(0.0, 24.0);
        }
    }

    /// The sun's local hour the scene is lit as.
    pub fn hour(&self) -> f64 {
        self.live().hour
    }

    /// The local hours (in quarters) between which the sun is a little over the horizon at the resort
    /// today (the first and last quarter hour it's 2° up), for `set_hour`; the scene's hour both ends
    /// where it never is.
    pub fn daylight(&self) -> Daylight {
        let [lng, lat] = self.lng_lat;
        let offset_h = f64::from(self.meta.utc_offset_s) / 3600.0;
        let up = |hour: f64| sun_position(&self.meta.date, lat, lng, hour * 3600.0, offset_h).is_some_and(|s| s.elevation > DAYLIGHT_RAD);
        let quarters: Vec<f64> = (0..=96).map(|k| f64::from(k) / 4.0).filter(|&h| up(h)).collect();
        match (quarters.first(), quarters.last()) {
            (Some(&from), Some(&to)) => Daylight { from, to },
            _ => {
                let hour = self.hour();
                Daylight { from: hour, to: hour }
            }
        }
    }

    /// A resort on its own: one finger moved `dx`, `dy` density-independent pixels turns the camera
    /// round and tips it (as the web's orbit). Nothing on a day.
    pub fn orbit_turn(&self, dx: f64, dy: f64) {
        if self.resort.is_none() {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.cam.yaw -= dx * 0.005;
        live.cam.pitch = (live.cam.pitch + dy * 0.004).clamp(0.08, 1.5);
    }

    /// The fingers moved `dx`, `dy` pixels together, in a picture `height` pixels high: the ground under
    /// them follows them.
    pub fn orbit_pan(&self, dx: f64, dy: f64, height: f64) {
        if self.resort.is_none() {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.glide = None;
        live.fly = None;
        live.pan(dx, dy, height);
    }

    /// Pinched `scale` times wider (above 1 closer), round the middle; never closer or further than 0.02 to
    /// 4 times the first view's distance.
    pub fn orbit_zoom(&self, scale: f64) {
        if self.resort.is_none() {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.glide = None;
        let (w, h) = live.size;
        live.zoom_at(scale, w / 2.0, h / 2.0, w, h);
    }

    /// Pinched `scale` times wider round `x`, `y` (the fingers' middle) of a picture `width` by `height`, as a
    /// map zooms: the land between the fingers stays under them.
    pub fn orbit_zoom_at(&self, scale: f64, x: f64, y: f64, width: f64, height: f64) {
        if self.resort.is_none() {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.glide = None;
        live.fly = None;
        live.zoom_at(scale, x, y, width, height);
    }

    /// As `orbit_zoom_at`, gliding there over a quarter of a second or so (a double tap's zoom, a two-finger
    /// tap's).
    pub fn orbit_zoom_glide(&self, scale: f64, x: f64, y: f64, width: f64, height: f64) {
        if self.resort.is_none() || !scale.is_finite() || scale <= 0.0 {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.glide = Some(Glide { log_left: scale.ln(), x, y, w: width, h: height });
    }

    /// Two fingers twisted `radians` clockwise round `x`, `y` (their middle) of a picture `width` by
    /// `height`: the map turns with them, the land between them staying under them.
    pub fn orbit_rotate_at(&self, radians: f64, x: f64, y: f64, width: f64, height: f64) {
        if self.resort.is_none() || !radians.is_finite() {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.glide = None;
        live.fly = None;
        live.cam.yaw += radians;
        // The land at the fingers went round the middle with the turn: moved back under them.
        let (fx, fy) = (x - width / 2.0, y - height / 2.0);
        let (sin, cos) = radians.sin_cos();
        let (tx, ty) = (fx * cos - fy * sin, fx * sin + fy * cos);
        live.pan(fx - tx, fy - ty, height);
    }

    /// Two fingers moved up or down together `dy` pixels: the view tips, toward the horizon going up, as a
    /// map's does; between 0.08 and 1.5 radians over the ground.
    pub fn orbit_tilt(&self, dy: f64) {
        if self.resort.is_none() {
            return;
        }
        let mut live = self.live();
        live.touched = true;
        live.cam.pitch = (live.cam.pitch + dy * 0.004).clamp(0.08, 1.5);
    }

    /// A resort on its own: where the phone is, or None when it isn't known (or isn't to be shown); each
    /// frame then says where it is on the picture (`Frame::you`). Nothing on a day.
    pub fn set_you(&self, you: Option<You>) {
        if self.resort.is_none() {
            return;
        }
        self.live().you = you;
    }

    /// A resort on its own: the camera glides over a quarter of a second or so to look at a place in
    /// degrees, as it is, no closer or turned. False, and nothing moves, when the place isn't on the land
    /// (or on a day). A finger moving the land stops the glide.
    pub fn orbit_look_at(&self, lat: f64, lon: f64) -> bool {
        let Some(r) = &self.resort else { return false };
        let Some(at) = r.on_land(lat, lon) else { return false };
        let mut live = self.live();
        live.touched = true;
        live.fly = Some(Fly { at, distance: None, yaw: None });
        true
    }

    /// A resort on its own, the locate button: as `orbit_look_at`, and the camera also comes in to a
    /// slope's view (LOCATE_M, within the zoom's limits) and turns to stand below the place looking up
    /// the slope (as it was on the flat). False, and nothing moves, when the place isn't on the land.
    pub fn orbit_locate(&self, lat: f64, lon: f64) -> bool {
        let Some(r) = &self.resort else { return false };
        let Some(at) = r.on_land(lat, lon) else { return false };
        let yaw = uphill_yaw(|x, z| r.ground(x, z), at[0], at[1]);
        let mut live = self.live();
        live.touched = true;
        live.glide = None;
        let first = live.first_distance;
        let distance = if first > 0.0 { LOCATE_M.clamp(first * 0.02, first * 4.0) } else { LOCATE_M };
        let yaw = yaw.map(|yaw| nearest_turn(live.cam.yaw, yaw));
        live.fly = Some(Fly { at, distance: Some(distance), yaw });
        true
    }
}

impl Scene {
    /// A resort on its own (ResortLoader), from what the core made of it on its tiles and its land:
    /// every lift standing, its chairs going round, the pines clear of the pistes and the lifts, the
    /// pistes on the snow, in the realistic map with the lifts and trees in metres (look.json's
    /// `resort`), as the web's resort.ts; the sun on `date` (YYYY-MM-DD) at the look's hour, the
    /// clock `utc_offset_s` from UTC.
    /// With its `villages` (trailrider_core::towns) painted on the snow and their houses standing, the
    /// pines clear of them; the `roads` that matter painted over them (valley_roads), and the places'
    /// names (`labels`) written over the land each frame.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_resort(
        view: &ResortView,
        grid: HeightGrid,
        villages: &Villages,
        roads: &[Road],
        labels: &[PlaceLabel],
        world: World,
        date: &str,
        utc_offset_s: i32,
    ) -> Scene {
        let r = &trailrider_core::look::look().resort;
        let land = &view.land;
        let meta = view.meta(date, utc_offset_s);
        let (centre, ground_scale, half_m) = (land.centre, land.ground_scale, land.half_m);
        let half = half_m / ground_scale;
        let n = grid.n;
        let terrain = Terrain { n: n as u32, spacing: ((2.0 * half_m) / (n as f64 - 1.0)) as f32, heights: bytes(&grid.heights) };
        let style = LiftStyle { follow_ground: true, pylon_m: Some(r.pylon_m), idle_rate: Some(r.idle_rate), all_kinds: true };
        let lift_m = r.lift_m;
        let lifts = Lifts::build_styled(&meta, &[], &[], centre, ground_scale, grid.clone(), 0.0, lift_m, 1, style);
        let piste_px = look::number(&["pistes", "mapPx"]);
        // On the snow, the pistes but their tunnels' stretches (lifts::open_pistes): the trees grow over those.
        let painted = lifts.open_pistes.as_ref().unwrap_or(&view.pistes);
        let test = (!painted.is_empty()).then(|| PisteTest::new(painted, centre, ground_scale, (2.0 * half_m) / piste_px));
        let [cx, cy] = centre;
        let houses = &villages.houses;
        // A house's foot on the land: its ground metres from the middle, in local units for the grid.
        let house_feet: Vec<[f64; 3]> =
            houses.iter().map(|h| [h.x, grid.at(cx + h.x / ground_scale, cy + h.z / ground_scale), h.z]).collect();
        let mut paths = lifts.paths();
        paths.extend(&house_feet);
        let pines = scatter_pines(&grid, &[], &paths, ground_scale, r.tree_m, 0.0, test.as_ref());

        let mut layers: BTreeMap<(&'static str, bool), Vec<f32>> = BTreeMap::new();
        let mut put = |mesh: &'static str, prop: bool, inst: [f32; 8]| layers.entry((mesh, prop)).or_default().extend(inst);
        let cable_height = look::number(&["lift3d", "cableHeight"]);
        for pylon in &lifts.pylons {
            let stretch = (pylon.top[1] - pylon.foot[1]) / lift_m - cable_height;
            put(lift_look(pylon.kind, pylon.variant, world).pylon, false, instance(pylon.top, pylon.yaw, pylon.pitch, stretch, 1.0));
        }
        for station in &lifts.stations {
            let kit = lift_look(station.kind, station.variant, world);
            let mesh = if station.middle { kit.middle_station } else { kit.station };
            put(mesh, false, station_instance(station));
            // Over a station whose lift's status is known, a ball in it, seen from afar too.
            if station.status != STATION_UNKNOWN {
                let at = [station.at[0], station.at[1] + STATUS_BALL_RISE_M, station.at[2]];
                let mut ball = instance(at, 0.0, STATUS_BALL_FROM, STATUS_BALL_PX, STATUS_BALL_M / lift_m);
                ball[7] = 10.0 + f32::from(station.status);
                put("statusBall", false, ball);
            }
        }
        // Where a lift goes on past the land's edge, and the pistes' tunnels' portals.
        for mark in &lifts.marks {
            put(mark.model, false, instance(mark.at, mark.yaw, 0.0, 0.0, 1.0));
        }
        let kit = prop_kit(world);
        for pine in &pines {
            put(kit.snowy_tree, true, instance(pine.foot, turn_of(pine.foot), 0.0, 0.0, pine.size / PROP_SIZE));
        }
        for (house, &foot) in houses.iter().zip(&house_feet) {
            put(kit.houses[roof_of(house.shade())], true, instance(foot, house.yaw, 0.0, 0.0, house.size()));
        }
        let terrain_look = (world == World::Realistic).then(|| {
            let trees: Vec<[f64; 2]> = pines.iter().map(|p| [p.foot[0], p.foot[2]]).collect();
            terrain_look(&grid.heights, n, 2.0 * half_m, &trees)
        });
        let layers = layers
            .into_iter()
            .map(|((mesh, prop), instances)| MeshLayer {
                mesh: mesh.to_owned(),
                sizing: if prop { Sizing::Prop } else { Sizing::Lift },
                instances: bytes(&instances),
            })
            .collect();
        let ground_at = |[x, z]: [f64; 2]| grid.at(cx + x / ground_scale, cy + z / ground_scale);
        let square = towns::Square { origin: land.origin, unit_m: land.unit_m, centre, half, ground_scale };
        let stations: Vec<[f64; 2]> = lifts.stations.iter().map(|s| [s.at[0], s.at[2]]).collect();
        let valley = towns::valley_roads(roads, villages, &stations, &square, &ground_at);
        let mut under = village_shapes(villages, half_m, piste_px);
        under.extend(road_shapes(&valley, land.origin, land.unit_m, centre, half, ground_scale, piste_px));
        let pistes = (!painted.is_empty() || !under.is_empty()).then(|| {
            let mut map = piste_map(painted, centre, half, ground_scale, piste_px);
            map.shapes.splice(0..0, under);
            map
        });
        let place_labels: Vec<MapLabel> = labels
            .iter()
            .map(|l| {
                let (rank, reach) = match l.class {
                    PlaceClass::Hamlet => (0.0, 0.8),
                    PlaceClass::Village => (1.0, 2.0),
                    PlaceClass::Town => (2.0, 4.0),
                    PlaceClass::City => (3.0, 4.0),
                };
                MapLabel {
                    kind: LabelKind::Place,
                    name: l.name.clone(),
                    at: [l.x, ground_at([l.x, l.z]), l.z],
                    rank,
                    reach,
                    lift_type: None,
                    colour: None,
                    open: None,
                    line: None,
                }
            })
            .collect();

        // Framed: the outline's points and the lifts' stations, on the land; seen from the way that
        // shows most of its stations and pistes, up its lifts (camera::best_resort_view).
        let on_land = |[px, py]: [f64; 2]| {
            let (x, z) = ((px - cx) * ground_scale, (py - cy) * ground_scale);
            [x, grid.at(px, py), z]
        };
        let stations: Vec<[f64; 3]> = lifts.stations.iter().map(|s| s.at).collect();
        let mut framed: Vec<[f64; 3]> = view.outline.iter().map(|&p| on_land(p)).collect();
        framed.extend(&stations);
        let mut seen = stations.clone();
        for piste in &view.pistes {
            let points = piste.line.as_deref().or_else(|| piste.areas.as_ref().and_then(|a| a.first()).map(Vec::as_slice)).unwrap_or(&[]);
            seen.extend(points.iter().step_by(4).map(|&p| on_land(p)));
        }
        let ups: Vec<[f64; 2]> = view
            .lifts
            .iter()
            .map(|l| [(l.line[1][0] - l.line[0][0]) * ground_scale, (l.line[1][1] - l.line[0][1]) * ground_scale])
            .collect();
        // What a tap can pick: the lifts' lines a little over the ground (between it and the cable), the
        // pistes' on it, a point every 40 m at most so they follow the land (as the web's resort.ts).
        let on_land_up = |[px, py]: [f64; 2], up: f64| {
            let p = on_land([px, py]);
            [p[0], p[1] + up, p[2]]
        };
        let along = |points: &[[f64; 2]], up: f64| -> Vec<[f64; 3]> {
            let mut out = Vec::new();
            for (k, &p) in points.iter().enumerate() {
                if k == 0 {
                    out.push(on_land_up(p, up));
                    continue;
                }
                let q = points[k - 1];
                let steps = (((p[0] - q[0]).hypot(p[1] - q[1]) * ground_scale) / 40.0).ceil().max(1.0) as usize;
                for i in 1..=steps {
                    let f = i as f64 / steps as f64;
                    out.push(on_land_up([q[0] + (p[0] - q[0]) * f, q[1] + (p[1] - q[1]) * f], up));
                }
            }
            out
        };
        let lift_up = cable_height * lift_m * 0.6;
        let lift_lines: Vec<Vec<[f64; 3]>> =
            view.lifts.iter().map(|l| along(if l.path.is_empty() { &l.line } else { &l.path }, lift_up)).collect();
        let piste_lines: Vec<Option<Vec<[f64; 3]>>> = view.pistes.iter().map(|p| p.line.as_ref().map(|l| along(l, 0.0))).collect();
        let piste_rings: Vec<Option<Vec<[f64; 3]>>> = view
            .pistes
            .iter()
            .map(|p| p.areas.as_ref().and_then(|a| a.first()).map(|ring| ring.iter().map(|&q| on_land(q)).collect()))
            .collect();
        // The names: the places', each lift's halfway along it (the longer first), each piste's halfway
        // along its line or inside its area; a lift or piste with neither name nor number has none.
        let named = |name: &Option<String>, reference: &Option<String>| {
            name.as_ref().filter(|n| !n.is_empty()).or(reference.as_ref().filter(|n| !n.is_empty())).cloned()
        };
        let mut labels = place_labels;
        for (k, ((lift, info), line)) in view.lifts.iter().zip(&view.lift_info).zip(&lift_lines).enumerate() {
            let (Some(name), Some(at)) = (named(&info.name, &info.reference), midway(line)) else { continue };
            let lift_type = lift.facts.lift_type.clone();
            labels.push(MapLabel {
                kind: LabelKind::Lift,
                name,
                at,
                rank: info.length_m / 1000.0,
                reach: 2.0,
                lift_type,
                colour: None,
                open: None,
                line: Some(k),
            });
        }
        for (k, (piste, info)) in view.pistes.iter().zip(&view.piste_info).enumerate() {
            let at = match (&piste_lines[k], &piste_rings[k]) {
                (Some(line), _) => midway(line),
                (None, Some(ring)) => inside(ring).map(|[x, z]| [x, ground_at([x, z]), z]),
                _ => None,
            };
            let (Some(name), Some(at)) = (named(&info.name, &info.reference), at) else { continue };
            labels.push(MapLabel {
                kind: LabelKind::Piste,
                name,
                at,
                rank: 0.0,
                reach: 1.3,
                lift_type: None,
                colour: Some(piste.colour),
                open: None,
                line: piste_lines[k].as_ref().map(|_| k),
            });
        }
        let pick_lifts = view.lifts.iter().map(|l| l.facts.clone()).zip(view.lift_info.iter().cloned()).collect();
        let pick_pistes = view.pistes.iter().map(|p| p.colour).zip(view.piste_info.iter().cloned()).collect();
        let resort = ResortFrame {
            lift_lines,
            piste_lines,
            piste_rings,
            lifts: pick_lifts,
            pistes: pick_pistes,
            lift_kinds: view.lifts.iter().map(|l| l.kind).collect(),
            lift_open: view.lifts.iter().map(|l| l.open).collect(),
            lift_preparation: view.lifts.iter().map(|l| l.preparation).collect(),
            network: std::sync::OnceLock::new(),
            labels,
            framed,
            seen,
            ups,
            grid,
            centre,
            ground_scale,
            pitch: look::number(&["resort", "pitchDeg"]).to_radians(),
            turn: look::number(&["resort", "turnsPerMinute"]) * 2.0 * PI / 60.0,
            tree_m: r.tree_m,
            half,
            piste_shapes: view.pistes.clone(),
            piste_infos: view.piste_info.clone(),
            square,
        };
        let figure_name = figure_for(Activity::Ski, None, world);
        let figure = models::figure(figure_name).expect("every sport has a figure");
        let view0 = View { target: [0.0; 3], distance: half_m * 2.5, yaw: 0.0, pitch: resort.pitch };
        Scene {
            meta,
            ground: Ground::Snow,
            world,
            terrain,
            terrain_look,
            pistes,
            street: None,
            layers,
            cables: lifts.cable_segments.clone(),
            // No route: one point far off and a run that never starts, so nothing of it is drawn.
            points: vec![1e7, 0.0, 1e7, 0.0],
            runs: vec![Run { offset: 0, count: 1, start: 1e9 }],
            longest_run: 0,
            figure,
            figure_name,
            figure_unit: lift_m,
            jackets: vec![look::color(&["skierLook", "torso"])],
            px_m: lift_m,
            half_m,
            lng_lat: [land.lng, land.lat],
            day_start: 0.0,
            duration: 0.0,
            places: Whereabouts::default(),
            resort: Some(resort),
            live: Mutex::new(Live {
                lifts,
                motion: None,
                rig: Rig::new(),
                cam: view0,
                wide: view0,
                wide_distance: 0.0,
                prop_unit: r.tree_m,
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
                touched: false,
                first_distance: 0.0,
                drawn: None,
                glide: None,
                hour: look::number(&["resort", "hour"]),
                layers: PLACES_ONLY,
                picked: None,
                ground: Vec::new(),
                marked: 0,
                you: None,
                fly: None,
                routes: Vec::new(),
                shown_route: None,
            }),
        }
    }

    /// A resort's frame: the orbit where the fingers left it (turning by itself till touched), the
    /// chairs going round, the sun at the look's hour; no figures, trails or grooves.
    fn resort_frame(&self, live: &mut Live, r: &ResortFrame, dt: f64, w: f64, h: f64) -> Frame {
        if live.size != (w, h) {
            if live.first_distance == 0.0 {
                let [cx, cy] = r.centre;
                let ground = |x: f64, z: f64| r.grid.at(x / r.ground_scale + cx, z / r.ground_scale + cy);
                let best = best_resort_view(&r.framed, &r.seen, &r.ups, &ground, r.pitch, w, h);
                live.cam = best;
                live.wide = best;
                live.first_distance = best.distance;
            }
            live.wide.distance = fit_distance(&live.wide, &r.framed, w, h);
            live.wide_distance = live.wide.distance;
            live.size = (w, h);
        }
        live.real += dt;
        live.sway += dt;
        if !live.touched {
            live.cam.yaw += r.turn * dt;
        }
        if let Some(mut glide) = live.glide {
            let step = glide.log_left * (1.0 - (-dt / GLIDE_S).exp());
            live.zoom_at(step.exp(), glide.x, glide.y, glide.w, glide.h);
            glide.log_left -= step;
            live.glide = (glide.log_left.abs() > 1e-3).then_some(glide);
        }
        if let Some(fly) = live.fly {
            let k = 1.0 - (-dt / GLIDE_S).exp();
            let [x, z] = fly.at;
            let to = [x, r.ground(x, z), z];
            for (at, to) in live.cam.target.iter_mut().zip(to) {
                *at += (to - *at) * k;
            }
            let mut left = (0..3).map(|i| live.cam.target[i] - to[i]).fold(0.0, |a: f64, d| a.hypot(d));
            if let Some(distance) = fly.distance {
                live.cam.distance *= (distance / live.cam.distance).powf(k);
                left = left.max((live.cam.distance - distance).abs());
            }
            if let Some(yaw) = fly.yaw {
                live.cam.yaw += (yaw - live.cam.yaw) * k;
                left = left.max((live.cam.yaw - yaw).abs() * live.cam.distance);
            }
            if left < FLY_DONE_M {
                live.cam.target = to;
                live.cam.distance = fly.distance.unwrap_or(live.cam.distance);
                live.cam.yaw = fly.yaw.unwrap_or(live.cam.yaw);
                live.fly = None;
            }
        }
        let t = live.real;
        let mut chairs: BTreeMap<&'static str, Vec<f32>> = BTreeMap::new();
        for chair in live.lifts.place_chairs(t, 0, t, true, dt) {
            let kit = lift_look(chair.kind, chair.variant, self.world);
            let mesh = if chair.occupied { kit.ridden_chair } else { kit.chair };
            chairs.entry(mesh).or_default().extend(instance(chair.at, chair.yaw, chair.pitch, chair.stretch.unwrap_or(0.0), 1.0));
        }
        let [lng, lat] = self.lng_lat;
        let sun = sun_position(&self.meta.date, lat, lng, live.hour * 3600.0, f64::from(self.meta.utc_offset_s) / 3600.0);
        let (sun_dir, sun_color) = sun.map_or(([0.0, 1.0, 0.0], [1.0, 1.0, 1.0]), |s| {
            let light = sun_light(s.elevation, s.azimuth);
            (light.dir, light.color)
        });
        let view = live.cam;
        // The pistes' and lifts' names on the snow at the size this zoom has.
        let on_snow = !live.ground.is_empty();
        let fades = if on_snow && (live.layers.pistes || live.layers.lifts) {
            trailrider_core::ground_text::shown(view.distance * 2.0 * (FOVY / 2.0).tan() / h)
        } else {
            [0.0; 4]
        };
        let kinds = [live.layers.pistes, live.layers.lifts].map(|on| if on { 1.0 } else { 0.0 });
        let still = live.glide.is_none() && live.fly.is_none() && (live.touched || r.turn == 0.0) && live.drawn == Some((view, w, h));
        live.drawn = Some((view, w, h));
        Frame {
            view_proj: for_gl(view_projection(&view, w / h)),
            view_proj_unit_depth: view_projection(&view, w / h).iter().map(|&v| v as f32).collect(),
            eye: f32s(eye_of(&view)),
            sun_dir: f32s(sun_dir),
            sun_color: f32s(sun_color),
            fog_near: (live.wide_distance * trailrider_core::look::look().shading.fog_near) as f32,
            fog_far: (live.wide_distance * trailrider_core::look::look().shading.fog_far) as f32,
            time: 0.0,
            prop_unit: r.tree_m as f32,
            groove_half_m: 0.0,
            trail_count: 0,
            chairs: chairs
                .into_iter()
                .map(|(mesh, instances)| MovingLayer { mesh: mesh.to_owned(), instances: bytes(&instances) })
                .collect(),
            figures: Vec::new(),
            bones: Vec::new(),
            clip_s: 0.0,
            total_s: 0.0,
            done_fraction: 0.0,
            playing: true,
            whereabout: -1,
            labels: screen_labels(r, &view, live.layers, w, h, live.wide_distance, on_snow),
            ground_ems: trailrider_core::ground_text::EMS_M.iter().map(|&e| e as f32).collect(),
            ground_fades: fades.iter().map(|&f| f as f32).collect(),
            ground_kinds: kinds.to_vec(),
            marked: live.marked,
            still,
            you: live.you.map(|you| you_on_screen(r, &view, you, w, h)),
            route_end: route::route_end_on_screen(r, live, &view, w, h),
        }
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

#[cfg(test)]
mod locate_tests {
    use super::*;

    #[test]
    fn the_camera_stands_downhill_looking_up() {
        // Rising to the north (-z) and a little to the east (+x): the eye goes the other way.
        let ground = |x: f64, z: f64| 0.1 * x - 0.5 * z;
        let yaw = uphill_yaw(ground, 0.0, 0.0).expect("a slope");
        let (sin, cos) = yaw.sin_cos();
        assert!(ground(sin * 100.0, cos * 100.0) < ground(-sin * 100.0, -cos * 100.0), "eye downhill: {yaw}");
        assert!((sin + 0.1 / 0.26f64.sqrt()).abs() < 1e-9 && (cos - 0.5 / 0.26f64.sqrt()).abs() < 1e-9, "{yaw}");
    }

    #[test]
    fn the_flat_has_no_way_down() {
        assert!(uphill_yaw(|_, _| 1000.0, 0.0, 0.0).is_none());
        assert!(uphill_yaw(|x, _| 0.01 * x, 0.0, 0.0).is_none());
    }

    #[test]
    fn a_turn_goes_the_short_way_round() {
        assert!((nearest_turn(0.1, 2.0 * PI - 0.1) - -0.1).abs() < 1e-12);
        assert!((nearest_turn(7.0 * PI + 0.1, 0.0) - 8.0 * PI).abs() < 1e-12);
        assert!((nearest_turn(1.0, 1.5) - 1.5).abs() < 1e-12);
    }
}
