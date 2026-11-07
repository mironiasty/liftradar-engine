// The live preview: a route replayed over 3D terrain under that day's sun, by a solid figure, with
// the lifts it rode. Ported from offline-map's daygen viewer (main.ts there), which drove a page of
// its own; here the app drives it through src/animation-api.d.ts. One rider, followed by the camera:
// at a multiple of real time, or fitted into a set length, where the camera is planned ahead.

import * as d from "typegpu/data";
import type { Player, PlayerFrame, PlayerOptions, PlayerPace, RecognisedLift, Recorder, ShotTuning, createPlayer as CreatePlayer, createRecorder as CreateRecorder } from "../animation-api";
import { SPEED_STOPS, STATE_LIFT, autoResize, projection, rgb, type Day, type DayMeta } from "./common.ts";
import { cyclist, mountainBiker } from "./cyclistMesh.ts";
import { LOOK } from "./look.ts";
import { FANTASY_PROPS, createLiftsStage, createSolidPropStage, withLift, type LiftParts } from "./meshes.ts";
import { FANTASY_FIGURE } from "./horseMesh.ts";
import { FOVY, cameraMatrices, createOrbit, projectToScreen } from "./orbit.ts";
import { withFigures, type Figure } from "./rig.ts";
import { STATE_HIDDEN, bridgeGaps, splitRuns } from "./runs.ts";
import { paintPistes } from "./pistes.ts";
import { runner } from "./runnerMesh.ts";
import { LIFT_PIECES, createDayScene } from "./scene.ts";
import { skier } from "./skierMesh.ts";
import { snowboarder } from "./snowboarderMesh.ts";
import { createToonStage } from "./sprites.ts";
import type { LiftType, Pine, Pylon, Stage, Station, Vec3 } from "./stage.ts";
import { sunLight, sunPosition } from "./sun.ts";
import { heightAt, loadHeightGrid, loadMapImage, type HeightGrid, type MapLand } from "./terrain.ts";

const MARGIN_M = 700; // terrain around the runs
const HILL_RELIEF_M = 300; // land rising less than this, top to bottom, gets taller hills on the street map
const RIDE_MARGIN_M = 1500; // land around a ride
const RIDE_MARGIN = 0.3; // ...and this part of its width on top
const RIDE_DETAIL_M = 14000; // a scene this wide can use the finest elevation tiles
const RIDE_MAP_PX = 2048; // the street map's width: one picture of the whole ride, about 64 tiles
const PISTE_MAP_PX = 2048; // the pistes' picture, over the same square: a few metres a pixel on a ski day
const RIDE_PARTS_S = 21; // seconds around a moment that say if a mountain ride is climbing there
const RIDE_CLIMB_MPS = 0.15;
const FIT_REACH = 0.82; // the wide view fits the day into this much of the free space
const FIT_TRACK_S = 30; // how often along the day it checks you are in it
const PITCH = 0.55; // ~31 degrees: steep enough to see the runs, low enough to feel the slopes
const HOLD_S = 2; // pause on the finished picture before the race restarts
const MIN_LIFT_S = 60; // shorter "lift" stretches are misdetections
const MIN_LIFT_GAIN_M = 40;
const JOIN_M = 45; // rides whose cables run this close side by side are the same lift
const JOIN_FAR_M = 60; // ...and this close too, if they top out at the same height: GPS can drift that far,
const JOIN_TOP_M = 25; // but real neighboring lifts start at about 80 m apart, or end at different heights
const JOIN_COS = Math.cos((12 * Math.PI) / 180); // ...and point the same way, within 12 degrees
const MIDDLE_M = 200; // a lift ending this close to where another starts, going on the same way,
const MIDDLE_COS = Math.cos((30 * Math.PI) / 180); // ...within 30 degrees, shares a middle station with it
const LIFT_MPS = 5; // a chairlift's usual speed, for a lift whose rides give no speed
const LEAD_S = 60; // "as skied" starts this long before the first run
const MIN_GRID_N = 320; // terrain points along one side
const MAX_GRID_N = 640;
const GRID_M = 20; // metres between terrain points, as long as MAX_GRID_N allows it
const WIDE_VIEW_PX = 1000; // cartoon sizes are pixels of a view this wide across the scene
const FOLLOW_PITCH = 0.75; // higher than the wide view, so the slope behind you doesn't get in the way
const FOLLOW_SETTLE_S = 0.15; // real seconds for the camera to catch up with you
const FOLLOW_TURN_S = 0.6; // ...and to swing round behind you
const FOLLOW_HEADING_SAMPLES = 6; // your direction, over this many samples each way: the turns of a run are too quick to chase
const SKI_TURNS = { samples: 5, maxPerSample: (25 * Math.PI) / 180 }; // skis point the way you went over this many samples each way, swinging no faster than this
const BODY_TURNS = { samples: 14, maxPerSample: (10 * Math.PI) / 180 }; // the upper body stays quiet, facing down the run while the skis turn under it
const MAX_LEAN = 0.6;
const CYCLE_RATE = 9; // radians a second: about 90 turns of a crank, or 86 strides, a minute
const EASE_S = { yaw: 0.12, body: 0.4, pitch: 0.2, lean: 0.3, crouch: 0.4 }; // real seconds, so the pose stays calm at any replay speed
// Staying inside an area this wide for this long is a stop, however much the position wanders:
// indoors the GPS drifts for minutes, hundreds of metres in all, while you sit having lunch.
const STOP_AREA_M = 60;
const STOP_MIN_S = 90;
// Indoors the drift can wander further than that: stops this close together, in this wide an area
// and at the same height, are one long stop in one building.
const STOP_JOIN_S = 180;
const STOP_JOIN_AREA_M = 250;
const STOP_JOIN_CLIMB_M = 15;
const TRACK_SMOOTH_SAMPLES = 3; // off the runs and lifts, your position is averaged this many samples each way
const TRACK_HEADING_S = 9; // ...and your direction and speed taken over this many seconds each way
const TRACK_STILL_KMH = 3; // slower than this you keep facing the way you were
const TRACK_TURN = 0.08; // how much of the way round to a new direction you turn each frame

// A set-length replay, as for 45 seconds: real seconds for each part of the day, then a hold on the
// finished picture. Other lengths keep the same shares.
const QUICK_S = { highlight: 13, run: 21, lift: 6.5, rest: 0.5 }; // stops are all but cut out: you stand still, so nothing jumps
const QUICK_LENGTH_S = 41;
const QUICK_HOLD_S = 4;
const QUICK_STILL_M = 4; // moving less than this per sample counts as stopped, and is all but cut, even in a run
const QUICK_SPEED_SAMPLES = 5; // the pace evens out speed over this many moving samples each way
const QUICK_MAX_GLIDE_M = 1000; // a recording gap up to this long is glided over; a longer one is a cut, a straight line would be a guess
const QUICK_HIGHLIGHTS = 3; // your longest runs and your fastest
const QUICK_DOUBLING_S = 0.25; // the replay speed changes no faster than doubling in this long, so it never jolts
const QUICK_CHAIR_RATE = 40; // an idle lift's chairs keep this replay speed: any faster and they would strobe
const QUICK_LIFT_JOIN_S = 0.15; // a lift you board shifts this fast to bring a chair under you, then runs at your speed
const QUICK_LIFT_RELEASE_S = 0.4; // ...and slows back to the idle speed this fast when you get off
// Following in the 45 second replay is planned ahead, since where you will be is known.
const SHOT_FPS = 30; // steps of the plan
const SHOT_MOVE_S = 1; // the camera's path smooths yours over about this long each way
const SHOT_REACH_S = 1.5; // it keeps in frame where you are this long either way
const SHOT_FRAME = 0.27; // you stay within this part of the camera's distance from the middle of the picture, up and down
const SHOT_TURN_S = 4; // it lines up with the way you are travelling over about this long each way...
const SHOT_MAX_TURN = (45 * Math.PI) / 180; // ...this far at most from the wide view, so you never lose the mountain...
const SHOT_TURN_RATE = (10 * Math.PI) / 180; // ...and no faster than this, in radians each second
const SHOT_ZOOM = { highlight: 1, run: 1.5, lift: 2.4, rest: 1.5 }; // how far back each part is shot, at least
const SHOT_OPEN_S = 2.5; // zooming in from the whole mountain
const SHOT_CLOSE_S = 3; // ...and back out to the finished day
const SHOT_SETTLE_S = 0.8; // gliding into the shot when you switch to it

const TRAILS: Record<string, { seconds: number; fadePower: number; minAlpha: number }> = {
  short: { seconds: 30, fadePower: 1.8, minAlpha: 0 },
  long: { seconds: 120, fadePower: 1.3, minAlpha: 0 },
  day: { seconds: Infinity, fadePower: 0.6, minAlpha: 0.55 }, // a ride draws itself, and stays (a ski day leaves grooves)
};


class PlayerError extends Error {
  constructor(readonly code: "webgpu" | "tiles" | "no-runs", readonly detail?: string) {
    super(code);
  }
}

export const createPlayer: typeof CreatePlayer = (canvas, day, options) => {
  let pace: PlayerPace = options.pace;
  let shot: ShotTuning = options.shot ?? {};
  let playing = true;
  let seekTo: number | null = null;
  let destroyed = false;
  let frameId = 0;
  const cleanups: (() => void)[] = [];

  start(canvas, day, options, {
    pace: () => pace,
    shot: () => shot,
    playing: () => playing,
    takeSeek: () => { const f = seekTo; seekTo = null; return f; },
    destroyed: () => destroyed,
    onCleanup: (cleanup: () => void) => cleanups.push(cleanup),
    schedule: (frame: (now: number) => void) => { frameId = requestAnimationFrame(frame); },
    startAt: performance.now(),
    size: () => [canvas.clientWidth, canvas.clientHeight],
    watchSize: (onResize: () => void) => autoResize(canvas, onResize),
  }).catch(err => {
    if (destroyed) return;
    console.error(err);
    options.onStatus(err instanceof PlayerError ? { error: err.code, detail: err.detail } : { error: "failed", detail: String(err?.message ?? err) });
  });

  const player: Player = {
    setPace(next) { pace = next; },
    setShot(next) { shot = next; },
    play() { playing = true; },
    pause() { playing = false; },
    get playing() { return playing; },
    seek(fraction) { seekTo = Math.min(1, Math.max(0, fraction)); },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(frameId);
      cleanups.splice(0).forEach(cleanup => cleanup());
    },
  };
  return player;
};

/**
 * Draws the animation frame by frame for a video, as fast as the caller asks for frames: the same
 * frames the preview would show, at a fixed size, on a clock that only moves with `draw`.
 */
export const createRecorder: typeof CreateRecorder = (canvas, day, options) => {
  // Laid out at half the video's pixels, as the preview is on a 2× screen, so figures, lines and
  // the framing look as they do there.
  const size: [number, number] = [options.width / RECORD_SCALE, options.height / RECORD_SCALE];
  let next: ((now: number) => void) | null = null;
  let latest: PlayerFrame | null = null;
  let gpu: { settled(): Promise<void> } | null = null;
  let destroyed = false;
  const cleanups: (() => void)[] = [];

  start(canvas, day, { ...options, onFrame: frame => { latest = frame; } }, {
    pace: () => options.pace,
    playing: () => true,
    takeSeek: () => null,
    destroyed: () => destroyed,
    onCleanup: (cleanup: () => void) => cleanups.push(cleanup),
    schedule: (frame: (now: number) => void) => { next = frame; },
    onScene: scene => { gpu = scene; },
    startAt: 0,
    size: () => size,
    watchSize: (onResize: () => void) => {
      canvas.width = options.width;
      canvas.height = options.height;
      onResize();
      return () => {};
    },
  }).catch(err => {
    if (destroyed) return;
    console.error(err);
    options.onStatus(err instanceof PlayerError ? { error: err.code, detail: err.detail } : { error: "failed", detail: String(err?.message ?? err) });
  });

  return {
    draw(seconds) {
      const frame = next;
      if (!frame) throw new Error("the recorder is not ready");
      next = null;
      frame(seconds * 1000);
      return latest!;
    },
    settled: () => gpu?.settled() ?? Promise.resolve(),
    destroy() {
      destroyed = true;
      cleanups.splice(0).forEach(cleanup => cleanup());
    },
  } satisfies Recorder;
};
const RECORD_SCALE = 2;

type Control = {
  pace(): PlayerPace;
  /** The 30 s / 45 s camera's tuning; the recorder's stays as given. */
  shot?(): ShotTuning;
  playing(): boolean;
  takeSeek(): number | null;
  destroyed(): boolean;
  onCleanup(cleanup: () => void): void;
  schedule(frame: (now: number) => void): void;
  /** The clock's reading when the animation starts, in ms. */
  startAt: number;
  /** The view's size in CSS pixels. */
  size(): readonly [number, number];
  /** Keeps the canvas's pixels matched to the view's size, calling `onResize` on each change. */
  watchSize(onResize: () => void): () => void;
  /** Hears of the scene once it exists. */
  onScene?(scene: { settled(): Promise<void> }): void;
};

/** The figure for a sport, and for a bike ride the kind of bike. */
function figureFor(activity: PlayerOptions["activity"], kind: DayMeta["kind"]): Figure {
  if (activity === "board") return snowboarder;
  if (activity === "bike") return kind === "mountain" ? mountainBiker : cyclist;
  if (activity === "run") return runner;
  return skier;
}

async function start(canvas: HTMLCanvasElement, day: Day, options: PlayerOptions, control: Control) {
  if (!navigator.gpu) throw new PlayerError("webgpu");
  // A browser can have WebGPU but no GPU it will use (a blocklisted driver, an emulator).
  if (!(await navigator.gpu.requestAdapter())) throw new PlayerError("webgpu", "no adapter");
  const { meta } = day;
  const DATE = meta.date;
  const s = new Float32Array(day.samples); // a copy: gaps inside runs get bridged
  const altitudes = day.altitude;
  const ride = meta.kind; // a bike ride or a run: all of it is one long run, with no lifts
  const runs = ride || meta.one_run ? meta.activities.map(a => ({ ...a })) : splitRuns(meta, s, altitudes);
  if (runs.length === 0) throw new PlayerError("no-runs");
  bridgeGaps(s, runs); // the scene draws every sample, so glide over recording gaps inside a run
  const proj = projection(meta);

  // The scene: a square of terrain around the whole route.
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const r of runs) {
    for (let i = r.offset; i < r.offset + r.count; i++) {
      x0 = Math.min(x0, s[i * 4]); x1 = Math.max(x1, s[i * 4]);
      y0 = Math.min(y0, s[i * 4 + 1]); y1 = Math.max(y1, s[i * 4 + 1]);
    }
  }
  const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2;
  const [lng, lat] = proj.toLngLat(cx, cy);
  const groundScale = Math.cos((lat * Math.PI) / 180); // mercator metres -> ground metres
  // A long ride keeps away from the edge of the scene too, where the land fades out.
  const widest = Math.max(x1 - x0, y1 - y0) * groundScale;
  const halfM = widest / 2 + (ride ? RIDE_MARGIN_M + widest * RIDE_MARGIN : MARGIN_M);
  options.onStatus("terrain");
  const figureScale = meta.figure_scale ?? LOOK.figureScale;
  // Sized from the pixels of the wide view, so figures look the same on any route.
  const gridN = Math.min(MAX_GRID_N, Math.max(MIN_GRID_N, Math.ceil(2 * halfM / GRID_M) + 1));
  const pxM = ((2 * halfM) / WIDE_VIEW_PX) * figureScale; // a cartoon size unit, in metres
  // A long ride covers far more ground than a ski day: coarser tiles, or thousands of them.
  const heightZoom = Math.max(9, Math.min(14, Math.round(14 - Math.log2(Math.max(1, (2 * halfM) / RIDE_DETAIL_M)))));
  const grid = await loadHeightGrid(meta, cx, cy, halfM / groundScale, gridN, heightZoom)
    .catch(err => { throw new PlayerError("tiles", err.message); });
  if (control.destroyed()) return;

  if (ride === "road" || ride === "run") {
    // Flat land gets taller hills, from the lowest ground up so water stays where it is. Only flat
    // land: real mountains made taller would hide the rider.
    const lowest = grid.heights.reduce((low, h) => Math.min(low, h));
    const relief = grid.heights.reduce((high, h) => Math.max(high, h)) - lowest;
    const taller = Math.min(LOOK.rides.hillScale, Math.max(1, HILL_RELIEF_M / Math.max(relief, 1)));
    grid.heights.forEach((h, k) => { grid.heights[k] = lowest + (h - lowest) * taller; });
  }
  const groundAt = heightAt;
  const clearM = 6; // draw tracks slightly above the ground so they are not swallowed by it

  // Every run's samples in world metres around the centre, packed run after run.
  const total = runs.reduce((n, r) => n + r.count, 0);
  const points = new Float32Array(total * 4);
  const packed: PackedRun[] = [];
  let o = 0;
  const downhill = [0, 0];
  const dayStart = Math.min(...runs.map(r => r.start_tod)) - LEAD_S;
  for (const r of runs) {
    packed.push({ offset: o, count: r.count, start: r.start_tod - dayStart, person: 0 });
    for (let i = r.offset; i < r.offset + r.count; i++, o++) {
      const lx = s[i * 4], ly = s[i * 4 + 1];
      points.set([(lx - cx) * groundScale, groundAt(grid, lx, ly) + clearM, (ly - cy) * groundScale, s[i * 4 + 2]], o * 4);
    }
    const end = r.offset + r.count - 1;
    downhill[0] += s[end * 4] - s[r.offset * 4];
    downhill[1] += s[end * 4 + 1] - s[r.offset * 4 + 1];
  }

  // A ride or a run goes over the street map, repainted in flat colors.
  if (ride) options.onStatus("map");
  const mapLand = ride ? await loadMapImage(meta, cx, cy, halfM / groundScale, RIDE_MAP_PX, () => {})
    .catch(err => { throw new PlayerError("tiles", err.message); }) : null;
  if (control.destroyed()) return;
  // A ski day's pistes, painted on the snow; the trees keep off them.
  const pisteMap = ride ? null : paintPistes(meta, cx, cy, halfM / groundScale, groundScale, PISTE_MAP_PX);
  const ground = (x: number, y: number) => groundAt(grid, x, y);
  const { cableHeight, cableGap, chairSpacing, middleGap, pylonSpacing } = LOOK.lift3d;
  const liftSizes = { cableHeight: cableHeight * pxM, cableGap: cableGap * pxM, pylonSpacing: pylonSpacing * pxM,
                      chairSpacing: chairSpacing * pxM, middleGap: middleGap * pxM };
  const lifts = buildLifts(meta, s, altitudes, cx, cy, groundScale, ground, dayStart, liftSizes, 1);
  const track = buildTrack(meta.activities, meta, s, altitudes, dayStart, groundScale);
  const jackets = ride === "road" || ride === "mountain" ? [rgb(LOOK.rides[ride].jacket)] : undefined;
  const viewYaw = Math.atan2(downhill[0], downhill[1]);
  const pines = mapLand ? scatterProps(grid, points, mapLand, groundScale, pxM, viewYaw)
    : scatterPines(grid, points, lifts.paths, groundScale, pxM, viewYaw, pisteMap ? (x, z) => pisteMap.onPiste(x, z, halfM) : undefined);
  // Solid figures among the trees and houses; on the snow, the lift too. The fantasy map swaps each
  // for its counterpart: the hooded figure or the horse, firs and cottages, the rope lift.
  const fantasy = options.map === "fantasy";
  const cartoonFigure = figureFor(options.activity, ride);
  const figure = fantasy ? FANTASY_FIGURE.get(cartoonFigure) ?? cartoonFigure : cartoonFigure;
  const riderUnit = ride ? Math.min(pxM, LOOK.rides.riderMaxM) : pxM;
  // Solid props as big as the flat ones in the wide view, where flat ones are their size in pixels
  // (times the figure scale) and solid ones are seen from the wide view's distance: set by fitWide.
  let solidPropM = pxM;
  const propStage = (pines: Pine[], unit: number, bare: boolean) =>
    options.props === "flat" && !fantasy ? createToonStage(pines, unit, bare)
      : createSolidPropStage(pines, () => solidPropM, bare, fantasy ? FANTASY_PROPS : undefined);
  const stage: Stage = withFigures(ride
    ? propStage(pines, pxM, true)
    : withLift(propStage(pines, pxM, false), createLiftsStage(lifts.parts, pxM, fantasy ? "fantasy" : "cartoon")),
  figure, runs.length + 1, riderUnit, jackets);
  const placeOf = (t: number): Vec3 => {
    const run = runAt(t);
    if (run) {
      const [x, y, z] = sampleRun(points, run, (t - run.start) / meta.sample_s);
      return [x, y - clearM, z];
    }
    return lifts.riderPlace(t, 0)?.at ?? onGround(track(t));
  };
  const onGround = ([x, y]: Point): Vec3 => [(x - cx) * groundScale, groundAt(grid, x, y), (y - cy) * groundScale];
  const runAt = (t: number) => packed.find(r => t >= r.start && t <= r.start + (r.count - 1) * meta.sample_s);
  let facing = 0;
  /** You between runs and lifts, for the moments no run or chair shows you. */
  const offPiste = (t: number) => {
    const at = onGround(track(t));
    const [before, after] = [onGround(track(t - TRACK_HEADING_S)), onGround(track(t + TRACK_HEADING_S))];
    const [hx, hz] = [after[0] - before[0], after[2] - before[2]];
    const kmh = (Math.hypot(hx, hz) / (2 * TRACK_HEADING_S)) * 3.6;
    if (kmh >= TRACK_STILL_KMH) facing += shortestTurn(facing, Math.atan2(hx, hz)) * TRACK_TURN;
    return { at, kmh, pitch: Math.atan2(after[1] - before[1], Math.max(Math.hypot(hx, hz), 20 * pxM)) };
  };
  const skiHeadings = smoothHeadings(points, packed, SKI_TURNS);
  const bodyHeadings = smoothHeadings(points, packed, BODY_TURNS);
  const posed = new Map<PackedRun, Pose & { t: number }>();
  let rate = 1; // replay seconds per real second, just now
  /** Eases the pose towards `pose` in real time. A jump in replay time starts afresh. */
  const easePose = (run: PackedRun, pose: Pose, t: number, dt: number) => {
    const was = posed.get(run);
    const fresh = !was || Math.abs(t - was.t) > Math.max(10, rate);
    const next = { ...pose, t };
    if (!fresh) for (const key of Object.keys(EASE_S) as (keyof Pose)[]) {
      next[key] = was[key] + (pose[key] - was[key]) * (1 - Math.exp(-dt / EASE_S[key]));
    }
    posed.set(run, next);
    return next;
  };
  // How a figure crouches: skiers and cyclists at speed, a runner's stride lengthens sooner.
  const crouchAt = ride === "run" ? (kmh: number) => Math.min(1, kmh / 18) : (kmh: number) => Math.min(1, Math.max(0, (kmh - 20) / 40)) * 0.75;
  const longestRun = Math.max(...runs.map(r => r.count));
  const scene = await createDayScene(canvas, points, packed, stage, 1, ride ? "street" : "snow", fantasy ? "fantasy" : "cartoon");
  if (control.destroyed()) { scene.destroy(); return; }
  control.onCleanup(scene.destroy);
  control.onScene?.(scene);
  scene.setTerrain(grid.heights, gridN, mapLand?.image ?? pisteMap?.image);
  scene.setCables(lifts.cables);
  let swayTime = 0;

  // The wide view: on the downhill side of the route, looking back up the slopes, pulled back until
  // all of it fits. The camera follows the rider; drag to look around, pinch to zoom.
  let meanY = 0;
  for (let i = 0; i < total; i++) meanY += points[i * 4 + 1] / total;
  const wideView = { target: [0, meanY, 0] as [number, number, number], distance: halfM * 2.5, yaw: viewYaw, pitch: PITCH };
  let wideDistance = 0; // the camera's distance when the route just fits, where cartoon figures have their set size
  // Everywhere the route goes: the runs, the lifts' stations, and the stretches between them.
  const framed: Vec3[] = [...lifts.stations.map(({ at }) => at)];
  for (let i = 0; i < total; i += 7) framed.push([points[i * 4], points[i * 4 + 1], points[i * 4 + 2]]);
  const lastEnd = Math.max(...packed.map(r => r.start + (r.count - 1) * meta.sample_s));
  const duration = lastEnd + LEAD_S;
  for (let t = 0; t < duration; t += FIT_TRACK_S) framed.push(onGround(track(t)));
  const fitWide = () => {
    const [w, h] = control.size();
    if (w === 0 || h === 0) return;
    const half = [(w - 32) / w, (h - 32) / h]; // in clip units, 16 px in from each edge
    const view = { ...wideView };
    for (let k = 0; k < 8; k++) {
      const { raw } = cameraMatrices(view, w / h);
      let reach = 0;
      for (const place of framed) {
        const p = projectToScreen(raw, [...place], w, h);
        if (!p) { reach = 2; break; }
        const x = p.x / w * 2 - 1, y = 1 - p.y / h * 2;
        reach = Math.max(reach, Math.abs(x) / half[0], Math.abs(y) / half[1]);
      }
      view.distance *= reach / FIT_REACH;
    }
    wideView.distance = wideDistance = view.distance;
    solidPropM = (figureScale * wideDistance * Math.tan(FOVY / 2) * 2) / h;
  };
  control.onCleanup(control.watchSize(fitWide));
  fitWide();
  const { cam } = createOrbit(canvas, { target: [...wideView.target], yaw: 0, pitch: FOLLOW_PITCH, distance: (wideDistance * figureScale) / LOOK.toon.followZoom }, { wheel: false });
  options.onStatus("ready");

  const sunAt = (seconds: number) => sunPosition(DATE, lat, lng, seconds, meta.utc_offset_s / 3600);
  const highlights = ride ? [] : [
    ...[...packed].sort((a, b) => b.count - a.count).slice(0, QUICK_HIGHLIGHTS - 1),
    [...packed].sort((a, b) => topSpeed(points, b) - topSpeed(points, a))[0],
  ];
  /** How far you get in the sample from t, on the ground. Stops and long recording gaps don't count. */
  const metresAt = (t: number) => {
    if (track.leaps.some(([from, to]) => t >= from && t <= to)) return 0;
    if (lifts.riderAt(t, 0).riderLift < 0 && track.stops.some(([from, to]) => t >= from && t <= to)) return 0;
    const [a, b] = [placeOf(t), placeOf(t + meta.sample_s)];
    return Math.hypot(b[0] - a[0], b[2] - a[2]);
  };
  const partOfDay = (t: number): keyof typeof QUICK_S => {
    if (metresAt(t) < QUICK_STILL_M) return "rest";
    if (ride === "mountain") { // climbs pass quickly, like lifts, and the time goes to the descents
      const climb = (placeOf(t + RIDE_PARTS_S)[1] - placeOf(t - RIDE_PARTS_S)[1]) / (2 * RIDE_PARTS_S);
      return climb > RIDE_CLIMB_MPS ? "lift" : "run";
    }
    const run = runAt(t);
    if (run && highlights.includes(run)) return "highlight";
    if (run) return "run";
    return lifts.riderAt(t, 0).riderLift >= 0 ? "lift" : "run"; // the rest is getting about, so it isn't cut
  };
  /** How far a stop's end is from its start, shared out over its samples: wandering leaves you somewhere else. */
  const hopAt = (t: number) => {
    const stop = track.stops.find(([from, to]) => t >= from && t <= to);
    if (!stop || lifts.riderAt(t, 0).riderLift >= 0) return 0;
    const [a, b] = [placeOf(stop[0]), placeOf(stop[1] + meta.sample_s)];
    return (Math.hypot(b[0] - a[0], b[2] - a[2]) * meta.sample_s) / (stop[1] - stop[0] + meta.sample_s);
  };
  // A set length: the replay plus a hold on the finished picture, in the same proportion as daygen's 41 + 4 s.
  const holdOf = (seconds: number) => (seconds * QUICK_HOLD_S) / (QUICK_LENGTH_S + QUICK_HOLD_S);
  const paces = new Map<number, Pace>();
  const fitted = (seconds: number) => {
    if (!paces.has(seconds)) paces.set(seconds, buildPace(duration, meta.sample_s, partOfDay, metresAt, hopAt, seconds - holdOf(seconds)));
    return paces.get(seconds)!;
  };
  const shots = new Map<string, Shot>();
  const shotOf = (seconds: number, aspect: number) => {
    const tuning = control.shot?.() ?? options.shot ?? {};
    const key = `${seconds}:${aspect.toFixed(2)}:${tuning.zoom}:${tuning.reachS}:${tuning.frame}`;
    if (!shots.has(key)) shots.set(key, buildShot(fitted(seconds), placeOf, partOfDay, wideView.yaw, aspect, FOLLOW_PITCH, tuning));
    return shots.get(key)!;
  };
  // How far along the route you are, for the distance shown beside the preview.
  const ticks = Math.ceil(duration / meta.sample_s) + 1;
  const travelled = new Float64Array(ticks);
  for (let k = 1; k < ticks; k++) {
    const [a, b] = [track((k - 1) * meta.sample_s), track(k * meta.sample_s)];
    travelled[k] = travelled[k - 1] + Math.hypot(b[0] - a[0], b[1] - a[1]);
  }
  const doneAt = (t: number) => {
    const f = Math.min(ticks - 1, Math.max(0, t / meta.sample_s));
    const i = Math.floor(f), j = Math.min(i + 1, ticks - 1);
    return (travelled[i] + (travelled[j] - travelled[i]) * (f - i)) / Math.max(travelled[ticks - 1], 1e-6);
  };

  /** The day's sample the rider is at, at replay time t: the last one of the recording before, between them. */
  const sampleAt = (t: number) => {
    let at = 0;
    for (const a of meta.activities) {
      const since = t - (a.start_tod - dayStart);
      if (since < 0) break;
      at = a.offset + Math.min(a.count - 1, Math.floor(since / meta.sample_s));
    }
    return at;
  };

  let time = 0; // replay seconds since dayStart
  let settled = 0; // how far the view has glided into the planned shot
  let followed: { target: [number, number, number]; yaw: number } | null = null;
  let last = control.startAt;
  const frame = (now: number) => {
    if (control.destroyed()) return;
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;
    const pace = control.pace();
    const playing = control.playing();
    const quick = pace.kind === "fixed" ? fitted(pace.seconds) : null;
    const factor = pace.kind === "speed" ? pace.factor : 1;
    // The whole animation, hold included, in real seconds, and where in it replay time `time` is.
    const totalS = quick ? quick.total + holdOf(pace.kind === "fixed" ? pace.seconds : 0) : duration / factor + HOLD_S;
    const clipOf = (t: number) => (quick ? quick.clipAt(t) : t / factor);
    const timeOf = (clip: number) => (quick ? quick.timeAt(clip) : clip * factor);
    const seek = control.takeSeek();
    if (seek !== null) time = timeOf(seek * totalS);
    if (playing) {
      swayTime += dt;
      time = timeOf(clipOf(time) + dt);
      if (clipOf(time) > totalS) time = 0;
    }
    const t = Math.min(time, duration);
    rate = quick ? quick.rateAt(t) : factor;
    const sun = sunAt(dayStart + t);

    const [w, h] = control.size();
    let view = cam;
    if (quick && pace.kind === "fixed") {
      const clip = quick.clipAt(t);
      const shot = shotOf(pace.seconds, w / h).at(clip);
      settled += (1 - settled) * (1 - Math.exp(-dt / SHOT_SETTLE_S));
      // Out from and back to the whole route: 1 is the wide view.
      const wideness = Math.max(1 - settled, 1 - smooth(clip / SHOT_OPEN_S), smooth((clip - quick.total + SHOT_CLOSE_S) / SHOT_CLOSE_S));
      const near = Math.max(cam.distance * shot.zoom, shot.reach);
      view = {
        ...cam,
        target: wideView.target.map((v, i) => shot.target[i] + (v - shot.target[i]) * wideness) as typeof cam.target,
        distance: near * (wideView.distance / near) ** wideness,
        yaw: shot.yaw + cam.yaw + shortestTurn(shot.yaw + cam.yaw, wideView.yaw) * wideness,
        pitch: cam.pitch + (wideView.pitch - cam.pitch) * wideness,
      };
      followed = { target: [...view.target], yaw: view.yaw - cam.yaw };
    } else {
      settled = 0;
      const going = runAt(t);
      const you = going ? runPlace(points, going, (t - going.start) / meta.sample_s) : lifts.riderPlace(t, 0);
      const { at, heading } = you ?? { at: offPiste(t).at, heading: [Math.sin(facing), Math.cos(facing)] as const };
      const behind = Math.atan2(-heading[0], -heading[1]);
      followed ??= { target: [...at], yaw: behind };
      const catchUp = 1 - Math.exp(-dt / FOLLOW_SETTLE_S), swingRound = 1 - Math.exp(-dt / FOLLOW_TURN_S);
      followed.target = followed.target.map((v, i) => v + (at[i] - v) * catchUp) as typeof followed.target;
      followed.yaw += Math.atan2(Math.sin(behind - followed.yaw), Math.cos(behind - followed.yaw)) * swingRound;
      view = { ...cam, target: followed.target, yaw: followed.yaw + cam.yaw };
    }
    const { viewProj, eye } = cameraMatrices(view, w / h);
    const trail = TRAILS.day;
    stage.clear();
    lifts.placeChairs(stage, t, 0, swayTime, true, playing ? dt : 0);
    const cycle = (now / 1000) * CYCLE_RATE; // pedals and strides keep a steady beat
    placeSkiers(stage, points, skiHeadings, bodyHeadings, (r, pose) => easePose(r, pose, t, dt), packed, t, 1, meta.sample_s, clearM, 20 * pxM, cycle, crouchAt);
    const run = runAt(t);
    if (run) {
      facing = skiHeadings[run.offset + Math.floor((t - run.start) / meta.sample_s)]; // to carry on the same way afterwards
    } else if (!lifts.riderPlace(t, 0)) {
      const { at, kmh, pitch } = offPiste(t);
      stage.skier({ at, yaw: facing, body: facing, pitch, lean: 0, crouch: 0, tint: speedRgb(kmh), phase: cycle });
    }
    scene.render({
      viewProj,
      viewPx: d.vec2f(w, h),
      time: t,
      stagger: 1,
      sampleS: meta.sample_s,
      trailCount: ride ? Math.min(longestRun, Math.round(trail.seconds / meta.sample_s)) : 0, // a ski day has only its grooves
      fadePower: trail.fadePower,
      minAlpha: trail.minAlpha,
      trailWidthPx: LOOK.rides.trailWidthPx,
      outlined: ride ? 1 : 0,
    }, {
      viewProj, eye, gridN, gridSpacing: (2 * halfM) / (gridN - 1),
      fogNear: wideView.distance * 1.2, fogFar: wideView.distance * 3,
      time: now / 1000,
      ...sunLight(sun.elevation, sun.azimuth),
    }, (wideDistance / view.distance) * figureScale, true, ride ? null : { halfM: LOOK.toon.trackHalfPx * pxM * Math.sqrt(view.distance / wideDistance) }, [], now / 1000);
    options.onFrame({ clipS: Math.min(clipOf(time), totalS), totalS, doneFraction: doneAt(t), sample: sampleAt(t), playing });
    control.schedule(frame);
  };
  control.schedule(frame);
}

type Ride = { lift: number; person: number; from: number; to: number; start: number; end: number };
type Point = [number, number];

/**
 * The lifts ridden that day. Rides whose cables run side by side in the same direction are one
 * lift ridden several times, so they are joined: the lift spans everything its rides covered.
 * Each lift is a cable loop (up on one side, down on the other) hanging cableHeight above the
 * stations and never dipping below it over the ground in between, with pylons and chairs that go
 * all the way round, over the bullwheels.
 * A lift ending where the next one starts shares a middle station with it, `middleGap` long.
 * Ride times are in replay seconds (since `dayStart`).
 */
function buildLifts(meta: DayMeta, s: Float32Array, altitude: Float32Array, cx: number, cy: number,
                    groundScale: number, ground: (x: number, y: number) => number, dayStart: number,
                    { cableHeight, cableGap, pylonSpacing, chairSpacing, middleGap }: Record<"cableHeight" | "cableGap" | "pylonSpacing" | "chairSpacing" | "middleGap", number>,
                    people: number) {
  const modelUnit = cableHeight / LOOK.lift3d.cableHeight; // world metres per model unit, as the sizes were made
  // Every ride: bottom and top in local units, when it happened, and the lift on the map it was, if known.
  const rides: (Ride & { bottom: Point; top: Point; match?: RecognisedLift })[] = [];
  for (const a of meta.activities) {
    const end = a.offset + a.count;
    for (let i = a.offset; i < end; i++) {
      if (s[i * 4 + 3] !== STATE_LIFT) continue;
      let j = i;
      while (j + 1 < end && s[(j + 1) * 4 + 3] === STATE_LIFT) j++;
      if ((j - i) * meta.sample_s >= MIN_LIFT_S && altitude[j] - altitude[i] >= MIN_LIFT_GAIN_M) {
        const start = a.start_tod + (i - a.offset) * meta.sample_s - dayStart;
        rides.push({
          lift: -1, person: 0, from: i, to: j, start, end: start + (j - i) * meta.sample_s,
          bottom: [s[i * 4], s[i * 4 + 1]], top: [s[j * 4], s[j * 4 + 1]],
          match: meta.lifts?.find(l => l.from <= j && l.to >= i),
        });
      }
      i = j;
    }
  }

  // Join rides on the same lift (union-find over every pair).
  const parent = rides.map((_, i) => i);
  const rootOf = (i: number): number => (parent[i] === i ? i : (parent[i] = rootOf(parent[i])));
  const sameLift = (a: typeof rides[number], b: typeof rides[number]) => {
    if (a.match && b.match) return a.match.id === b.match.id; // the map knows
    const axis = unit(sub(a.top, a.bottom)), other = unit(sub(b.top, b.bottom));
    if (dot(axis, other) < JOIN_COS) return false;
    const len = Math.hypot(...sub(a.top, a.bottom));
    const along = [b.bottom, b.top].map(p => dot(sub(p, a.bottom), axis));
    const across = Math.max(...[b.bottom, b.top].map(p => Math.abs(cross(axis, sub(p, a.bottom))) * groundScale));
    const sameTop = Math.abs(altitude[a.to] - altitude[b.to]) < JOIN_TOP_M;
    return (across < JOIN_M || (across < JOIN_FAR_M && sameTop)) && Math.min(...along) < len && Math.max(...along) > 0;
  };
  for (let i = 0; i < rides.length; i++) {
    for (let j = i + 1; j < rides.length; j++) {
      if (sameLift(rides[i], rides[j]) || sameLift(rides[j], rides[i])) parent[rootOf(i)] = rootOf(j);
    }
  }

  const groups = new Map<number, typeof rides>();
  rides.forEach((r, i) => groups.set(rootOf(i), [...(groups.get(rootOf(i)) ?? []), r]));
  const world = (p: Point, h: number): [number, number, number] => [(p[0] - cx) * groundScale, h, (p[1] - cy) * groundScale];
  const segments: number[] = [];
  const lifts: {
    kind: LiftType;
    /** How far the cable hangs above the ground at f, beyond cableHeight: where a T-bar has to reach down further. */
    slack: (f: number) => number;
    length: number; speed: number; yaw: number; bottom: Point; axis: Point; at: (f: number, way: number) => [number, number, number];
    loopLength: number; around: (distance: number) => { at: Vec3; yaw: number; f: number };
    chairGap: number; // between chairs, round the loop
  }[] = [];
  const chairs: { lift: number; start: number }[] = []; // start: where round the loop, 0 to 1
  const pylons: (Pylon & { kind: LiftType })[] = [];
  const stations: (Station & { kind: LiftType })[] = [];

  const lines = [...groups.values()].map(group => {
    // A lift found on the map runs between its own stations. (Should rides on different lifts have
    // been joined through one that wasn't found, the lift most of them were on.)
    const ids = group.flatMap(r => (r.match ? [r.match.id] : []));
    const id = ids.sort((a, b) => ids.filter(x => x === b).length - ids.filter(x => x === a).length)[0];
    const match = group.find(r => r.match?.id === id)?.match;
    if (match) {
      // On the lift's own line, between where its rides began and ended: its stations are where you
      // board and get off, which the map's line can overshoot (into the station, past a middle one).
      const [start, end] = match.line;
      const axis = unit(sub(end, start));
      const along = (p: Point) => dot(sub(p, start), axis);
      const onLine = (f: number) => add(start, scale(axis, f));
      const ats = (points: Point[]) => points.map(along).sort((a, b) => a - b);
      const [bottoms, tops] = [ats(group.map(r => r.bottom)), ats(group.map(r => r.top))];
      const [bottom, top] = [onLine(bottoms[0]), onLine(tops[tops.length - 1])];
      return {
        group, kind: match.kind, axis, bottom, top, middleBottom: false, middleTop: false,
        usualBottom: onLine(bottoms[bottoms.length >> 1]), usualTop: onLine(tops[tops.length >> 1]),
      };
    }
    // The lift's line: the average direction, through the average sideways position, spanning
    // from the lowest bottom to the highest top any ride reached.
    const axis = unit(group.reduce<Point>((acc, r) => add(acc, unit(sub(r.top, r.bottom))), [0, 0]));
    const ends = group.flatMap(r => [r.bottom, r.top]);
    const origin = group[0].bottom;
    const along = ends.map(p => dot(sub(p, origin), axis));
    const across = ends.reduce((sum, p) => sum + cross(axis, sub(p, origin)), 0) / ends.length;
    const base = add(origin, scale([-axis[1], axis[0]], -across));
    // Where rides usually start and end: one ride can begin early, and that would hide a middle station.
    const usual = (points: Point[]) => [...points].sort((a, b) => dot(a, axis) - dot(b, axis))[points.length >> 1];
    return {
      group, kind: "chair" as LiftType, axis, usualBottom: usual(group.map(r => r.bottom)), usualTop: usual(group.map(r => r.top)),
      bottom: add(base, scale(axis, Math.min(...along))), top: add(base, scale(axis, Math.max(...along))),
      middleBottom: false, middleTop: false,
    };
  });

  // Middle stations: both lifts now end at their bullwheel in it, on one straight line.
  for (const lower of lines) {
    const upper = lines.find(l => l !== lower && !l.middleBottom && dot(l.axis, lower.axis) > MIDDLE_COS &&
      Math.hypot(...sub(l.usualBottom, lower.usualTop)) * groundScale < MIDDLE_M);
    if (!upper) continue;
    const middle = scale(add(lower.usualTop, upper.usualBottom), 0.5);
    const way = unit(add(lower.axis, upper.axis));
    lower.top = sub(middle, scale(way, middleGap / 2 / groundScale));
    upper.bottom = add(middle, scale(way, middleGap / 2 / groundScale));
    lower.middleTop = upper.middleBottom = true;
    const [low, high] = [ground(...lower.top), ground(...upper.bottom)];
    stations.push({ at: world(middle, (low + high) / 2), yaw: Math.atan2(way[0], way[1]), pitch: Math.atan2(high - low, middleGap), middle: true, kind: lower.kind });
  }

  for (const { group, kind, bottom, top, middleBottom, middleTop } of lines) {
    const axis = unit(sub(top, bottom));
    const normal: Point = [-axis[1], axis[0]];
    const length = Math.hypot(...sub(top, bottom)) * groundScale;
    const index = lifts.length;
    group.forEach(r => { r.lift = index; });
    const yaw = Math.atan2(axis[0], axis[1]);

    const hb = ground(...bottom) + cableHeight, ht = ground(...top) + cableHeight;
    const line = (f: number) => {
      const p = add(bottom, scale(sub(top, bottom), f));
      return { p, h: Math.max(hb + (ht - hb) * f, ground(...p) + cableHeight) };
    };
    // The lift's speed: how far you went along it per second, over all your rides of it.
    const ridden = group.reduce((sum, r) => sum + dot(sub(r.top, r.bottom), axis) * groundScale, 0);
    const seconds = group.reduce((sum, r) => sum + (r.end - r.start), 0);
    const speed = ridden > 0 && seconds > 0 ? ridden / seconds : LIFT_MPS;
    const at = (f: number, way: number) => {
      const { p, h } = line(f);
      return world(add(p, scale(normal, (way * cableGap) / groundScale)), h);
    };
    // The loop: up one cable, round the top bullwheel, down the other, round the bottom one.
    const wheelLength = Math.PI * cableGap;
    const loopLength = 2 * (length + wheelLength);
    const onWheel = (f: number, angle: number) => {
      const [a, b] = [at(f, 1), at(f, -1)];
      const [outX, outZ] = [(a[0] - b[0]) / 2, (a[2] - b[2]) / 2];
      const [aheadX, aheadZ] = [Math.sin(yaw) * cableGap, Math.cos(yaw) * cableGap];
      const [c, s] = [Math.cos(angle), Math.sin(angle)];
      return {
        at: [(a[0] + b[0]) / 2 + outX * c + aheadX * s, a[1], (a[2] + b[2]) / 2 + outZ * c + aheadZ * s] as Vec3,
        yaw: Math.atan2(aheadX * c - outX * s, aheadZ * c - outZ * s), f,
      };
    };
    const around = (distance: number) => {
      const d = wrap(distance, loopLength);
      if (d < length) return { at: at(d / length, 1), yaw, f: d / length };
      if (d < length + wheelLength) return onWheel(1, (d - length) / cableGap);
      if (d < 2 * length + wheelLength) {
        const f = 1 - (d - length - wheelLength) / length;
        return { at: at(f, -1), yaw: yaw + Math.PI, f };
      }
      return onWheel(0, Math.PI + (d - 2 * length - wheelLength) / cableGap);
    };
    const chairsRound = Math.max(4, Math.round(loopLength / chairSpacing));
    const chairGap = loopLength / chairsRound;
    const slack = (f: number) => {
      const { p, h } = line(f);
      return Math.max(0, h - ground(...p) - cableHeight);
    };
    lifts.push({ kind, slack, length, speed, yaw, bottom, axis: sub(top, bottom), at, loopLength, around, chairGap });
    // Two cables, a little apart.
    for (const way of [1, -1]) {
      for (let k = 0; k < LIFT_PIECES; k++) {
        segments.push(...lifts[index].at(k / LIFT_PIECES, way), 0, ...lifts[index].at((k + 1) / LIFT_PIECES, way), 0);
      }
    }
    // Pylons between the stations, as tall as the cable is above the ground there.
    const spans = Math.max(1, Math.round(length / pylonSpacing));
    const side = [normal[0] * cableGap, 0, normal[1] * cableGap] as const;
    for (let k = 1; k < spans; k++) {
      const { p, h } = line(k / spans);
      pylons.push({ foot: world(p, ground(...p)), top: world(p, h), side, yaw, kind });
    }
    if (!middleBottom) stations.push({ at: world(bottom, ground(...bottom)), yaw, kind });
    if (!middleTop) stations.push({ at: world(top, ground(...top)), yaw: yaw + Math.PI, kind });
    // Chairs evenly spaced round the loop.
    for (let k = 0; k < chairsRound; k++) chairs.push({ lift: index, start: k / chairsRound });
  }

  // How far up its lift each sample of a ride is. A chair never rolls back, whatever the GPS says.
  const progress = rides.map(ride => {
    const { bottom, axis } = lifts[ride.lift];
    let highest = 0;
    return Array.from({ length: ride.to - ride.from + 1 }, (_, k) => {
      const i = ride.from + k;
      highest = Math.max(highest, Math.min(1, dot(sub([s[i * 4], s[i * 4 + 1]], bottom), axis) / dot(axis, axis)));
      return highest;
    });
  });

  /** The lift you are riding at replay time t, and how far up it you are, between samples too, if any. */
  const riderAt = (t: number, person: number) => {
    const index = rides.findIndex(r => r.person === person && r.start <= t && t < r.end);
    if (index < 0) return { riderLift: -1, riderF: 0 };
    const along = progress[index];
    const now = Math.min(along.length - 1, (t - rides[index].start) / meta.sample_s);
    const k = Math.floor(now);
    return { riderLift: rides[index].lift, riderF: along[k] + (along[Math.min(k + 1, along.length - 1)] - along[k]) * (now - k) };
  };

  /** The chairs at replay time t. They are all empty, except yours while you are going up. */
  // How far each lift's cable has run. A lift normally idles at a calm pace, whatever the replay
  // speed, so its chairs never strobe; while you ride it the whole cable goes at your speed, with you
  // on one of its chairs: you can't overtake chairs on your own cable.
  const cables = lifts.map(({ speed }) => ({ run: 0, velocity: speed * QUICK_CHAIR_RATE, rider: -1, slot: 0, error: 0 }));
  const moveCable = (index: number, dt: number, riders: { riderLift: number; riderF: number; person: number }[], watched: number) => {
    const { length, speed, chairGap } = lifts[index];
    const cable = cables[index];
    const on = riders.filter(r => r.riderLift === index);
    const rider = on.find(r => r.person === watched) ?? on[0];
    const before = cable.run;
    if (rider) {
      const yours = rider.riderF * length;
      if (cable.rider !== rider.person) {
        cable.rider = rider.person;
        cable.slot = Math.round((cable.run - yours) / chairGap) * chairGap; // the nearest chair
        cable.error = cable.run - yours - cable.slot;
      }
      cable.error *= Math.exp(-dt / QUICK_LIFT_JOIN_S);
      cable.run = yours + cable.slot + cable.error;
      if (dt > 0) cable.velocity = (cable.run - before) / dt;
    } else {
      cable.rider = -1;
      cable.velocity += (speed * QUICK_CHAIR_RATE - cable.velocity) * (1 - Math.exp(-dt / QUICK_LIFT_RELEASE_S));
      cable.run += cable.velocity * dt;
    }
  };

  const placeChairs = (stage: Stage, t: number, watched: number, swayTime: number, skied: boolean, dt: number) => {
    const sway = (f: number, phase: number) => (0.04 + 0.2 * (1 - Math.min(1, Math.min(f, 1 - f) / 0.06))) * Math.sin(swayTime * 2.2 + phase);
    const riders = skied ? Array.from({ length: people }, (_, person) => ({ ...riderAt(t, person), person })).filter(r => r.riderLift >= 0) : [];
    lifts.forEach((_, index) => moveCable(index, dt, riders, watched));
    chairs.forEach(({ lift, start }, i) => {
      const { length, loopLength, around } = lifts[lift];
      const { run, rider } = cables[lift];
      // Your chair takes the place of the empty one nearest to it. Anyone else on a lift that runs at
      // someone else's speed clears a little more room, not to be seen passing chairs.
      const taken = (distance: number, round: number) => riders.some(({ riderLift, riderF, person }) => {
        const fromYou = wrap(distance - riderF * length, round);
        return lift === riderLift && Math.min(fromYou, round - fromYou) < chairSpacing * (person === rider || rider < 0 ? 0.5 : 1.5);
      });
      const distance = start * loopLength + run;
      if (taken(distance, loopLength)) return;
      const chair = around(distance);
      stage.chair({ at: chair.at, yaw: chair.yaw, pitch: sway(chair.f, i * 1.7), occupied: false, kind: lifts[lift].kind });
    });
    for (const { riderLift, riderF } of riders) {
      const { at, yaw, kind, slack } = lifts[riderLift];
      // On a T-bar you stand on the snow: its strap pays out however high the cable hangs.
      const stretch = kind === "tbar" ? slack(riderF) / modelUnit : undefined;
      stage.chair({ at: at(riderF, 1), yaw, pitch: sway(riderF, 0), occupied: true, kind, stretch });
    }
  };

  /** Where you are on a lift at replay time t, for the camera, if you're on one. */
  const riderPlace = (t: number, person: number) => {
    const { riderLift, riderF } = riderAt(t, person);
    if (riderLift < 0) return null;
    const { yaw, at } = lifts[riderLift];
    return { at: at(riderF, 1), heading: [Math.sin(yaw), Math.cos(yaw)] as const };
  };

  // Every lift's line, sampled, so trees can keep clear of it.
  const paths = lifts.flatMap(({ at }) => Array.from({ length: LIFT_PIECES * 2 + 1 }, (_, k) => at(k / (LIFT_PIECES * 2), 0)));
  // Each kind of lift's models, for createLiftsStage.
  const parts: Partial<Record<LiftType, LiftParts>> = {};
  for (const kind of new Set(lifts.map(l => l.kind))) {
    parts[kind] = {
      pylons: pylons.filter(p => p.kind === kind),
      stations: stations.filter(s => s.kind === kind),
      chairs: chairs.filter(c => lifts[c.lift].kind === kind).length,
    };
  }
  return { parts, stations, paths, cables: new Float32Array(segments), placeChairs, riderAt, riderPlace };
}

/** The stretches of samples, first to last, that stay inside a small area for a long while. */
function findStops(xs: Float64Array, ys: Float64Array, heights: Float64Array, groundScale: number, sampleS: number) {
  const found: [number, number][] = [];
  const wide = STOP_AREA_M / groundScale;
  for (let i = 0; i < xs.length; i++) {
    let [west, east, north, south] = [xs[i], xs[i], ys[i], ys[i]];
    let j = i;
    while (j + 1 < xs.length) {
      const [x, y] = [xs[j + 1], ys[j + 1]];
      if (Math.max(east, x) - Math.min(west, x) > wide || Math.max(south, y) - Math.min(north, y) > wide) break;
      [west, east, north, south] = [Math.min(west, x), Math.max(east, x), Math.min(north, y), Math.max(south, y)];
      j++;
    }
    if ((j - i) * sampleS >= STOP_MIN_S) {
      found.push([i, j]);
      i = j;
    }
  }
  const spread = (values: Float64Array, from: number, to: number) => {
    const part = values.subarray(from, to + 1);
    return part.reduce((a, b) => Math.max(a, b)) - part.reduce((a, b) => Math.min(a, b));
  };
  const stops: [number, number][] = [];
  for (const [from, to] of found) {
    const last = stops[stops.length - 1];
    const sameBuilding = last && (from - last[1]) * sampleS <= STOP_JOIN_S && spread(heights, last[0], to) <= STOP_JOIN_CLIMB_M &&
      Math.max(spread(xs, last[0], to), spread(ys, last[0], to)) <= STOP_JOIN_AREA_M / groundScale;
    if (sameBuilding) last[1] = to; else stops.push([from, to]);
  }
  return stops;
}

/**
 * Your position at any replay time, even with nothing recorded: gaps are crossed in a straight line
 * from the last position before to the first after, and you wait at the ends of the day. Wandering
 * around one spot is a stop, so there you stand still.
 */
function buildTrack(activities: DayMeta["activities"], meta: DayMeta, s: Float32Array, altitude: Float32Array, dayStart: number, groundScale: number) {
  const tickOf = (a: DayMeta["activities"][number], i: number) => Math.round((a.start_tod - dayStart) / meta.sample_s) + i - a.offset;
  const count = Math.max(1, ...activities.map(a => tickOf(a, a.offset + a.count - 1) + 1));
  const xs = new Float64Array(count), ys = new Float64Array(count), heights = new Float64Array(count);
  const known: number[] = [];
  for (const a of activities) {
    for (let i = a.offset; i < a.offset + a.count; i++) {
      const tick = tickOf(a, i);
      if (tick < 0 || s[i * 4 + 3] === STATE_HIDDEN) continue;
      xs[tick] = s[i * 4];
      ys[tick] = s[i * 4 + 1];
      heights[tick] = altitude[i];
      known.push(tick);
    }
  }
  known.sort((a, b) => a - b);
  const leaps: [number, number][] = []; // recording gaps too long to glide over, in replay time
  for (let k = 0; k <= known.length; k++) {
    const before = known[Math.max(k - 1, 0)], after = known[Math.min(k, known.length - 1)];
    if (Math.hypot(xs[after] - xs[before], ys[after] - ys[before]) * groundScale > QUICK_MAX_GLIDE_M) {
      leaps.push([before * meta.sample_s, after * meta.sample_s]);
    }
    for (let tick = k === 0 ? 0 : before + 1; tick < (k === known.length ? count : after); tick++) {
      const f = after > before ? (tick - before) / (after - before) : 0;
      xs[tick] = xs[before] + (xs[after] - xs[before]) * f;
      ys[tick] = ys[before] + (ys[after] - ys[before]) * f;
      heights[tick] = heights[before] + (heights[after] - heights[before]) * f;
    }
  }
  const stops = findStops(xs, ys, heights, groundScale, meta.sample_s).map(([from, to]) => {
    const middle = (values: Float64Array) => values.subarray(from, to + 1).reduce((sum, v) => sum + v, 0) / (to - from + 1);
    const [x, y] = [middle(xs), middle(ys)];
    xs.fill(x, from, to + 1);
    ys.fill(y, from, to + 1);
    return [from * meta.sample_s, to * meta.sample_s] as const;
  });
  const smooth = (values: Float64Array) => values.map((_, tick) => {
    const [from, to] = [Math.max(0, tick - TRACK_SMOOTH_SAMPLES), Math.min(count - 1, tick + TRACK_SMOOTH_SAMPLES)];
    return values.subarray(from, to + 1).reduce((sum, v) => sum + v, 0) / (to - from + 1);
  });
  const [x, y] = [smooth(xs), smooth(ys)];
  const at = (t: number): Point => {
    const now = Math.min(count - 1, Math.max(0, t / meta.sample_s));
    const i = Math.floor(now), j = Math.min(i + 1, count - 1), k = now - i;
    return [x[i] + (x[j] - x[i]) * k, y[i] + (y[j] - y[i]) * k];
  };
  return Object.assign(at, { leaps, stops });
}

function topSpeed(points: Float32Array, r: PackedRun) {
  let top = 0;
  for (let i = r.offset; i < r.offset + r.count; i++) top = Math.max(top, points[i * 4 + 3]);
  return top;
}

/**
 * A set-length replay (`length` real seconds) as a map between replay time and real time, so it comes out the right length
 * and the slider still works. Each part of the day gets its share of the seconds, spent by `amountAt`
 * and evened out, so the skier keeps a steady pace on screen without leaving their real path: time
 * hurries through the slow stretches and stops. A stop takes only as long as it takes to cover the
 * `hopAt` it leaves you with, at that same pace, so it passes without a jump. The speed also eases: it is held down around a slow
 * part, so that slowing down starts before it, not during it.
 */
function buildPace(duration: number, step: number, partAt: (t: number) => keyof typeof QUICK_S, amountAt: (t: number) => number,
                   hopAt: (t: number) => number, length: number) {
  const parts = Array.from({ length: Math.ceil(duration / step) + 1 }, (_, k) => partAt(k * step));
  // Stops don't count: they pass in a blink, between whatever comes either side of them.
  const moving = parts.flatMap((part, k) => (part === "rest" ? [] : [k]));
  const amounts = moving.map(k => amountAt(k * step));
  const shares = parts.map(() => 1);
  moving.forEach((k, i) => {
    const near = amounts.slice(Math.max(0, i - QUICK_SPEED_SAMPLES), i + QUICK_SPEED_SAMPLES + 1);
    shares[k] = near.reduce((sum, v) => sum + v, 0) / near.length;
  });
  const totals = { highlight: 0, run: 0, lift: 0, rest: 0 };
  parts.forEach((part, k) => { totals[part] += shares[k]; });
  const pace = totals.run / QUICK_S.run; // amount per second on screen
  const blink = QUICK_S.rest / Math.max(1, parts.length - moving.length); // seconds for a sample of a stop
  const wanted = parts.map((part, k) => (part === "rest"
    ? step / Math.max(blink, hopAt(k * step) / pace)
    : (step * totals[part]) / (shares[k] * QUICK_S[part])));
  const easing = Math.LN2 / QUICK_DOUBLING_S;
  let logRates: number[] = [];
  let clips: number[] = [];
  let scale = 1;
  for (let round = 0; round < 12; round++) {
    logRates = wanted.map(w => Math.log(w * scale));
    const hold = (k: number, from: number) => {
      logRates[k] = Math.min(logRates[k], logRates[from] + (easing * step) / Math.exp(logRates[from]));
    };
    for (let i = 1; i < moving.length; i++) hold(moving[i], moving[i - 1]);
    for (let i = moving.length - 2; i >= 0; i--) hold(moving[i], moving[i + 1]);
    clips = [0];
    for (let k = 1; k < parts.length; k++) clips.push(clips[k - 1] + step / Math.exp(logRates[k - 1]));
    scale *= clips[clips.length - 1] / length;
  }
  const total = clips[clips.length - 1];
  return {
    total,
    rateAt: (t: number) => Math.exp(logRates[Math.max(0, Math.min(parts.length - 1, Math.floor(t / step)))]),
    /** How far into the replay, in real seconds, replay time t comes. */
    clipAt(t: number) {
      if (t <= 0) return 0;
      if (t >= duration) return total + (t - duration);
      const k = Math.floor(t / step);
      return clips[k] + (clips[k + 1] - clips[k]) * (t / step - k);
    },
    /** The replay time this far into the replay. */
    timeAt(clip: number) {
      if (clip <= 0) return 0;
      if (clip >= total) return duration + (clip - total);
      let [low, high] = [0, clips.length - 1];
      while (high - low > 1) {
        const middle = (low + high) >> 1;
        if (clips[middle] <= clip) low = middle; else high = middle;
      }
      return (low + (clip - clips[low]) / (clips[high] - clips[low])) * step;
    },
  };
}
type Pace = ReturnType<typeof buildPace>;

const smooth = (x: number) => { const k = Math.min(1, Math.max(0, x)); return k * k * (3 - 2 * k); };

/** `values` blurred over about `seconds` each way at `SHOT_FPS`. */
function blurred(values: number[], seconds: number) {
  const reach = Math.round(seconds * SHOT_FPS * 2);
  const weights = Array.from({ length: reach * 2 + 1 }, (_, i) => Math.exp(-0.5 * ((i - reach) / (seconds * SHOT_FPS)) ** 2));
  return values.map((_, k) => {
    let [sum, weight] = [0, 0];
    weights.forEach((w, i) => {
      const v = values[Math.min(values.length - 1, Math.max(0, k + i - reach))];
      sum += v * w;
      weight += w;
    });
    return sum / weight;
  });
}

/**
 * A planned camera for the 45 second replay: a smooth path through where you are going to be, so it
 * arrives with you, drawing back as far as it takes to hold you in frame and closing in where it can.
 * It turns slowly to line the way you travel up with the long side of the picture, so you can be
 * closer. That goes by the line you travel along, not which way along it, or it would swing right
 * round each time you turn from a run to a lift.
 */
function buildShot(pace: Pace, placeAt: (t: number) => Vec3, partAt: (t: number) => keyof typeof QUICK_S,
                   wideYaw: number, aspect: number, pitch: number, tuning: ShotTuning = {}) {
  const { zoom: zoomBy = 1, reachS = SHOT_REACH_S, frame = SHOT_FRAME } = tuning;
  const count = Math.ceil(pace.total * SHOT_FPS) + 1;
  const places = Array.from({ length: count }, (_, k) => placeAt(pace.timeAt(k / SHOT_FPS)));
  const target = [0, 1, 2].map(axis => blurred(places.map(p => p[axis]), SHOT_MOVE_S));
  // Directions along a line add up doubled: then going up one way and down the other agree.
  const moves = places.map((_, k) => {
    const [from, to] = [Math.max(0, k - SHOT_FPS), Math.min(count - 1, k + SHOT_FPS)];
    return [target[0][to] - target[0][from], target[2][to] - target[2][from]];
  });
  const doubled = (f: (a: number) => number) => blurred(moves.map(([x, z]) => Math.hypot(x, z) * f(2 * Math.atan2(x, z))), SHOT_TURN_S);
  const [cosines, sines] = [doubled(Math.cos), doubled(Math.sin)];
  const offsets = places.map((_, k) => {
    const line = Math.atan2(sines[k], cosines[k]) / 2 + (aspect < 1 ? 0 : Math.PI / 2);
    const turn = Math.asin(Math.sin(line - wideYaw)); // the same line, nearest the wide view
    // Straight by the time it zooms out, as well as when it zooms in, which move enough on their own.
    const room = Math.max(0, Math.min(k / SHOT_FPS - SHOT_OPEN_S, pace.total - SHOT_CLOSE_S - k / SHOT_FPS)) * SHOT_TURN_RATE;
    return Math.min(SHOT_MAX_TURN, room, Math.max(-SHOT_MAX_TURN, -room, turn));
  });
  const most = SHOT_TURN_RATE / SHOT_FPS;
  for (let k = 1; k < count; k++) offsets[k] = Math.min(offsets[k - 1] + most, Math.max(offsets[k - 1] - most, offsets[k]));
  for (let k = count - 2; k >= 0; k--) offsets[k] = Math.min(offsets[k + 1] + most, Math.max(offsets[k + 1] - most, offsets[k]));
  const yaws = blurred(offsets, SHOT_MOVE_S).map(offset => wideYaw + offset);
  const reachSteps = Math.round(reachS * SHOT_FPS);
  const reach = places.map((_, k) => {
    const [sin, cos] = [Math.sin(yaws[k]), Math.cos(yaws[k])];
    let far = 0;
    for (let j = Math.max(0, k - reachSteps); j <= Math.min(count - 1, k + reachSteps); j++) {
      const [x, y, z] = [places[j][0] - target[0][k], places[j][1] - target[1][k], places[j][2] - target[2][k]];
      const across = Math.abs(x * cos - z * sin) / aspect;
      const upDown = Math.abs(x * sin + z * cos) * Math.sin(pitch) + Math.abs(y) * Math.cos(pitch);
      far = Math.max(far, across, upDown);
    }
    return far / frame;
  });
  const smoothReach = blurred(reach, SHOT_MOVE_S);
  const zoom = blurred(Array.from({ length: count }, (_, k) => SHOT_ZOOM[partAt(pace.timeAt(k / SHOT_FPS))] * zoomBy), SHOT_MOVE_S);
  return {
    at(clip: number) {
      const f = Math.min(count - 1, Math.max(0, clip * SHOT_FPS));
      const i = Math.floor(f), j = Math.min(i + 1, count - 1), k = f - i;
      const mix = (values: number[]) => values[i] + (values[j] - values[i]) * k;
      return { target: target.map(mix) as [number, number, number], yaw: mix(yaws), zoom: mix(zoom), reach: mix(smoothReach) };
    },
  };
}
type Shot = ReturnType<typeof buildShot>;

type PackedRun = { offset: number; count: number; start: number; person: number };
type Pose = { yaw: number; body: number; pitch: number; lean: number; crouch: number };

/** Interpolated (x, y, z, km/h) at a fractional sample index of a run. */
function sampleRun(points: Float32Array, r: PackedRun, f: number) {
  const i = Math.floor(f), j = Math.min(i + 1, r.count - 1), k = f - i;
  const [a, b] = [(r.offset + i) * 4, (r.offset + j) * 4];
  return [0, 1, 2, 3].map(n => points[a + n] + (points[b + n] - points[a + n]) * k);
}

/** Where a run is at a fractional sample, for the camera, and which way it is heading. */
function runPlace(points: Float32Array, run: PackedRun, now: number) {
  const p = sampleRun(points, run, now);
  const before = sampleRun(points, run, Math.max(now - FOLLOW_HEADING_SAMPLES, 0));
  const after = sampleRun(points, run, Math.min(now + FOLLOW_HEADING_SAMPLES, run.count - 1));
  return { at: p.slice(0, 3) as [number, number, number], heading: [after[0] - before[0], after[2] - before[2]] as const };
}

/** A skier at the front of every run under way: turned the way it travels, tipped along the slope, leaning into turns. */
/**
 * The way a skier faces at every sample of every run, packed like `points`. Each is the way they
 * went around it, the nearest moves counting most and standing still not at all, and they turn
 * smoothly: headings run on past a full circle rather than wrapping, so they can be interpolated.
 */
function smoothHeadings(points: Float32Array, runs: PackedRun[], { samples, maxPerSample }: typeof SKI_TURNS) {
  const headings = new Float32Array(points.length / 4);
  for (const { offset, count } of runs) {
    const end = offset + count - 1;
    let facing: number | null = null;
    for (let i = end; i >= offset && facing === null; i--) { // for a start that stands still
      const [x, z] = [points[end * 4] - points[i * 4], points[end * 4 + 2] - points[i * 4 + 2]];
      if (Math.hypot(x, z) > 1) facing = Math.atan2(x, z);
    }
    let yaw = facing ?? 0;
    for (let i = offset; i <= end; i++) {
      let [x, z] = [0, 0];
      for (let k = Math.max(offset, i - samples); k < Math.min(end, i + samples); k++) {
        if (points[k * 4 + 3] < TRACK_STILL_KMH) continue; // standing still, the GPS only wanders
        const weight = samples + 1 - Math.abs(k + 0.5 - i);
        x += (points[(k + 1) * 4] - points[k * 4]) * weight;
        z += (points[(k + 1) * 4 + 2] - points[k * 4 + 2]) * weight;
      }
      if (points[i * 4 + 3] >= TRACK_STILL_KMH && Math.hypot(x, z) > 1) yaw += shortestTurn(yaw, Math.atan2(x, z));
      headings[i] = yaw; // stopped, you keep facing the way you were
    }
    // Limit the rate both ways, so a sharp turn spreads around its moment instead of lagging behind it.
    const limit = (i: number, from: number) => {
      headings[i] = Math.min(headings[from] + maxPerSample, Math.max(headings[from] - maxPerSample, headings[i]));
    };
    for (let i = offset + 1; i <= end; i++) limit(i, i - 1);
    for (let i = end - 1; i >= offset; i--) limit(i, i + 1);
  }
  return headings;
}

const shortestTurn = (from: number, to: number) => Math.atan2(Math.sin(to - from), Math.cos(to - from));

function placeSkiers(stage: Stage, points: Float32Array, skiHeadings: Float32Array, bodyHeadings: Float32Array,
                     ease: (run: PackedRun, pose: Pose) => Pose, runs: PackedRun[], time: number, stagger: number, sampleS: number, lift: number, skierLength: number,
                     phase: number, crouchAt: (kmh: number) => number) {
  const sample = (r: PackedRun, f: number) => sampleRun(points, r, f);
  for (const r of runs) {
    const now = (time - stagger * r.start) / sampleS, last = r.count - 1;
    if (now < 0 || now > last) continue;
    const p = sample(r, now), before = sample(r, Math.max(now - 2, 0)), after = sample(r, Math.min(now + 2, last));
    const flat = Math.hypot(after[0] - before[0], after[2] - before[2]);
    const at = (headings: Float32Array, f: number) => {
      const i = Math.floor(f), j = Math.min(i + 1, last);
      return headings[r.offset + i] + (headings[r.offset + j] - headings[r.offset + i]) * (f - i);
    };
    const turn = at(skiHeadings, Math.min(now + 2, last)) - at(skiHeadings, Math.max(now - 2, 0));
    const lean = Math.min(MAX_LEAN, Math.max(-MAX_LEAN, turn * 2.5)) * Math.min(1, Math.max(0, p[3] / 25));
    const pose = ease(r, {
      yaw: at(skiHeadings, now),
      body: at(bodyHeadings, now),
      // Over at least a skier's length: barely moving, one terrain step would look like a cliff.
      pitch: Math.min(0.6, Math.max(-0.6, Math.atan2(after[1] - before[1], Math.max(flat, skierLength)))),
      lean,
      crouch: Math.min(1, crouchAt(p[3]) + Math.abs(lean) * 0.25),
    });
    stage.skier({ at: [p[0], p[1] - lift, p[2]], yaw: pose.yaw, body: pose.body, pitch: pose.pitch, lean: pose.lean, crouch: pose.crouch, tint: speedRgb(p[3]), day: r.person, phase });
  }
}

/** The trail color at a speed, as the scene's ramp gives it. */
function speedRgb(kmh: number) {
  const ramp = LOOK.trail.speedColors.map(rgb);
  let color = ramp[0];
  for (let i = 1; i < SPEED_STOPS.length; i++) {
    if (kmh > SPEED_STOPS[i - 1]) {
      const k = Math.min(1, (kmh - SPEED_STOPS[i - 1]) / (SPEED_STOPS[i] - SPEED_STOPS[i - 1]));
      color = [0, 1, 2].map(c => ramp[i - 1][c] + (ramp[i][c] - ramp[i - 1][c]) * k) as unknown as typeof color;
    }
  }
  return color;
}

const add = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1]];
const sub = (a: Point, b: Point): Point => [a[0] - b[0], a[1] - b[1]];
const scale = (a: Point, k: number): Point => [a[0] * k, a[1] * k];
const wrap = (value: number, size: number) => ((value % size) + size) % size;
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1];
const cross = (a: Point, b: Point) => a[0] * b[1] - a[1] * b[0];
const unit = (a: Point): Point => scale(a, 1 / (Math.hypot(...a) || 1));

/** Trees where the map has forest and houses where it has towns, clear of the route, far ones first. */
function scatterProps(grid: HeightGrid, points: Float32Array, { landAt }: MapLand, groundScale: number, pxM: number, viewYaw: number) {
  const { across, most, forestChance, townChance, treePx, housePx, clearancePx } = LOOK.rides.props;
  const n = grid.n, step = grid.step * groundScale, half = ((n - 1) * step) / 2;
  const cell = (2 * half) / across;
  const blocked = new Uint8Array(across * across);
  const margin = Math.ceil((clearancePx * pxM) / cell);
  const cellOf = (v: number) => Math.floor((v + half) / cell);
  for (let i = 0; i < points.length; i += 4) {
    const [c, r] = [cellOf(points[i]), cellOf(points[i + 2])];
    for (let a = Math.max(0, r - margin); a <= Math.min(across - 1, r + margin); a++) {
      for (let b = Math.max(0, c - margin); b <= Math.min(across - 1, c + margin); b++) blocked[a * across + b] = 1;
    }
  }
  let seed = 12345; // the same ones on every load
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const props: Pine[] = [];
  for (let r = 0; r < across; r++) {
    for (let c = 0; c < across; c++) {
      const [x, z] = [-half + (c + random()) * cell, -half + (r + random()) * cell];
      const land = landAt((x + half) / (2 * half), (z + half) / (2 * half));
      const house = land === "town" || land === "roofs";
      if (blocked[r * across + c] || !(house || land === "forest") || random() > (house ? townChance : forestChance)) continue;
      const [gc, gr] = [Math.round((x + half) / step), Math.round((z + half) / step)];
      const y = grid.heights[Math.min(n - 1, gr) * n + Math.min(n - 1, gc)];
      props.push({ foot: [x, y, z], size: (house ? housePx : treePx) * (0.8 + random() * 0.5), house, shade: random() });
    }
  }
  const keep = Math.min(1, most / props.length);
  const toEye = [Math.sin(viewYaw), Math.cos(viewYaw)];
  return props.filter(() => random() < keep)
    .sort((a, b) => (a.foot[0] * toEye[0] + a.foot[2] * toEye[1]) - (b.foot[0] * toEye[0] + b.foot[2] * toEye[1]));
}

/** Forests on the snow: clumps of pines below the treeline, clear of your runs and lifts, far ones first. */
function scatterPines(grid: HeightGrid, points: Float32Array, paths: Vec3[], groundScale: number, pxM: number, viewYaw: number,
                      onPiste?: (x: number, z: number) => boolean) {
  const { count, treelineM, sizePx, clearancePx } = LOOK.pines;
  const n = grid.n, step = grid.step * groundScale, half = ((n - 1) * step) / 2;
  const cellOf = (v: number) => Math.round((v + half) / step);
  // Blocked cells: everywhere a run or lift goes, and a margin around it.
  const blocked = new Uint8Array(n * n);
  const margin = Math.ceil((clearancePx * pxM) / step);
  const block = (x: number, z: number) => {
    const [c, r] = [cellOf(x), cellOf(z)];
    for (let i = Math.max(0, r - margin); i <= Math.min(n - 1, r + margin); i++) {
      for (let j = Math.max(0, c - margin); j <= Math.min(n - 1, c + margin); j++) blocked[i * n + j] = 1;
    }
  };
  for (let i = 0; i < points.length; i += 4) block(points[i], points[i + 2]);
  paths.forEach(([x, , z]) => block(x, z));

  let seed = 12345; // the same trees on every load
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const pines: Pine[] = [];
  for (let tries = 0; tries < count * 12 && pines.length < count; tries++) {
    const x = (random() * 2 - 1) * half * 0.98, z = (random() * 2 - 1) * half * 0.98;
    const [c, r] = [cellOf(x), cellOf(z)];
    if (blocked[r * n + c] || onPiste?.(x, z)) continue;
    const y = grid.heights[r * n + c];
    const across = Math.abs(grid.heights[r * n + Math.min(n - 1, c + 1)] - y) / step, down = Math.abs(grid.heights[Math.min(n - 1, r + 1) * n + c] - y) / step;
    if (y > treelineM || Math.max(across, down) > 1) continue;
    // Soft waves of forest and clearing, so trees clump, thinning out toward the treeline.
    const clumps = Math.sin(x / (half * 0.11) + Math.sin(z / (half * 0.17)) * 2) + Math.sin(z / (half * 0.09) - x / (half * 0.23));
    if (clumps < 0.1 || random() > (treelineM - y) / 300) continue;
    pines.push({ foot: [x, y, z], size: sizePx * (0.75 + random() * 0.6) });
  }
  // Sprites blend in order: far trees first, as seen from the view the page opens with.
  const toEye = [Math.sin(viewYaw), Math.cos(viewYaw)];
  return pines.sort((a, b) => (a.foot[0] * toEye[0] + a.foot[2] * toEye[1]) - (b.foot[0] * toEye[0] + b.foot[2] * toEye[1]));
}

