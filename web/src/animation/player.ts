// The live preview: a route replayed over 3D terrain under that day's sun, by a solid figure, with
// the lifts it rode. The app drives it through src/animation-api.d.ts. One rider, followed by the
// camera: at a multiple of real time, or fitted into a set length, where the camera is planned ahead.

import * as d from 'typegpu/data';
import type {
  createPlayer as CreatePlayer,
  createRecorder as CreateRecorder,
  MapStyle,
  Player,
  PlayerFrame,
  PlayerOptions,
  PlayerPace,
  Recorder,
  ShotTuning,
} from '../animation-api';
import { createRig, fitDistance, type View } from './camera.ts';
import { autoResize, type Day, type DayMeta, rgb } from './common.ts';
import { raiseFlatLand, terrainSize } from './heights.ts';
import { buildLifts } from './lifts.ts';
import { LOOK } from './look.ts';
import { createLiftsStage, createSolidPropStage, FANTASY_PROPS, REALISTIC_PROPS, withLift } from './meshes.ts';
import { cyclist, FANTASY_FIGURE, mountainBiker, REAL_FIGURE, runner, skier, snowboarder } from './models.ts';
import { createMotion } from './motion.ts';
import { cameraMatrices, createOrbit, FOVY } from './orbit.ts';
import { paintPistes } from './pistes.ts';
import { planDay } from './plan.ts';
import { scatterPines, scatterProps } from './props.ts';
import { REAL, terrainLook } from './realistic.ts';
import { type Figure, withFigures } from './rig.ts';
import { createDayScene } from './scene.ts';
import { createToonStage } from './sprites.ts';
import type { Pine, Stage } from './stage.ts';
import { sunLight, sunPosition } from './sun.ts';
import { loadHeightGrid, loadMapImage } from './terrain.ts';
import { cartoonUnit, TUNING } from './tuning.ts';

class PlayerError extends Error {
  constructor(
    readonly code: 'webgpu' | 'tiles' | 'no-runs',
    readonly detail?: string,
  ) {
    super(code);
  }
}

/** A jump asked for: to a fraction of the animation, or of the day's time (`day`). */
interface Seek {
  fraction: number;
  day: boolean;
}

export const createPlayer: typeof CreatePlayer = (canvas, day, options) => {
  let pace: PlayerPace = options.pace;
  let shot: ShotTuning = options.shot ?? {};
  let playing = true;
  let seekTo: Seek | null = null;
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
      seekTo = { fraction: Math.min(1, Math.max(0, fraction)), day: false };
    },
    seekDay(fraction) {
      seekTo = { fraction: Math.min(1, Math.max(0, fraction)), day: true };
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
  let gpu: { settled(): Promise<void>; pixels(): Promise<ImageData> } | null = null;
  let destroyed = false;
  let drawing = true;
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
      drawing: () => drawing,
      keepPixels: options.keepPixels,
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
    advance(seconds) {
      drawing = false;
      try {
        return this.draw(seconds);
      } finally {
        drawing = true;
      }
    },
    settled: () => gpu?.settled() ?? Promise.resolve(),
    pixels: async () => {
      if (!gpu) throw new Error('the recorder is not ready');
      return gpu.pixels();
    },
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
  takeSeek(): Seek | null;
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
  onScene?(scene: { settled(): Promise<void>; pixels(): Promise<ImageData> }): void;
  /** False for a frame that only moves the animation on (Recorder.advance): nothing is drawn. */
  drawing?(): boolean;
  /** Each frame drawn is also copied out, for Recorder.pixels. */
  keepPixels?: boolean;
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
  const pxM = cartoonUnit(halfM, figureScale); // a cartoon size unit, in metres
  const { n: gridN, zoom: heightZoom } = terrainSize(plan);
  const grid = await loadHeightGrid(meta, cx, cy, halfM / groundScale, gridN, heightZoom).catch((err) => {
    throw new PlayerError('tiles', err.message);
  });
  if (control.destroyed()) return;

  if (ride === 'road' || ride === 'run') raiseFlatLand(grid.heights, LOOK.rides.hillScale);
  // A ride or a run goes over the street map, repainted in flat colors.
  if (ride) options.onStatus('map');
  const mapLand = ride
    ? await loadMapImage(meta, cx, cy, halfM / groundScale, LOOK.rides.mapPx, () => {}).catch((err) => {
        throw new PlayerError('tiles', err.message);
      })
    : null;
  if (control.destroyed()) return;
  // A ski day's pistes, painted on the snow; the trees keep off them.
  const pisteMap = ride ? null : paintPistes(meta, cx, cy, halfM / groundScale, groundScale, LOOK.pistes.mapPx);
  // The realistic map is for snow only (docs/realistic-plan.md): a ride on it is drawn as cartoon.
  const asked = options.map ?? 'cartoon';
  const map: MapStyle = asked === 'realistic' && ride ? 'cartoon' : asked;
  // Every kind of lift as itself on the realistic map; the cartoon and fantasy maps have three.
  const lifts = buildLifts(meta, s, altitudes, cx, cy, groundScale, grid, dayStart, pxM, 1, { allKinds: map === 'realistic' });
  control.onCleanup(lifts.free);
  const motion = createMotion(day, grid, lifts, pxM);
  control.onCleanup(motion.free);
  const { points, packed, viewYaw, duration } = motion;
  const jackets = ride === 'road' || ride === 'mountain' ? [rgb(LOOK.rides[ride].jacket)] : undefined;
  const pines = mapLand
    ? scatterProps(grid, points, mapLand.land, groundScale, pxM, viewYaw)
    : scatterPines(
        grid,
        points,
        lifts.paths,
        groundScale,
        pxM,
        viewYaw,
        meta.pistes?.length
          ? { pistes: meta.pistes, centre: plan.centre, groundScale, pixelM: (2 * halfM) / LOOK.pistes.mapPx }
          : undefined,
      );
  // Solid figures among the trees and houses; on the snow, the lift too. The fantasy map swaps each
  // for its counterpart: the hooded figure or the horse, firs and cottages, the rope lift.
  const fantasy = map === 'fantasy';
  const cartoonFigure = figureFor(options.activity, ride);
  const counterpart = fantasy ? FANTASY_FIGURE : map === 'realistic' ? REAL_FIGURE : null;
  const figure = counterpart?.get(cartoonFigure) ?? cartoonFigure;
  const riderUnit = ride ? Math.min(pxM, LOOK.rides.riderMaxM) : pxM;
  // Solid props as big as the flat ones in the wide view, where flat ones are their size in pixels
  // (times the figure scale) and solid ones are seen from the wide view's distance: set by fitWide.
  let solidPropM = pxM;
  const propStage = (pines: Pine[], unit: number, bare: boolean) =>
    options.props === 'flat' && map === 'cartoon'
      ? createToonStage(pines, unit, bare)
      : createSolidPropStage(pines, () => solidPropM, bare, fantasy ? FANTASY_PROPS : map === 'realistic' ? REALISTIC_PROPS : undefined);
  const stage: Stage = withFigures(
    ride ? propStage(pines, pxM, true) : withLift(propStage(pines, pxM, false), createLiftsStage(lifts.parts, pxM, map)),
    figure,
    runs.length + 1,
    riderUnit,
    jackets,
  );
  const scene = await createDayScene(canvas, points, packed, stage, 1, ride ? 'street' : 'snow', map, control.keepPixels);
  if (control.destroyed()) {
    scene.destroy();
    return;
  }
  control.onCleanup(scene.destroy);
  control.onScene?.(scene);
  scene.setTerrain(
    grid.heights,
    gridN,
    mapLand?.image ?? pisteMap?.image,
    map === 'realistic' ? terrainLook(grid.heights, gridN, halfM, pines) : undefined,
  );
  scene.setCables(lifts.cables);
  let swayTime = 0;
  let rate = 1; // replay seconds per real second, just now

  // The wide view: on the downhill side of the route, looking back up the slopes, pulled back until
  // all of it fits. The camera follows the rider; drag to look around, pinch to zoom.
  const wideView = {
    target: [0, motion.meanY, 0] as [number, number, number],
    distance: halfM * 2.5,
    yaw: viewYaw,
    pitch: TUNING.widePitch,
  };
  let wideDistance = 0; // the camera's distance when the route just fits, where cartoon figures have their set size
  const fitWide = () => {
    const [w, h] = control.size();
    if (w === 0 || h === 0) return;
    wideView.distance = wideDistance = fitDistance(wideView, motion.framed, w, h);
    solidPropM = (figureScale * wideDistance * Math.tan(FOVY / 2) * 2) / h;
  };
  control.onCleanup(control.watchSize(fitWide));
  fitWide();
  const { cam } = createOrbit(
    canvas,
    { target: [...wideView.target], yaw: 0, pitch: TUNING.followPitch, distance: (wideDistance * figureScale) / LOOK.toon.followZoom },
    { wheel: false },
  );
  options.onStatus('ready');

  // The realistic map's trial can stand the sun at another hour (realistic.ts).
  const sunAt = (seconds: number) =>
    sunPosition(DATE, lat, lng, map === 'realistic' && REAL.hour >= 0 ? REAL.hour * 3600 : seconds, meta.utc_offset_s / 3600);
  let time = 0; // replay seconds since dayStart
  const rig = createRig();
  control.onCleanup(rig.free);
  let last = control.startAt;
  const frame = (now: number) => {
    if (control.destroyed()) return;
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;
    const pace = control.pace();
    const playing = control.playing();
    const quick = pace.kind === 'fixed' ? motion.fitted(pace.seconds) : null;
    const factor = pace.kind === 'speed' ? pace.factor : 1;
    // The whole animation, hold included, in real seconds, and where in it replay time `time` is.
    const totalS = quick ? quick.total + motion.holdOf(pace.kind === 'fixed' ? pace.seconds : 0) : duration / factor + TUNING.holdS;
    const clipOf = (t: number) => (quick ? quick.clipAt(t) : t / factor);
    const timeOf = (clip: number) => (quick ? quick.timeAt(clip) : clip * factor);
    const seek = control.takeSeek();
    if (seek !== null) time = seek.day ? seek.fraction * duration : timeOf(seek.fraction * totalS);
    if (playing) {
      swayTime += dt;
      time = timeOf(clipOf(time) + dt);
      if (clipOf(time) > totalS) time = 0;
    }
    const t = Math.min(time, duration);
    rate = quick ? quick.rateAt(t) : factor;
    const sun = sunAt(dayStart + t);

    const [w, h] = control.size();
    let view: View = cam;
    if (quick && pace.kind === 'fixed') {
      const clip = quick.clipAt(t);
      const shot = motion.shotOf(pace.seconds, w / h, control.shot?.() ?? options.shot ?? {}).at(clip);
      view = rig.planned(cam, wideView, shot, clip, quick.total, dt);
    } else {
      const { at, heading } = motion.followed(t);
      view = rig.follow(cam, at, heading, dt);
    }
    const { viewProj, eye } = cameraMatrices(view, w / h);
    stage.clear();
    lifts.placeChairs(stage, t, 0, swayTime, true, playing ? dt : 0);
    const cycle = (now / 1000) * TUNING.cycleRate; // pedals and strides keep a steady beat
    motion.placeFigures(stage, t, dt, rate, cycle);
    // Every pass clears what it draws into, so a frame left undrawn changes nothing after it.
    if (control.drawing?.() ?? true)
      scene.render(
        {
          viewProj,
          viewPx: d.vec2f(w, h),
          time: t,
          stagger: 1,
          sampleS: meta.sample_s,
          trailCount: ride ? motion.longestRun : 0, // a ride draws all of itself; a ski day has only its grooves
          fadePower: LOOK.trail.fadePower,
          minAlpha: LOOK.trail.minAlpha,
          trailWidthPx: LOOK.rides.trailWidthPx,
          outlined: ride ? 1 : 0,
        },
        {
          viewProj,
          eye,
          gridN,
          gridSpacing: (2 * halfM) / (gridN - 1),
          fogNear: wideView.distance * LOOK.shading.fogNear,
          fogFar: wideView.distance * LOOK.shading.fogFar,
          time: now / 1000,
          ...sunLight(sun.elevation, sun.azimuth),
        },
        (wideDistance / view.distance) * figureScale,
        true,
        ride ? null : { halfM: LOOK.toon.trackHalfPx * pxM * Math.sqrt(view.distance / wideDistance) },
        [],
        now / 1000,
      );
    options.onFrame({
      clipS: Math.min(clipOf(time), totalS),
      totalS,
      doneFraction: motion.doneAt(t),
      dayFraction: duration > 0 ? t / duration : 0,
      sample: motion.sampleAt(t),
      playing,
    });
    control.schedule(frame);
  };
  control.schedule(frame);
}
