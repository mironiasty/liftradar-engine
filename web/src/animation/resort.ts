// A liftradar resort in 3D, with no route: its land, pistes, forest and every lift, the chairs going
// round slowly, in the realistic map with the pistes in their colours, the camera turning slowly
// around it until you take it. The core finds the resort and works out its land, lifts and pistes
// (ski::resort_view, liftradar's docs/3d-engine-plan.md step 1); this fetches and assembles the scene
// from the same parts as player.ts's day, with the lifts and trees in metres (look.json's `resort`)
// instead of the wide view's cartoon unit. Not in the app's API yet: only dev/resort.html uses it.

import * as d from 'typegpu/data';
import type { DayMeta, Piste, ResortLift } from '../animation-api';
import * as core from '../core/wasm/core.js';
import { fitDistance, type View } from './camera.ts';
import { autoResize, projection } from './common.ts';
import { terrainSize } from './heights.ts';
import { buildLifts } from './lifts.ts';
import { LOOK } from './look.ts';
import { createLiftsStage, createSolidPropStage, REALISTIC_PROPS, withLift } from './meshes.ts';
import { cameraMatrices, createOrbit } from './orbit.ts';
import { paintPistes } from './pistes.ts';
import { scatterPines } from './props.ts';
import { REAL, terrainLook } from './realistic.ts';
import { createDayScene } from './scene.ts';
import { sunLight, sunPosition } from './sun.ts';
import { loadHeightGrid } from './terrain.ts';

export interface ResortViewOptions {
  /** `<country>/<id>`, as liftradar has it. */
  resort: string;
  /** Metres a model unit, for the lifts (look.json's `lift3d` sizes are in units) and the trees; look.json's `resort` when unset. */
  liftM?: number;
  treeM?: number;
  /** Metres between pylons; the cables follow the ground from one to the next. */
  pylonM?: number;
  /** The chairs at this many times a lift's speed (1: as fast as they really go). */
  idleRate?: number;
  /** Land around the resort's outline, in metres, each side. */
  marginM?: number;
  /** Seen from this high, in radians above the ground. */
  pitch?: number;
  /** The camera this many times as far as the whole resort needs: below 1 closer in. */
  zoom?: number;
  /** Looking at this [lon, lat], rather than the resort's middle. */
  target?: [number, number];
  /** Turns of the camera a minute until it's touched; 0 stands still. */
  turnsPerMinute?: number;
  onStatus(status: 'tiles' | 'terrain' | 'ready' | { error: string }): void;
  /** Once ready: what was found, for the page to show. */
  onInfo?(info: { name: string; lifts: number; pistes: number; halfM: number }): void;
}

export interface ResortView {
  /** Trees in metres a model unit, without building the scene again. */
  setTreeM(m: number): void;
  destroy(): void;
}

/** What the core makes of a resort on its tiles (ski::ResortView): its land, outline, lifts and pistes. */
type ResortViewData = {
  name: string;
  land: { origin: [number, number]; unitM: number; centre: [number, number]; halfM: number; groundScale: number; lat: number; lng: number };
  /** In local units, as the lifts and pistes. */
  outline: [number, number][];
  lifts: ResortLift[];
  pistes: Piste[];
};

async function fetched(url: string): Promise<Response | null> {
  const response = await fetch(url);
  return response.ok ? response : null; // a tile's 404: nothing there
}
const json = async <T>(url: string) => ((await (await fetched(url))?.json()) as T | undefined) ?? null;

/** The resort found in resorts.geojson, and what the core makes of it on the tiles under it. */
async function loadResort(id: string, marginM: number): Promise<ResortViewData> {
  const base = core.skiBase();
  const meta = await json<{ build: string; resorts: string; attribution: string }>(core.skiMetaUrl());
  if (!meta) throw new Error('no ski tiles');
  const resorts = await (await fetched(`${base}${meta.resorts}?b=${meta.build}`))?.text();
  const place = resorts && core.findResort(resorts, id);
  if (!place) throw new Error(`no outline for ${id}`);
  const xy = core.resortTiles(place);
  const urls = Array.from({ length: xy.length / 2 }, (_, k) => core.skiTileUrl(xy[2 * k]!, xy[2 * k + 1]!, meta.build));
  const texts = await Promise.all(urls.map(async (url) => (await (await fetched(url))?.text()) ?? ''));
  const tiles = core.mergeSkiTiles(meta.attribution, texts);
  try {
    const view = tiles.resortView(place, marginM);
    if (!view) throw new Error(`no outline for ${id}`);
    return JSON.parse(view) as ResortViewData;
  } finally {
    tiles.free();
  }
}

export function createResortViewer(canvas: HTMLCanvasElement, options: ResortViewOptions): ResortView {
  let destroyed = false;
  let frameId = 0;
  let treeM = options.treeM ?? LOOK.resort.treeM;
  const cleanups: (() => void)[] = [];

  const start = async () => {
    if (!navigator.gpu || !(await navigator.gpu.requestAdapter())) throw new Error('webgpu');
    options.onStatus('tiles');
    const R = LOOK.resort;
    const liftM = options.liftM ?? R.liftM;
    const resort = await loadResort(options.resort, options.marginM ?? R.marginM);
    if (destroyed) return;

    // The land the core worked out: square round the outline, in local units from its north-west corner.
    const { land } = resort;
    const { groundScale, halfM, lat, lng } = land;
    const [cx, cy] = land.centre;
    const half = halfM / groundScale;
    const meta: DayMeta = {
      date: new Date().toISOString().slice(0, 10),
      utc_offset_s: 3600,
      origin: land.origin,
      unit_m: land.unitM,
      sample_s: 3,
      samples: 0,
      activities: [],
    };
    const local = projection(meta);
    const { lifts: resortLifts, pistes } = resort;
    if (resortLifts.length) meta.resort_lifts = resortLifts;
    if (pistes.length) meta.pistes = pistes;

    options.onStatus('terrain');
    const { n: gridN, zoom } = terrainSize({ halfM, groundScale });
    const grid = await loadHeightGrid(meta, cx, cy, half, gridN, zoom);
    if (destroyed) return;
    const pisteMap = paintPistes(meta, cx, cy, half, groundScale, LOOK.pistes.mapPx);
    const none = new Float32Array(0);
    const lifts = buildLifts(meta, none, none, cx, cy, groundScale, grid, 0, liftM, 1, {
      followGround: true,
      allKinds: true,
      pylonM: options.pylonM ?? R.pylonM,
      idleRate: options.idleRate ?? R.idleRate,
    });
    cleanups.push(lifts.free);
    const pines = scatterPines(
      grid,
      none,
      lifts.paths,
      groundScale,
      treeM,
      0,
      pistes.length ? { pistes, centre: [cx, cy], groundScale, pixelM: (2 * halfM) / LOOK.pistes.mapPx } : undefined,
    );
    const stage = withLift(
      createSolidPropStage(pines, () => treeM, false, REALISTIC_PROPS),
      createLiftsStage(lifts.parts, liftM, 'realistic'),
    );
    // No route: one point, far off, and a run that never starts, so nothing of it is drawn.
    const nowhere = Float32Array.of(1e7, 0, 1e7, 0);
    const scene = await createDayScene(canvas, nowhere, [{ offset: 0, count: 1, start: 1e9 }], stage, 1, 'snow', 'realistic');
    if (destroyed) {
      scene.destroy();
      return;
    }
    cleanups.push(scene.destroy);
    scene.setTerrain(grid.heights, gridN, pisteMap?.image, terrainLook(grid.heights, gridN, halfM, pines));
    scene.setCables(lifts.cables);

    // Framed: the outline's points and the lifts' stations, at the land's height there.
    const world = (lon: number, lat: number): [number, number] => {
      const [x, y] = local.toLocal(lon, lat);
      return [(x - cx) * groundScale, (y - cy) * groundScale];
    };
    const heightAt = (wx: number, wz: number) => {
      const step = (2 * halfM) / (gridN - 1);
      const c = Math.min(gridN - 1, Math.max(0, Math.round((wx + halfM) / step)));
      const r = Math.min(gridN - 1, Math.max(0, Math.round((wz + halfM) / step)));
      return grid.heights[r * gridN + c]!;
    };
    const framed = resort.outline.map(([px, py]) => {
      const [x, z] = [(px - cx) * groundScale, (py - cy) * groundScale];
      return [x, heightAt(x, z), z] as const;
    });
    const stations = lifts.stations.map((s) => s.at);
    const all = [...framed, ...stations];
    const meanY = all.reduce((sum, p) => sum + p[1], 0) / all.length;
    const wide: View = { target: [0, meanY, 0], distance: halfM * 2.5, yaw: 0, pitch: options.pitch ?? (R.pitchDeg * Math.PI) / 180 };
    let wideDistance = halfM * 2.5;
    const fitWide = () => {
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      if (w && h) wide.distance = wideDistance = fitDistance(wide, all, w, h);
    };
    cleanups.push(autoResize(canvas, fitWide));
    fitWide();
    const looked = options.target && world(...options.target);
    const target: [number, number, number] = looked ? [looked[0], heightAt(looked[0], looked[1]), looked[1]] : [...wide.target];
    const { cam } = createOrbit(canvas, { ...wide, target, distance: wide.distance * (options.zoom ?? 1) });
    let touched = false;
    canvas.addEventListener('pointerdown', () => (touched = true), { once: true });
    canvas.addEventListener('wheel', () => (touched = true), { once: true });
    options.onInfo?.({ name: resort.name, lifts: resortLifts.length, pistes: pistes.length, halfM });
    options.onStatus('ready');

    const turn = ((options.turnsPerMinute ?? R.turnsPerMinute) * 2 * Math.PI) / 60;
    const hourAt = () => (REAL.hour >= 0 ? REAL.hour : R.hour) * 3600;
    let last = performance.now();
    let t = 0;
    const frame = (now: number) => {
      if (destroyed) return;
      const dt = Math.min((now - last) / 1000, 0.1);
      last = now;
      t += dt;
      if (!touched) cam.yaw += turn * dt;
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      const { viewProj, eye } = cameraMatrices(cam, w / h);
      const sun = sunPosition(meta.date, lat, lng, hourAt(), meta.utc_offset_s / 3600);
      stage.clear();
      lifts.placeChairs(stage, t, 0, t, true, dt);
      scene.render(
        {
          viewProj,
          viewPx: d.vec2f(w, h),
          time: 0,
          stagger: 1,
          sampleS: meta.sample_s,
          trailCount: 0,
          fadePower: LOOK.trail.fadePower,
          minAlpha: LOOK.trail.minAlpha,
          trailWidthPx: LOOK.rides.trailWidthPx,
          outlined: 0,
        },
        {
          viewProj,
          eye,
          gridN,
          gridSpacing: (2 * halfM) / (gridN - 1),
          fogNear: wideDistance * LOOK.shading.fogNear,
          fogFar: wideDistance * LOOK.shading.fogFar,
          time: now / 1000,
          ...sunLight(sun.elevation, sun.azimuth),
        },
        1,
        true,
        null,
        [],
        now / 1000,
      );
      frameId = requestAnimationFrame(frame);
    };
    frameId = requestAnimationFrame(frame);
  };

  start().catch((err) => {
    if (destroyed) return;
    console.error(err);
    options.onStatus({ error: String(err?.message ?? err) });
  });

  return {
    setTreeM(m) {
      treeM = m;
    },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(frameId);
      cleanups.splice(0).forEach((cleanup) => {
        cleanup();
      });
    },
  };
}
