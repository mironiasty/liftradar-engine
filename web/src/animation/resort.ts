// A liftradar resort in 3D, with no route: its land, pistes, forest and every lift, the chairs going
// round slowly, in the realistic map with the pistes in their colours, the camera turning slowly around it until you take it. Stage 0 of
// liftradar's docs/3d-engine-plan.md: built from the same parts as player.ts's day, in TypeScript,
// with the lifts and trees in metres instead of the wide view's cartoon unit. Not in the app's API
// yet: only dev/resort.html uses it.

import * as d from 'typegpu/data';
import type { DayMeta, Piste, ResortLift } from '../animation-api';
import { pisteColour, type SkiData } from '../core/ski';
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
import { TUNING } from './tuning.ts';

const EARTH_CIRCUMFERENCE_M = 40_075_016.686;
const ZOOM = 10; // the ski tiles'

export interface ResortViewOptions {
  /** `<country>/<id>`, as liftradar has it. */
  resort: string;
  /** Metres a model unit, for the lifts (look.json's `lift3d` sizes are in units) and the trees. */
  liftM: number;
  treeM: number;
  /** Metres between pylons; the cables follow the ground from one to the next. */
  pylonM: number;
  /** The chairs at this many times a lift's speed (1: as fast as they really go). */
  idleRate: number;
  /** Land around the resort's outline, in metres, each side. */
  marginM: number;
  /** Seen from this high, in radians above the ground; TUNING.widePitch when unset. */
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

type Feature = { properties: { id: string; name?: string; point?: [number, number] }; geometry: { type: string; coordinates: unknown } };
async function fetched(url: string): Promise<Response | null> {
  const response = await fetch(url);
  return response.ok ? response : null; // a tile's 404: nothing there
}
const json = async <T>(url: string) => ((await (await fetched(url))?.json()) as T | undefined) ?? null;

/** Every [lon, lat] of a (Multi)Polygon. */
function lonLats(geometry: Feature['geometry']): [number, number][] {
  const rings =
    geometry.type === 'MultiPolygon'
      ? (geometry.coordinates as [number, number][][][]).flat()
      : (geometry.coordinates as [number, number][][]);
  return rings.flat();
}

const tileOf = (lon: number, lat: number): [number, number] => {
  const s = Math.sin((lat * Math.PI) / 180);
  const n = 2 ** ZOOM;
  return [Math.floor(((lon + 180) / 360) * n), Math.floor((0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * n)];
};

/** The resort's outline, and the tiles under it, merged by the core (each lift and run once). Free the tiles after. */
async function loadResort(id: string) {
  const base = core.skiBase();
  const meta = await json<{ build: string; resorts: string; attribution: string }>(core.skiMetaUrl());
  if (!meta) throw new Error('no ski tiles');
  const resorts = await json<{ features: Feature[] }>(`${base}${meta.resorts}?b=${meta.build}`);
  const feature = resorts?.features.find((f) => f.properties.id === id);
  if (!feature) throw new Error(`no outline for ${id}`);
  const outline = lonLats(feature.geometry);
  const lons = outline.map((p) => p[0]),
    lats = outline.map((p) => p[1]);
  const [x0, y0] = tileOf(Math.min(...lons), Math.max(...lats));
  const [x1, y1] = tileOf(Math.max(...lons), Math.min(...lats));
  const urls: string[] = [];
  for (let x = x0; x <= x1; x++) for (let y = y0; y <= y1; y++) urls.push(core.skiTileUrl(x, y, meta.build));
  const texts = await Promise.all(urls.map(async (url) => (await (await fetched(url))?.text()) ?? ''));
  return { name: feature.properties.name ?? id, outline, tiles: core.mergeSkiTiles(meta.attribution, texts) };
}

export function createResortViewer(canvas: HTMLCanvasElement, options: ResortViewOptions): ResortView {
  let destroyed = false;
  let frameId = 0;
  let treeM = options.treeM;
  const cleanups: (() => void)[] = [];

  const start = async () => {
    if (!navigator.gpu || !(await navigator.gpu.requestAdapter())) throw new Error('webgpu');
    options.onStatus('tiles');
    const resort = await loadResort(options.resort);
    if (destroyed) return;

    // The land: the outline's box and a margin, square, in local mercator metres from its north-west corner.
    const lons = resort.outline.map((p) => p[0]),
      lats = resort.outline.map((p) => p[1]);
    const merc = (lon: number, lat: number): [number, number] => {
      const s = Math.sin((lat * Math.PI) / 180);
      return [(lon + 180) / 360, 0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)];
    };
    const lat = (Math.min(...lats) + Math.max(...lats)) / 2;
    const lng = (Math.min(...lons) + Math.max(...lons)) / 2;
    const groundScale = Math.cos((lat * Math.PI) / 180);
    const origin = merc(Math.min(...lons), Math.max(...lats));
    const meta: DayMeta = {
      date: new Date().toISOString().slice(0, 10),
      utc_offset_s: 3600,
      origin,
      unit_m: EARTH_CIRCUMFERENCE_M,
      sample_s: 3,
      samples: 0,
      activities: [],
    };
    const local = projection(meta);
    const [ex, ey] = local.toLocal(Math.max(...lons), Math.min(...lats));
    const [cx, cy] = [ex / 2, ey / 2];
    const halfM = (Math.max(ex, ey) / 2) * groundScale + options.marginM;
    const half = halfM / groundScale;

    // Its lifts as the core picks them for a day's resort (each once, the kinds it has a look for, still
    // running), with what the map says of them; its downhill pistes.
    const { tiles } = resort;
    let resortLifts: ResortLift[], runs: SkiData['runs'];
    try {
      resortLifts = JSON.parse(tiles.resortLifts(options.resort, Float64Array.from(origin), EARTH_CIRCUMFERENCE_M, lat));
      runs = (JSON.parse(tiles.json()) as SkiData).runs.filter((r) => r.lr === options.resort && (r.uses?.includes('downhill') ?? false));
    } finally {
      tiles.free();
    }
    const pistes = runs.flatMap((run): Piste[] => {
      const colour = pisteColour(run);
      if (!colour) return [];
      if (run.poly) return [{ colour, areas: run.poly.map((ring) => ring.map((p) => local.toLocal(p[0], p[1]))) }];
      return run.c ? [{ colour, line: run.c.map((p) => local.toLocal(p[0], p[1])) }] : [];
    });
    if (resortLifts.length) meta.resort_lifts = resortLifts;
    if (pistes.length) meta.pistes = pistes;

    options.onStatus('terrain');
    const { n: gridN, zoom } = terrainSize({ halfM, groundScale });
    const grid = await loadHeightGrid(meta, cx, cy, half, gridN, zoom);
    if (destroyed) return;
    const pisteMap = paintPistes(meta, cx, cy, half, groundScale, LOOK.pistes.mapPx);
    const none = new Float32Array(0);
    const lifts = buildLifts(meta, none, none, cx, cy, groundScale, grid, 0, options.liftM, 1, {
      followGround: true,
      allKinds: true,
      pylonM: options.pylonM,
      idleRate: options.idleRate,
    });
    cleanups.push(lifts.free);
    const pines = scatterPines(
      grid,
      none,
      lifts.paths,
      groundScale,
      options.treeM,
      0,
      pistes.length ? { pistes, centre: [cx, cy], groundScale, pixelM: (2 * halfM) / LOOK.pistes.mapPx } : undefined,
    );
    const stage = withLift(
      createSolidPropStage(pines, () => treeM, false, REALISTIC_PROPS),
      createLiftsStage(lifts.parts, options.liftM, 'realistic'),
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
    const framed = resort.outline.map(([lon, lat]) => {
      const [x, z] = world(lon, lat);
      return [x, heightAt(x, z), z] as const;
    });
    const stations = lifts.stations.map((s) => s.at);
    const all = [...framed, ...stations];
    const meanY = all.reduce((sum, p) => sum + p[1], 0) / all.length;
    const wide: View = { target: [0, meanY, 0], distance: halfM * 2.5, yaw: 0, pitch: options.pitch ?? TUNING.widePitch };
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

    const turn = ((options.turnsPerMinute ?? 0.5) * 2 * Math.PI) / 60;
    const hourAt = () => (REAL.hour >= 0 ? REAL.hour : 11.5) * 3600;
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
