// The live preview: a route replayed over 3D terrain under that day's sun, by a solid figure, with
// the lifts it rode. The app drives it through src/animation-api.d.ts. One rider, followed by the
// camera: at a multiple of real time, or fitted into a set length, where the camera is planned ahead.

import * as d from 'typegpu/data';
import type {
  createPlayer as CreatePlayer,
  createRecorder as CreateRecorder,
  Player,
  PlayerFrame,
  PlayerOptions,
  PlayerPace,
  Recorder,
  ShotTuning,
} from '../animation-api';
import { autoResize, type Day, type DayMeta, rgb, SPEED_STOPS } from './common.ts';
import { cyclist, mountainBiker } from './cyclistMesh.ts';
import { type HeightGrid, heightAt, raiseFlatLand, terrainSize } from './heights.ts';
import { FANTASY_FIGURE } from './horseMesh.ts';
import { buildLifts } from './lifts.ts';
import { LOOK } from './look.ts';
import { createLiftsStage, createSolidPropStage, FANTASY_PROPS, withLift } from './meshes.ts';
import { cameraMatrices, createOrbit, FOVY, projectToScreen } from './orbit.ts';
import { paintPistes } from './pistes.ts';
import { planDay, trackAt } from './plan.ts';
import { type Figure, withFigures } from './rig.ts';
import { runner } from './runnerMesh.ts';
import { createDayScene } from './scene.ts';
import { skier } from './skierMesh.ts';
import { snowboarder } from './snowboarderMesh.ts';
import { createToonStage } from './sprites.ts';
import type { Pine, Stage, Vec3 } from './stage.ts';
import { sunLight, sunPosition } from './sun.ts';
import { loadHeightGrid, loadMapImage, type MapLand } from './terrain.ts';
import {
  BODY_TURNS,
  CYCLE_RATE,
  EASE_S,
  FIT_REACH,
  FIT_TRACK_S,
  FOLLOW_HEADING_SAMPLES,
  FOLLOW_PITCH,
  FOLLOW_SETTLE_S,
  FOLLOW_TURN_S,
  HOLD_S,
  LEAD_S,
  MAX_LEAN,
  PISTE_MAP_PX,
  PITCH,
  QUICK_DOUBLING_S,
  QUICK_HIGHLIGHTS,
  QUICK_HOLD_S,
  QUICK_LENGTH_S,
  QUICK_S,
  QUICK_SPEED_SAMPLES,
  QUICK_STILL_M,
  RIDE_CLIMB_MPS,
  RIDE_MAP_PX,
  RIDE_PARTS_S,
  SHOT_CLOSE_S,
  SHOT_FPS,
  SHOT_FRAME,
  SHOT_MAX_TURN,
  SHOT_MOVE_S,
  SHOT_OPEN_S,
  SHOT_REACH_S,
  SHOT_SETTLE_S,
  SHOT_TURN_RATE,
  SHOT_TURN_S,
  SHOT_ZOOM,
  SKI_TURNS,
  TRACK_HEADING_S,
  TRACK_STILL_KMH,
  TRACK_TURN,
  TRAILS,
  WIDE_VIEW_PX,
} from './tuning.ts';

class PlayerError extends Error {
  constructor(
    readonly code: 'webgpu' | 'tiles' | 'no-runs',
    readonly detail?: string,
  ) {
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
    takeSeek: () => {
      const f = seekTo;
      seekTo = null;
      return f;
    },
    destroyed: () => destroyed,
    onCleanup: (cleanup: () => void) => cleanups.push(cleanup),
    schedule: (frame: (now: number) => void) => {
      frameId = requestAnimationFrame(frame);
    },
    startAt: performance.now(),
    size: () => [canvas.clientWidth, canvas.clientHeight],
    watchSize: (onResize: () => void) => autoResize(canvas, onResize),
  }).catch((err) => {
    if (destroyed) return;
    console.error(err);
    options.onStatus(
      err instanceof PlayerError ? { error: err.code, detail: err.detail } : { error: 'failed', detail: String(err?.message ?? err) },
    );
  });

  const player: Player = {
    setPace(next) {
      pace = next;
    },
    setShot(next) {
      shot = next;
    },
    play() {
      playing = true;
    },
    pause() {
      playing = false;
    },
    get playing() {
      return playing;
    },
    seek(fraction) {
      seekTo = Math.min(1, Math.max(0, fraction));
    },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(frameId);
      cleanups.splice(0).forEach((cleanup) => {
        cleanup();
      });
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

  start(
    canvas,
    day,
    {
      ...options,
      onFrame: (frame) => {
        latest = frame;
      },
    },
    {
      pace: () => options.pace,
      playing: () => true,
      takeSeek: () => null,
      destroyed: () => destroyed,
      onCleanup: (cleanup: () => void) => cleanups.push(cleanup),
      schedule: (frame: (now: number) => void) => {
        next = frame;
      },
      onScene: (scene) => {
        gpu = scene;
      },
      startAt: 0,
      size: () => size,
      watchSize: (onResize: () => void) => {
        canvas.width = options.width;
        canvas.height = options.height;
        onResize();
        return () => {};
      },
    },
  ).catch((err) => {
    if (destroyed) return;
    console.error(err);
    options.onStatus(
      err instanceof PlayerError ? { error: err.code, detail: err.detail } : { error: 'failed', detail: String(err?.message ?? err) },
    );
  });

  return {
    draw(seconds) {
      const frame = next;
      if (!frame) throw new Error('the recorder is not ready');
      next = null;
      frame(seconds * 1000);
      return latest!;
    },
    settled: () => gpu?.settled() ?? Promise.resolve(),
    destroy() {
      destroyed = true;
      cleanups.splice(0).forEach((cleanup) => {
        cleanup();
      });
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
function figureFor(activity: PlayerOptions['activity'], kind: DayMeta['kind']): Figure {
  if (activity === 'board') return snowboarder;
  if (activity === 'bike') return kind === 'mountain' ? mountainBiker : cyclist;
  if (activity === 'run') return runner;
  return skier;
}

async function start(canvas: HTMLCanvasElement, day: Day, options: PlayerOptions, control: Control) {
  if (!navigator.gpu) throw new PlayerError('webgpu');
  // A browser can have WebGPU but no GPU it will use (a blocklisted driver, an emulator).
  if (!(await navigator.gpu.requestAdapter())) throw new PlayerError('webgpu', 'no adapter');
  const { meta } = day;
  const DATE = meta.date;
  const plan = planDay(day);
  if (!plan) throw new PlayerError('no-runs');
  const { runs, samples: s, dayStart, groundScale, halfM } = plan;
  const altitudes = day.altitude;
  const ride = meta.kind; // a bike ride or a run: all of it is one long run, with no lifts
  const [cx, cy] = plan.centre;
  const [lng, lat] = plan.lngLat;
  options.onStatus('terrain');
  const figureScale = meta.figure_scale ?? LOOK.figureScale;
  // Sized from the pixels of the wide view, so figures look the same on any route.
  const pxM = ((2 * halfM) / WIDE_VIEW_PX) * figureScale; // a cartoon size unit, in metres
  const { n: gridN, zoom: heightZoom } = terrainSize(plan);
  const grid = await loadHeightGrid(meta, cx, cy, halfM / groundScale, gridN, heightZoom).catch((err) => {
    throw new PlayerError('tiles', err.message);
  });
  if (control.destroyed()) return;

  if (ride === 'road' || ride === 'run') raiseFlatLand(grid.heights, LOOK.rides.hillScale);
  const groundAt = heightAt;
  const clearM = 6; // draw tracks slightly above the ground so they are not swallowed by it

  // Every run's samples in world metres around the centre, packed run after run.
  const total = runs.reduce((n, r) => n + r.count, 0);
  const points = new Float32Array(total * 4);
  const packed: PackedRun[] = [];
  let o = 0;
  const downhill: [number, number] = [0, 0];
  for (const r of runs) {
    packed.push({ offset: o, count: r.count, start: r.start_tod - dayStart, person: 0 });
    for (let i = r.offset; i < r.offset + r.count; i++, o++) {
      const lx = s[i * 4]!,
        ly = s[i * 4 + 1]!;
      points.set([(lx - cx) * groundScale, groundAt(grid, lx, ly) + clearM, (ly - cy) * groundScale, s[i * 4 + 2]!], o * 4);
    }
    const end = r.offset + r.count - 1;
    downhill[0] += s[end * 4]! - s[r.offset * 4]!;
    downhill[1] += s[end * 4 + 1]! - s[r.offset * 4 + 1]!;
  }

  // A ride or a run goes over the street map, repainted in flat colors.
  if (ride) options.onStatus('map');
  const mapLand = ride
    ? await loadMapImage(meta, cx, cy, halfM / groundScale, RIDE_MAP_PX, () => {}).catch((err) => {
        throw new PlayerError('tiles', err.message);
      })
    : null;
  if (control.destroyed()) return;
  // A ski day's pistes, painted on the snow; the trees keep off them.
  const pisteMap = ride ? null : paintPistes(meta, cx, cy, halfM / groundScale, groundScale, PISTE_MAP_PX);
  const { cableHeight, cableGap, chairSpacing, middleGap, pylonSpacing } = LOOK.lift3d;
  const liftSizes = {
    cableHeight: cableHeight * pxM,
    cableGap: cableGap * pxM,
    pylonSpacing: pylonSpacing * pxM,
    chairSpacing: chairSpacing * pxM,
    middleGap: middleGap * pxM,
  };
  const lifts = buildLifts(meta, s, altitudes, cx, cy, groundScale, grid, dayStart, liftSizes, 1);
  control.onCleanup(lifts.free);
  const track = Object.assign((t: number) => trackAt(plan.track, meta.sample_s, t), plan.track);
  const jackets = ride === 'road' || ride === 'mountain' ? [rgb(LOOK.rides[ride].jacket)] : undefined;
  const viewYaw = Math.atan2(downhill[0], downhill[1]);
  const pines = mapLand
    ? scatterProps(grid, points, mapLand, groundScale, pxM, viewYaw)
    : scatterPines(grid, points, lifts.paths, groundScale, pxM, viewYaw, pisteMap ? (x, z) => pisteMap.onPiste(x, z, halfM) : undefined);
  // Solid figures among the trees and houses; on the snow, the lift too. The fantasy map swaps each
  // for its counterpart: the hooded figure or the horse, firs and cottages, the rope lift.
  const fantasy = options.map === 'fantasy';
  const cartoonFigure = figureFor(options.activity, ride);
  const figure = fantasy ? (FANTASY_FIGURE.get(cartoonFigure) ?? cartoonFigure) : cartoonFigure;
  const riderUnit = ride ? Math.min(pxM, LOOK.rides.riderMaxM) : pxM;
  // Solid props as big as the flat ones in the wide view, where flat ones are their size in pixels
  // (times the figure scale) and solid ones are seen from the wide view's distance: set by fitWide.
  let solidPropM = pxM;
  const propStage = (pines: Pine[], unit: number, bare: boolean) =>
    options.props === 'flat' && !fantasy
      ? createToonStage(pines, unit, bare)
      : createSolidPropStage(pines, () => solidPropM, bare, fantasy ? FANTASY_PROPS : undefined);
  const stage: Stage = withFigures(
    ride
      ? propStage(pines, pxM, true)
      : withLift(propStage(pines, pxM, false), createLiftsStage(lifts.parts, pxM, fantasy ? 'fantasy' : 'cartoon')),
    figure,
    runs.length + 1,
    riderUnit,
    jackets,
  );
  const placeOf = (t: number): Vec3 => {
    const run = runAt(t);
    if (run) {
      const [x, y, z] = sampleRun(points, run, (t - run.start) / meta.sample_s);
      return [x, y - clearM, z];
    }
    return lifts.riderPlace(t, 0)?.at ?? onGround(track(t));
  };
  const onGround = ([x, y]: Point): Vec3 => [(x - cx) * groundScale, groundAt(grid, x, y), (y - cy) * groundScale];
  const runAt = (t: number) => packed.find((r) => t >= r.start && t <= r.start + (r.count - 1) * meta.sample_s);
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
    if (!fresh)
      for (const key of Object.keys(EASE_S) as (keyof Pose)[]) {
        next[key] = was[key] + (pose[key] - was[key]) * (1 - Math.exp(-dt / EASE_S[key]));
      }
    posed.set(run, next);
    return next;
  };
  // How a figure crouches: skiers and cyclists at speed, a runner's stride lengthens sooner.
  const crouchAt =
    ride === 'run' ? (kmh: number) => Math.min(1, kmh / 18) : (kmh: number) => Math.min(1, Math.max(0, (kmh - 20) / 40)) * 0.75;
  const longestRun = Math.max(...runs.map((r) => r.count));
  const scene = await createDayScene(canvas, points, packed, stage, 1, ride ? 'street' : 'snow', fantasy ? 'fantasy' : 'cartoon');
  if (control.destroyed()) {
    scene.destroy();
    return;
  }
  control.onCleanup(scene.destroy);
  control.onScene?.(scene);
  scene.setTerrain(grid.heights, gridN, mapLand?.image ?? pisteMap?.image);
  scene.setCables(lifts.cables);
  let swayTime = 0;

  // The wide view: on the downhill side of the route, looking back up the slopes, pulled back until
  // all of it fits. The camera follows the rider; drag to look around, pinch to zoom.
  let meanY = 0;
  for (let i = 0; i < total; i++) meanY += points[i * 4 + 1]! / total;
  const wideView = { target: [0, meanY, 0] as [number, number, number], distance: halfM * 2.5, yaw: viewYaw, pitch: PITCH };
  let wideDistance = 0; // the camera's distance when the route just fits, where cartoon figures have their set size
  // Everywhere the route goes: the runs, the lifts' stations, and the stretches between them.
  const framed: Vec3[] = [...lifts.stations.map(({ at }) => at)];
  for (let i = 0; i < total; i += 7) framed.push([points[i * 4]!, points[i * 4 + 1]!, points[i * 4 + 2]!]);
  const lastEnd = Math.max(...packed.map((r) => r.start + (r.count - 1) * meta.sample_s));
  const duration = lastEnd + LEAD_S;
  for (let t = 0; t < duration; t += FIT_TRACK_S) framed.push(onGround(track(t)));
  const fitWide = () => {
    const [w, h] = control.size();
    if (w === 0 || h === 0) return;
    const half: [number, number] = [(w - 32) / w, (h - 32) / h]; // in clip units, 16 px in from each edge
    const view = { ...wideView };
    for (let k = 0; k < 8; k++) {
      const { raw } = cameraMatrices(view, w / h);
      let reach = 0;
      for (const place of framed) {
        const p = projectToScreen(raw, [...place], w, h);
        if (!p) {
          reach = 2;
          break;
        }
        const x = (p.x / w) * 2 - 1,
          y = 1 - (p.y / h) * 2;
        reach = Math.max(reach, Math.abs(x) / half[0], Math.abs(y) / half[1]);
      }
      view.distance *= reach / FIT_REACH;
    }
    wideView.distance = wideDistance = view.distance;
    solidPropM = (figureScale * wideDistance * Math.tan(FOVY / 2) * 2) / h;
  };
  control.onCleanup(control.watchSize(fitWide));
  fitWide();
  const { cam } = createOrbit(
    canvas,
    { target: [...wideView.target], yaw: 0, pitch: FOLLOW_PITCH, distance: (wideDistance * figureScale) / LOOK.toon.followZoom },
    { wheel: false },
  );
  options.onStatus('ready');

  const sunAt = (seconds: number) => sunPosition(DATE, lat, lng, seconds, meta.utc_offset_s / 3600);
  const highlights = ride
    ? []
    : [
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
    if (metresAt(t) < QUICK_STILL_M) return 'rest';
    if (ride === 'mountain') {
      // climbs pass quickly, like lifts, and the time goes to the descents
      const climb = (placeOf(t + RIDE_PARTS_S)[1] - placeOf(t - RIDE_PARTS_S)[1]) / (2 * RIDE_PARTS_S);
      return climb > RIDE_CLIMB_MPS ? 'lift' : 'run';
    }
    const run = runAt(t);
    if (run && highlights.includes(run)) return 'highlight';
    if (run) return 'run';
    return lifts.riderAt(t, 0).riderLift >= 0 ? 'lift' : 'run'; // the rest is getting about, so it isn't cut
  };
  /** How far a stop's end is from its start, shared out over its samples: wandering leaves you somewhere else. */
  const hopAt = (t: number) => {
    const stop = track.stops.find(([from, to]) => t >= from && t <= to);
    if (!stop || lifts.riderAt(t, 0).riderLift >= 0) return 0;
    const [a, b] = [placeOf(stop[0]), placeOf(stop[1] + meta.sample_s)];
    return (Math.hypot(b[0] - a[0], b[2] - a[2]) * meta.sample_s) / (stop[1] - stop[0] + meta.sample_s);
  };
  // A set length: the replay plus a hold on the finished picture, in the proportion QUICK_LENGTH_S to QUICK_HOLD_S (41 + 4 s).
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
    travelled[k] = travelled[k - 1]! + Math.hypot(b[0] - a[0], b[1] - a[1]);
  }
  const doneAt = (t: number) => {
    const f = Math.min(ticks - 1, Math.max(0, t / meta.sample_s));
    const i = Math.floor(f),
      j = Math.min(i + 1, ticks - 1);
    return (travelled[i]! + (travelled[j]! - travelled[i]!) * (f - i)) / Math.max(travelled[ticks - 1]!, 1e-6);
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
    const quick = pace.kind === 'fixed' ? fitted(pace.seconds) : null;
    const factor = pace.kind === 'speed' ? pace.factor : 1;
    // The whole animation, hold included, in real seconds, and where in it replay time `time` is.
    const totalS = quick ? quick.total + holdOf(pace.kind === 'fixed' ? pace.seconds : 0) : duration / factor + HOLD_S;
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
    if (quick && pace.kind === 'fixed') {
      const clip = quick.clipAt(t);
      const shot = shotOf(pace.seconds, w / h).at(clip);
      settled += (1 - settled) * (1 - Math.exp(-dt / SHOT_SETTLE_S));
      // Out from and back to the whole route: 1 is the wide view.
      const wideness = Math.max(1 - settled, 1 - smooth(clip / SHOT_OPEN_S), smooth((clip - quick.total + SHOT_CLOSE_S) / SHOT_CLOSE_S));
      const near = Math.max(cam.distance * shot.zoom, shot.reach);
      view = {
        ...cam,
        target: wideView.target.map((v, i) => shot.target[i]! + (v - shot.target[i]!) * wideness) as typeof cam.target,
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
      followed ??= { target: [at[0], at[1], at[2]], yaw: behind };
      const catchUp = 1 - Math.exp(-dt / FOLLOW_SETTLE_S),
        swingRound = 1 - Math.exp(-dt / FOLLOW_TURN_S);
      const [fx, fy, fz] = followed.target;
      followed.target = [fx + (at[0] - fx) * catchUp, fy + (at[1] - fy) * catchUp, fz + (at[2] - fz) * catchUp];
      followed.yaw += Math.atan2(Math.sin(behind - followed.yaw), Math.cos(behind - followed.yaw)) * swingRound;
      view = { ...cam, target: followed.target, yaw: followed.yaw + cam.yaw };
    }
    const { viewProj, eye } = cameraMatrices(view, w / h);
    const trail = TRAILS.day;
    stage.clear();
    lifts.placeChairs(stage, t, 0, swayTime, true, playing ? dt : 0);
    const cycle = (now / 1000) * CYCLE_RATE; // pedals and strides keep a steady beat
    placeSkiers(
      stage,
      points,
      skiHeadings,
      bodyHeadings,
      (r, pose) => easePose(r, pose, t, dt),
      packed,
      t,
      1,
      meta.sample_s,
      clearM,
      20 * pxM,
      cycle,
      crouchAt,
    );
    const run = runAt(t);
    if (run) {
      facing = skiHeadings[run.offset + Math.floor((t - run.start) / meta.sample_s)]!; // to carry on the same way afterwards
    } else if (!lifts.riderPlace(t, 0)) {
      const { at, kmh, pitch } = offPiste(t);
      stage.skier({ at, yaw: facing, body: facing, pitch, lean: 0, crouch: 0, tint: speedRgb(kmh), phase: cycle });
    }
    scene.render(
      {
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
      },
      {
        viewProj,
        eye,
        gridN,
        gridSpacing: (2 * halfM) / (gridN - 1),
        fogNear: wideView.distance * 1.2,
        fogFar: wideView.distance * 3,
        time: now / 1000,
        ...sunLight(sun.elevation, sun.azimuth),
      },
      (wideDistance / view.distance) * figureScale,
      true,
      ride ? null : { halfM: LOOK.toon.trackHalfPx * pxM * Math.sqrt(view.distance / wideDistance) },
      [],
      now / 1000,
    );
    options.onFrame({ clipS: Math.min(clipOf(time), totalS), totalS, doneFraction: doneAt(t), sample: sampleAt(t), playing });
    control.schedule(frame);
  };
  control.schedule(frame);
}

type Point = [number, number];

function topSpeed(points: Float32Array, r: PackedRun) {
  let top = 0;
  for (let i = r.offset; i < r.offset + r.count; i++) top = Math.max(top, points[i * 4 + 3]!);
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
function buildPace(
  duration: number,
  step: number,
  partAt: (t: number) => keyof typeof QUICK_S,
  amountAt: (t: number) => number,
  hopAt: (t: number) => number,
  length: number,
) {
  const parts = Array.from({ length: Math.ceil(duration / step) + 1 }, (_, k) => partAt(k * step));
  // Stops don't count: they pass in a blink, between whatever comes either side of them.
  const moving = parts.flatMap((part, k) => (part === 'rest' ? [] : [k]));
  const amounts = moving.map((k) => amountAt(k * step));
  const shares = parts.map(() => 1);
  moving.forEach((k, i) => {
    const near = amounts.slice(Math.max(0, i - QUICK_SPEED_SAMPLES), i + QUICK_SPEED_SAMPLES + 1);
    shares[k] = near.reduce((sum, v) => sum + v, 0) / near.length;
  });
  const totals = { highlight: 0, run: 0, lift: 0, rest: 0 };
  parts.forEach((part, k) => {
    totals[part] += shares[k]!;
  });
  const pace = totals.run / QUICK_S.run; // amount per second on screen
  const blink = QUICK_S.rest / Math.max(1, parts.length - moving.length); // seconds for a sample of a stop
  const wanted = parts.map((part, k) =>
    part === 'rest' ? step / Math.max(blink, hopAt(k * step) / pace) : (step * totals[part]) / (shares[k]! * QUICK_S[part]),
  );
  const easing = Math.LN2 / QUICK_DOUBLING_S;
  let logRates: number[] = [];
  let clips: number[] = [];
  let scale = 1;
  for (let round = 0; round < 12; round++) {
    logRates = wanted.map((w) => Math.log(w * scale));
    const hold = (k: number, from: number) => {
      logRates[k] = Math.min(logRates[k]!, logRates[from]! + (easing * step) / Math.exp(logRates[from]!));
    };
    for (let i = 1; i < moving.length; i++) hold(moving[i]!, moving[i - 1]!);
    for (let i = moving.length - 2; i >= 0; i--) hold(moving[i]!, moving[i + 1]!);
    clips = [0];
    for (let k = 1; k < parts.length; k++) clips.push(clips[k - 1]! + step / Math.exp(logRates[k - 1]!));
    scale *= clips[clips.length - 1]! / length;
  }
  const total = clips[clips.length - 1]!;
  return {
    total,
    rateAt: (t: number) => Math.exp(logRates[Math.max(0, Math.min(parts.length - 1, Math.floor(t / step)))]!),
    /** How far into the replay, in real seconds, replay time t comes. */
    clipAt(t: number) {
      if (t <= 0) return 0;
      if (t >= duration) return total + (t - duration);
      const k = Math.floor(t / step);
      return clips[k]! + (clips[k + 1]! - clips[k]!) * (t / step - k);
    },
    /** The replay time this far into the replay. */
    timeAt(clip: number) {
      if (clip <= 0) return 0;
      if (clip >= total) return duration + (clip - total);
      let [low, high] = [0, clips.length - 1];
      while (high - low > 1) {
        const middle = (low + high) >> 1;
        if (clips[middle]! <= clip) low = middle;
        else high = middle;
      }
      return (low + (clip - clips[low]!) / (clips[high]! - clips[low]!)) * step;
    },
  };
}
type Pace = ReturnType<typeof buildPace>;

const smooth = (x: number) => {
  const k = Math.min(1, Math.max(0, x));
  return k * k * (3 - 2 * k);
};

/** `values` blurred over about `seconds` each way at `SHOT_FPS`. */
function blurred(values: number[], seconds: number) {
  const reach = Math.round(seconds * SHOT_FPS * 2);
  const weights = Array.from({ length: reach * 2 + 1 }, (_, i) => Math.exp(-0.5 * ((i - reach) / (seconds * SHOT_FPS)) ** 2));
  return values.map((_, k) => {
    let [sum, weight] = [0, 0];
    weights.forEach((w, i) => {
      const v = values[Math.min(values.length - 1, Math.max(0, k + i - reach))]!;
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
function buildShot(
  pace: Pace,
  placeAt: (t: number) => Vec3,
  partAt: (t: number) => keyof typeof QUICK_S,
  wideYaw: number,
  aspect: number,
  pitch: number,
  tuning: ShotTuning = {},
) {
  const { zoom: zoomBy = 1, reachS = SHOT_REACH_S, frame = SHOT_FRAME } = tuning;
  const count = Math.ceil(pace.total * SHOT_FPS) + 1;
  const places = Array.from({ length: count }, (_, k) => placeAt(pace.timeAt(k / SHOT_FPS)));
  const target = ([0, 1, 2] as const).map((axis) =>
    blurred(
      places.map((p) => p[axis]),
      SHOT_MOVE_S,
    ),
  );
  // Directions along a line add up doubled: then going up one way and down the other agree.
  const moves = places.map((_, k) => {
    const [from, to] = [Math.max(0, k - SHOT_FPS), Math.min(count - 1, k + SHOT_FPS)];
    return [target[0]![to]! - target[0]![from]!, target[2]![to]! - target[2]![from]!] as const;
  });
  const doubled = (f: (a: number) => number) =>
    blurred(
      moves.map(([x, z]) => Math.hypot(x, z) * f(2 * Math.atan2(x, z))),
      SHOT_TURN_S,
    );
  const [cosines, sines] = [doubled(Math.cos), doubled(Math.sin)];
  const offsets = places.map((_, k) => {
    const line = Math.atan2(sines[k]!, cosines[k]!) / 2 + (aspect < 1 ? 0 : Math.PI / 2);
    const turn = Math.asin(Math.sin(line - wideYaw)); // the same line, nearest the wide view
    // Straight by the time it zooms out, as well as when it zooms in, which move enough on their own.
    const room = Math.max(0, Math.min(k / SHOT_FPS - SHOT_OPEN_S, pace.total - SHOT_CLOSE_S - k / SHOT_FPS)) * SHOT_TURN_RATE;
    return Math.min(SHOT_MAX_TURN, room, Math.max(-SHOT_MAX_TURN, -room, turn));
  });
  const most = SHOT_TURN_RATE / SHOT_FPS;
  for (let k = 1; k < count; k++) offsets[k] = Math.min(offsets[k - 1]! + most, Math.max(offsets[k - 1]! - most, offsets[k]!));
  for (let k = count - 2; k >= 0; k--) offsets[k] = Math.min(offsets[k + 1]! + most, Math.max(offsets[k + 1]! - most, offsets[k]!));
  const yaws = blurred(offsets, SHOT_MOVE_S).map((offset) => wideYaw + offset);
  const reachSteps = Math.round(reachS * SHOT_FPS);
  const reach = places.map((_, k) => {
    const [sin, cos] = [Math.sin(yaws[k]!), Math.cos(yaws[k]!)];
    let far = 0;
    for (let j = Math.max(0, k - reachSteps); j <= Math.min(count - 1, k + reachSteps); j++) {
      const [x, y, z] = [places[j]![0] - target[0]![k]!, places[j]![1] - target[1]![k]!, places[j]![2] - target[2]![k]!];
      const across = Math.abs(x * cos - z * sin) / aspect;
      const upDown = Math.abs(x * sin + z * cos) * Math.sin(pitch) + Math.abs(y) * Math.cos(pitch);
      far = Math.max(far, across, upDown);
    }
    return far / frame;
  });
  const smoothReach = blurred(reach, SHOT_MOVE_S);
  const zoom = blurred(
    Array.from({ length: count }, (_, k) => SHOT_ZOOM[partAt(pace.timeAt(k / SHOT_FPS))] * zoomBy),
    SHOT_MOVE_S,
  );
  return {
    at(clip: number) {
      const f = Math.min(count - 1, Math.max(0, clip * SHOT_FPS));
      const i = Math.floor(f),
        j = Math.min(i + 1, count - 1),
        k = f - i;
      const mix = (values: number[]) => values[i]! + (values[j]! - values[i]!) * k;
      return { target: target.map(mix) as [number, number, number], yaw: mix(yaws), zoom: mix(zoom), reach: mix(smoothReach) };
    },
  };
}
type Shot = ReturnType<typeof buildShot>;

type PackedRun = { offset: number; count: number; start: number; person: number };
type Pose = { yaw: number; body: number; pitch: number; lean: number; crouch: number };

/** Interpolated (x, y, z, km/h) at a fractional sample index of a run. */
function sampleRun(points: Float32Array, r: PackedRun, f: number) {
  const i = Math.floor(f),
    j = Math.min(i + 1, r.count - 1),
    k = f - i;
  const [a, b] = [(r.offset + i) * 4, (r.offset + j) * 4];
  const at = (n: number) => points[a + n]! + (points[b + n]! - points[a + n]!) * k;
  return [at(0), at(1), at(2), at(3)] as const; // x, y, z, km/h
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
    for (let i = end; i >= offset && facing === null; i--) {
      // for a start that stands still
      const [x, z] = [points[end * 4]! - points[i * 4]!, points[end * 4 + 2]! - points[i * 4 + 2]!];
      if (Math.hypot(x, z) > 1) facing = Math.atan2(x, z);
    }
    let yaw = facing ?? 0;
    for (let i = offset; i <= end; i++) {
      let [x, z] = [0, 0];
      for (let k = Math.max(offset, i - samples); k < Math.min(end, i + samples); k++) {
        if (points[k * 4 + 3]! < TRACK_STILL_KMH) continue; // standing still, the GPS only wanders
        const weight = samples + 1 - Math.abs(k + 0.5 - i);
        x += (points[(k + 1) * 4]! - points[k * 4]!) * weight;
        z += (points[(k + 1) * 4 + 2]! - points[k * 4 + 2]!) * weight;
      }
      if (points[i * 4 + 3]! >= TRACK_STILL_KMH && Math.hypot(x, z) > 1) yaw += shortestTurn(yaw, Math.atan2(x, z));
      headings[i] = yaw; // stopped, you keep facing the way you were
    }
    // Limit the rate both ways, so a sharp turn spreads around its moment instead of lagging behind it.
    const limit = (i: number, from: number) => {
      headings[i] = Math.min(headings[from]! + maxPerSample, Math.max(headings[from]! - maxPerSample, headings[i]!));
    };
    for (let i = offset + 1; i <= end; i++) limit(i, i - 1);
    for (let i = end - 1; i >= offset; i--) limit(i, i + 1);
  }
  return headings;
}

const shortestTurn = (from: number, to: number) => Math.atan2(Math.sin(to - from), Math.cos(to - from));

function placeSkiers(
  stage: Stage,
  points: Float32Array,
  skiHeadings: Float32Array,
  bodyHeadings: Float32Array,
  ease: (run: PackedRun, pose: Pose) => Pose,
  runs: PackedRun[],
  time: number,
  stagger: number,
  sampleS: number,
  lift: number,
  skierLength: number,
  phase: number,
  crouchAt: (kmh: number) => number,
) {
  const sample = (r: PackedRun, f: number) => sampleRun(points, r, f);
  for (const r of runs) {
    const now = (time - stagger * r.start) / sampleS,
      last = r.count - 1;
    if (now < 0 || now > last) continue;
    const p = sample(r, now),
      before = sample(r, Math.max(now - 2, 0)),
      after = sample(r, Math.min(now + 2, last));
    const flat = Math.hypot(after[0] - before[0], after[2] - before[2]);
    const at = (headings: Float32Array, f: number) => {
      const i = Math.floor(f),
        j = Math.min(i + 1, last);
      return headings[r.offset + i]! + (headings[r.offset + j]! - headings[r.offset + i]!) * (f - i);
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
    stage.skier({
      at: [p[0], p[1] - lift, p[2]],
      yaw: pose.yaw,
      body: pose.body,
      pitch: pose.pitch,
      lean: pose.lean,
      crouch: pose.crouch,
      tint: speedRgb(p[3]),
      day: r.person,
      phase,
    });
  }
}

/** The trail color at a speed, as the scene's ramp gives it. */
function speedRgb(kmh: number) {
  const ramp = LOOK.trail.speedColors.map(rgb);
  let color = ramp[0]!;
  for (let i = 1; i < SPEED_STOPS.length; i++) {
    if (kmh > SPEED_STOPS[i - 1]!) {
      const k = Math.min(1, (kmh - SPEED_STOPS[i - 1]!) / (SPEED_STOPS[i]! - SPEED_STOPS[i - 1]!));
      const [lo, hi] = [ramp[i - 1]!, ramp[i]!];
      color = [lo[0] + (hi[0] - lo[0]) * k, lo[1] + (hi[1] - lo[1]) * k, lo[2] + (hi[2] - lo[2]) * k];
    }
  }
  return color;
}

/** Trees where the map has forest and houses where it has towns, clear of the route, far ones first. */
function scatterProps(grid: HeightGrid, points: Float32Array, { landAt }: MapLand, groundScale: number, pxM: number, viewYaw: number) {
  const { across, most, forestChance, townChance, treePx, housePx, clearancePx } = LOOK.rides.props;
  const n = grid.n,
    step = grid.step * groundScale,
    half = ((n - 1) * step) / 2;
  const cell = (2 * half) / across;
  const blocked = new Uint8Array(across * across);
  const margin = Math.ceil((clearancePx * pxM) / cell);
  const cellOf = (v: number) => Math.floor((v + half) / cell);
  for (let i = 0; i < points.length; i += 4) {
    const [c, r] = [cellOf(points[i]!), cellOf(points[i + 2]!)];
    for (let a = Math.max(0, r - margin); a <= Math.min(across - 1, r + margin); a++) {
      for (let b = Math.max(0, c - margin); b <= Math.min(across - 1, c + margin); b++) blocked[a * across + b] = 1;
    }
  }
  let seed = 12345; // the same ones on every load
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const props: Pine[] = [];
  for (let r = 0; r < across; r++) {
    for (let c = 0; c < across; c++) {
      const [x, z] = [-half + (c + random()) * cell, -half + (r + random()) * cell];
      const land = landAt((x + half) / (2 * half), (z + half) / (2 * half));
      const house = land === 'town' || land === 'roofs';
      if (blocked[r * across + c] || !(house || land === 'forest') || random() > (house ? townChance : forestChance)) continue;
      const [gc, gr] = [Math.round((x + half) / step), Math.round((z + half) / step)];
      const y = grid.heights[Math.min(n - 1, gr) * n + Math.min(n - 1, gc)]!;
      props.push({ foot: [x, y, z], size: (house ? housePx : treePx) * (0.8 + random() * 0.5), house, shade: random() });
    }
  }
  const keep = Math.min(1, most / props.length);
  const toEye = [Math.sin(viewYaw), Math.cos(viewYaw)] as const;
  return props
    .filter(() => random() < keep)
    .sort((a, b) => a.foot[0] * toEye[0] + a.foot[2] * toEye[1] - (b.foot[0] * toEye[0] + b.foot[2] * toEye[1]));
}

/** Forests on the snow: clumps of pines below the treeline, clear of your runs and lifts, far ones first. */
function scatterPines(
  grid: HeightGrid,
  points: Float32Array,
  paths: Vec3[],
  groundScale: number,
  pxM: number,
  viewYaw: number,
  onPiste?: (x: number, z: number) => boolean,
) {
  const { count, treelineM, sizePx, clearancePx } = LOOK.pines;
  const n = grid.n,
    step = grid.step * groundScale,
    half = ((n - 1) * step) / 2;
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
  for (let i = 0; i < points.length; i += 4) block(points[i]!, points[i + 2]!);
  paths.forEach(([x, , z]) => {
    block(x, z);
  });

  let seed = 12345; // the same trees on every load
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const pines: Pine[] = [];
  for (let tries = 0; tries < count * 12 && pines.length < count; tries++) {
    const x = (random() * 2 - 1) * half * 0.98,
      z = (random() * 2 - 1) * half * 0.98;
    const [c, r] = [cellOf(x), cellOf(z)];
    if (blocked[r * n + c] || onPiste?.(x, z)) continue;
    const y = grid.heights[r * n + c]!;
    const across = Math.abs(grid.heights[r * n + Math.min(n - 1, c + 1)]! - y) / step,
      down = Math.abs(grid.heights[Math.min(n - 1, r + 1) * n + c]! - y) / step;
    if (y > treelineM || Math.max(across, down) > 1) continue;
    // Soft waves of forest and clearing, so trees clump, thinning out toward the treeline.
    const clumps = Math.sin(x / (half * 0.11) + Math.sin(z / (half * 0.17)) * 2) + Math.sin(z / (half * 0.09) - x / (half * 0.23));
    if (clumps < 0.1 || random() > (treelineM - y) / 300) continue;
    pines.push({ foot: [x, y, z], size: sizePx * (0.75 + random() * 0.6) });
  }
  // Sprites blend in order: far trees first, as seen from the view the page opens with.
  const toEye = [Math.sin(viewYaw), Math.cos(viewYaw)] as const;
  return pines.sort((a, b) => a.foot[0] * toEye[0] + a.foot[2] * toEye[1] - (b.foot[0] * toEye[0] + b.foot[2] * toEye[1]));
}
