// A liftradar resort in 3D, with no route: its land, pistes, forest and every lift, the chairs going
// round slowly, in the realistic map with the pistes in their colours, the camera still until you
// take it (or turning slowly round it, as look.json's `resort.turnsPerMinute` or the options say). The core finds the resort and works out its land, lifts and pistes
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
import {
  inside,
  LABEL_ZOOM,
  type LabelLayers,
  type LabelZoom,
  type MapLabel,
  midway,
  PLACES_ONLY,
  placeLabels,
  type ScreenLabel,
  screenLabels,
} from './mapLabels.ts';
import { createLiftsStage, createSolidPropStage, REALISTIC_PROPS, withLift, withMarks } from './meshes.ts';
import { cameraMatrices, createMapOrbit, FOVY, projectToScreen } from './orbit.ts';
import { paintPicked, paintPistes } from './pistes.ts';
import { scatterPines } from './props.ts';
import { REAL, terrainLook } from './realistic.ts';
import { type PickShapes, pickAt } from './resortPick.ts';
import { createDayScene } from './scene.ts';
import { layOutSnowNames, type SnowName, snowNamesShown } from './snowNames.ts';
import type { Mark, Vec3 } from './stage.ts';
import { sunLight, sunPosition } from './sun.ts';
import { loadHeightGrid } from './terrain.ts';
import { PICKED_PX } from './terrainLayer.ts';
import { buildTowns, fetchTowns } from './towns.ts';

export interface ResortViewOptions {
  /** `<country>/<id>`, as liftradar has it. */
  resort: string;
  /** The site the ski tiles are fetched from (their `/ski/v1/`): tiles.liftradar.eu when unset. */
  base?: string;
  /** Metres a model unit, for the lifts (look.json's `lift3d` sizes are in units) and the trees; look.json's `resort` when unset. */
  liftM?: number;
  treeM?: number;
  /** Metres between pylons; the cables follow the ground from one to the next. */
  pylonM?: number;
  /** The chairs at this many times a lift's speed (1: as fast as they really go). */
  idleRate?: number;
  /** Land around the resort's outline, in metres, each side. */
  marginM?: number;
  /**
   * liftradar's details files (`json/<country>/<id>.details.json`, the resort's and its linked area's
   * members'), as text: each lift's stations then have a green ball and roof where it runs, red where it doesn't.
   */
  details?: string[];
  /**
   * The resorts liftradar says are closed (`<country>/<id>`), of the resort and its linked area's members: every
   * lift of theirs is closed whatever its details file says, red and standing still.
   */
  closed?: string[];
  /** Seen from this high, in radians above the ground. */
  pitch?: number;
  /** The camera this many times as far as the whole resort needs: below 1 closer in. */
  zoom?: number;
  /** Looking at this [lon, lat], rather than the resort's middle. */
  target?: [number, number];
  /** Turns of the camera a minute until it's touched; 0 stands still. */
  turnsPerMinute?: number;
  onStatus(status: 'tiles' | 'terrain' | 'ready' | { error: string }): void;
  /** Once ready: what was found, for the page to show; `towns` when OpenFreeMap's villages and roads are drawn (their credit goes with it). */
  /** Once ready: what was found, and `daylight`, the local hours (quarters) between which the sun is over the horizon there today. */
  onInfo?(info: { name: string; lifts: number; pistes: number; halfM: number; towns: boolean; daylight: [number, number] }): void;
  /** Which names are written over the land at first (setLabels changes it): the places' only when unset. */
  labels?: LabelLayers;
  /** The zoom closer than which the lifts' names, and the pistes', are written: mapLabels.ts's LABEL_ZOOM when unset. */
  labelZoom?: LabelZoom;
  /** The camera's zoom when it changes: metres a CSS pixel at its target. */
  onZoom?(metresPerPx: number): void;
  /** The names to write over the canvas (places', and lifts' and pistes' where those are on), when they
   * change (as the camera moves): each centred at its `x, y` (CSS pixels). */
  onLabels?(labels: ScreenLabel[]): void;
  /** A click (not a drag) on a lift or piste, where on the canvas in CSS pixels; null on neither. */
  onPick?(picked: ResortPick | null): void;
  /** While something is picked, where the point of it that was clicked is now on the canvas, when the
   * camera has moved; null while it's off the canvas or behind the camera. */
  onPickMove?(at: { x: number; y: number } | null): void;
  /** The camera's turn when it changes, in radians: 0 looking north, growing as it goes round east. */
  onTurn?(yaw: number): void;
}

/** What the map says of a lift (the core's LiftInfo): its name and number, length and climb in metres, ride time. */
export type LiftInfo = { name?: string; ref?: string; lengthM: number; riseM?: number; durationS?: number };
/** What the map says of a piste (the core's PisteInfo): its name, number, difficulty (and convention), length in metres. */
export type PisteInfo = { name?: string; ref?: string; difficulty?: string; conv?: string; lengthM?: number };
/** A lift (its kind and facts: type, seats, capacity…) or a piste (its colour) that was clicked. */
export type ResortPick = { x: number; y: number } & (
  | { kind: 'lift'; lift: ResortLift; info: LiftInfo }
  | { kind: 'piste'; colour: Piste['colour']; info: PisteInfo }
);

export interface ResortView {
  /** Trees in metres a model unit, without building the scene again. */
  setTreeM(m: number): void;
  /** Glides `by` times closer (below 1 further back), as a map's + and − do. */
  zoom(by: number): void;
  /** Glides round to look north. */
  faceNorth(): void;
  /** What was picked is no longer marked (as a click on nothing does), when its card is closed. */
  unpick(): void;
  /** Which names are written over the land, told to onLabels at the next frame. */
  setLabels(layers: LabelLayers): void;
  /** The sun as at this local hour (11.5: half past eleven) today, from the next frame. */
  setHour(hour: number): void;
  destroy(): void;
}

const GLIDE_S = 0.25; // the + and − and north glide this fast to where they go
// Drawn at the screen's rate while the camera moves. While it stands still only the chairs go round, and
// this many frames a second is smooth enough for them at a fraction of the work (the fans and the battery
// noticed); none at all while the canvas is out of view.
const IDLE_FPS = 20;
const ZOOM_RANGE = [0.02, 4];
// The sun counts as up from this high (radians, 2°): lower, the land is mostly in shadow.
const DAYLIGHT_RAD = (2 * Math.PI) / 180; // ...never closer or further than this many times the first view's distance

/** What the core makes of a resort on its tiles (ski::ResortView): its land, outline, lifts and pistes. */
type ResortViewData = {
  name: string;
  land: { origin: [number, number]; unitM: number; centre: [number, number]; halfM: number; groundScale: number; lat: number; lng: number };
  /** In local units, as the lifts and pistes. */
  outline: [number, number][];
  lifts: ResortLift[];
  pistes: Piste[];
  liftInfo: LiftInfo[];
  pisteInfo: PisteInfo[];
};

async function fetched(url: string): Promise<Response | null> {
  const response = await fetch(url);
  return response.ok ? response : null; // a tile's 404: nothing there
}
const json = async <T>(url: string) => ((await (await fetched(url))?.json()) as T | undefined) ?? null;

/** The core's ski tiles' URLs (on tiles.liftradar.eu), on `site` instead (another host, or liftradar's own locally). */
const TILES = 'https://tiles.liftradar.eu';
const on = (site: string | undefined) => (url: string) =>
  site && url.startsWith(TILES) ? site.replace(/\/$/, '') + url.slice(TILES.length) : url;

/** The resort found in resorts.geojson, and what the core makes of it on the tiles under it, from `site`. */
async function loadResort(
  id: string,
  marginM: number,
  site?: string,
  details: string[] = [],
  closed: string[] = [],
): Promise<ResortViewData> {
  const at = on(site);
  const base = at(core.skiBase());
  const meta = await json<{ build: string; resorts: string; attribution: string }>(at(core.skiMetaUrl()));
  if (!meta) throw new Error('no ski tiles');
  const resorts = await (await fetched(`${base}${meta.resorts}?b=${meta.build}`))?.text();
  const place = resorts && core.findResort(resorts, id);
  if (!place) throw new Error(`no outline for ${id}`);
  const xy = core.resortTiles(place);
  const urls = Array.from({ length: xy.length / 2 }, (_, k) => at(core.skiTileUrl(xy[2 * k]!, xy[2 * k + 1]!, meta.build)));
  const texts = await Promise.all(urls.map(async (url) => (await (await fetched(url))?.text()) ?? ''));
  const tiles = core.mergeSkiTiles(meta.attribution, texts);
  try {
    const view =
      details.length || closed.length ? tiles.resortViewWithStatus(place, marginM, details, closed) : tiles.resortView(place, marginM);
    if (!view) throw new Error(`no outline for ${id}`);
    return JSON.parse(view) as ResortViewData;
  } finally {
    tiles.free();
  }
}

export function createResortViewer(canvas: HTMLCanvasElement, options: ResortViewOptions): ResortView {
  let destroyed = false;
  // The camera's goal while it glides (zoom, faceNorth), till it's there or you take it.
  let glide: { distance: number; yaw: number } | null = null;
  let steer: { zoom(by: number): void; north(): void; unpick(): void } | null = null;
  let frameId = 0;
  let treeM = options.treeM ?? LOOK.resort.treeM;
  let layers = options.labels ?? PLACES_ONLY;
  // The layers changed: the names written again, though the camera hasn't moved.
  let relabel = false;
  const cleanups: (() => void)[] = [];

  const start = async () => {
    if (!navigator.gpu || !(await navigator.gpu.requestAdapter())) throw new Error('webgpu');
    options.onStatus('tiles');
    const R = LOOK.resort;
    const liftM = options.liftM ?? R.liftM;
    const resort = await loadResort(options.resort, options.marginM ?? R.marginM, options.base, options.details, options.closed);
    if (destroyed) return;
    // The towns round it, while the land loads (towns.ts); without them (offline, OpenFreeMap down) it's drawn bare.
    const townTiles = fetchTowns(resort.land).catch(() => null);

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
    const none = new Float32Array(0);
    const lifts = buildLifts(meta, none, none, cx, cy, groundScale, grid, 0, liftM, 1, {
      followGround: true,
      allKinds: true,
      pylonM: options.pylonM ?? R.pylonM,
      idleRate: options.idleRate ?? R.idleRate,
    });
    cleanups.push(lifts.free);
    const fetched = await townTiles;
    if (destroyed) return fetched?.free();
    const towns =
      fetched &&
      buildTowns(
        fetched,
        resort.land,
        grid,
        lifts.stations.map((s) => s.at),
      );
    fetched?.free();
    // The villages and roads in the pistes' picture, in its units, under the pistes.
    const inPicture = ([x, z]: [number, number]): [number, number] => [cx + x / groundScale, cy + z / groundScale];
    const under = towns
      ? {
          villages: towns.villages.map((ring) => ring.map(inPicture)),
          roads: towns.roads.map((r) => ({ widthM: r.widthM, line: r.line.map(inPicture) })),
        }
      : undefined;
    const houses = towns?.houses ?? [];
    // On the snow, the pistes but their tunnels' stretches: the trees grow over those.
    const open = lifts.openPistes ?? pistes;
    const pisteMap = paintPistes(lifts.openPistes ? { ...meta, pistes: open } : meta, cx, cy, half, groundScale, R.pisteMapPx, under);
    const pines = scatterPines(
      grid,
      none,
      [...lifts.paths, ...houses.map((h) => h.foot)],
      groundScale,
      treeM,
      0,
      open.length ? { pistes: open, centre: [cx, cy], groundScale, pixelM: (2 * halfM) / R.pisteMapPx } : undefined,
    );
    const stage = withLift(
      createSolidPropStage([...pines, ...houses], () => treeM, false, REALISTIC_PROPS),
      withMarks(createLiftsStage(lifts.parts, liftM, 'realistic'), [...lifts.marks, ...statusBalls(lifts.stations, liftM)], liftM),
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
    // Seen from the way that shows most of its stations and pistes over the land, up its lifts (the
    // core's best_resort_view), round the middle of what's framed.
    const pitch = options.pitch ?? (R.pitchDeg * Math.PI) / 180;
    const onGround = ([px, py]: [number, number]) => {
      const [x, z] = [(px - cx) * groundScale, (py - cy) * groundScale];
      return [x, heightAt(x, z), z];
    };
    const seen = [
      ...stations.flatMap((p) => [...p]),
      ...pistes.flatMap((p) => (p.line ?? p.areas?.[0] ?? []).filter((_, k) => k % 4 === 0).flatMap(onGround)),
    ];
    const ups = resortLifts.flatMap((l) => [(l.line[1][0] - l.line[0][0]) * groundScale, (l.line[1][1] - l.line[0][1]) * groundScale]);
    const best = core.bestResortView(
      Float64Array.from(all.flatMap((p) => [...p])),
      Float64Array.from(seen),
      Float64Array.from(ups),
      grid.heights,
      Float64Array.of(grid.n, grid.x0, grid.y0, grid.step),
      Float64Array.of(cx, cy),
      groundScale,
      pitch,
      canvas.clientWidth || 1000,
      canvas.clientHeight || 700,
    );
    const wide: View = { target: [best[0]!, best[1]!, best[2]!], distance: best[3]!, yaw: best[4]!, pitch };
    let wideDistance = wide.distance;
    const fitWide = () => {
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      if (w && h) wide.distance = wideDistance = fitDistance(wide, all, w, h);
    };
    cleanups.push(autoResize(canvas, fitWide));
    fitWide();
    const looked = options.target && world(...options.target);
    const target: [number, number, number] = looked ? [looked[0], heightAt(looked[0], looked[1]), looked[1]] : [...wide.target];
    // Handled as a map is (orbit.ts's createMapOrbit, as the phones'): drag moves the land, two fingers pinch,
    // twist and tip it.
    const { cam } = createMapOrbit(
      canvas,
      { ...wide, target, distance: wide.distance * (options.zoom ?? 1) },
      { range: ZOOM_RANGE as [number, number] },
    );
    let touched = false;
    canvas.addEventListener('pointerdown', () => (touched = true), { once: true });

    // Picking: the lifts' lines a little over the ground (between it and the cable), the pistes' on it,
    // every 40 m at most so they follow the land.
    const onLand = ([px, py]: [number, number], up = 0): Vec3 => {
      const [x, z] = [(px - cx) * groundScale, (py - cy) * groundScale];
      return [x, heightAt(x, z) + up, z];
    };
    const along = (points: [number, number][], up = 0) =>
      points.flatMap((p, k): Vec3[] => {
        if (k === 0) return [onLand(p, up)];
        const q = points[k - 1]!;
        const steps = Math.max(1, Math.ceil((Math.hypot(p[0] - q[0], p[1] - q[1]) * groundScale) / 40));
        return Array.from({ length: steps }, (_, i) => {
          const f = (i + 1) / steps;
          return onLand([q[0] + (p[0] - q[0]) * f, q[1] + (p[1] - q[1]) * f], up);
        });
      });
    const liftUp = LOOK.lift3d.cableHeight * liftM * 0.6;
    const shapes: PickShapes = {
      lifts: resortLifts.map((l) => along(l.path?.length ? l.path : l.line, liftUp)),
      pisteLines: pistes.map((p) => (p.line ? along(p.line) : null)),
      pisteAreas: pistes.map((p) => p.areas?.map((ring) => ring.map((q) => onLand(q))) ?? null),
    };
    // The ground under a point on the canvas: along the ray through it from the camera, till the land.
    const groundUnder = (x: number, y: number, w: number, h: number): Vec3 | null => {
      const { eye } = cameraMatrices(cam, w / h);
      const e = [eye.x, eye.y, eye.z] as const;
      const f = cam.target.map((t, i) => t - e[i]!);
      const fl = Math.hypot(...f);
      const ahead = f.map((v) => v / fl);
      const right = [-ahead[2]!, 0, ahead[0]!].map((v, _, r) => v / Math.hypot(r[0]!, r[2]!));
      const up = [
        right[1]! * ahead[2]! - right[2]! * ahead[1]!,
        right[2]! * ahead[0]! - right[0]! * ahead[2]!,
        right[0]! * ahead[1]! - right[1]! * ahead[0]!,
      ];
      const t = Math.tan(FOVY / 2);
      const [nx, ny] = [((2 * x) / w - 1) * t * (w / h), (1 - (2 * y) / h) * t];
      const ray = ahead.map((a, i) => a + right[i]! * nx + up[i]! * ny);
      const step = cam.distance / 400;
      for (let s = step; s < cam.distance * 4; s += step) {
        const p: Vec3 = [e[0] + ray[0]! * s, e[1] + ray[1]! * s, e[2] + ray[2]! * s];
        if (p[1] <= heightAt(p[0], p[2])) return p;
      }
      return null;
    };
    // What was picked, marked in the scene: a lift's cables wider and amber (the pieces the core says are
    // its), a piste in its colour in full (its mask, paintPicked).
    const pickedCables = (k: number) => {
      const kept: number[] = [];
      lifts.cableLifts.forEach((owner, piece) => {
        if (owner === k) for (let i = piece * 8; i < piece * 8 + 8; i++) kept.push(lifts.cables[i]!);
      });
      return Float32Array.from(kept);
    };
    // A piste as a tap picks it (the core's ski::piste_run, as the phones'): the pieces with its name, number
    // and colour (one of no name nor number alone), and the longest way down through them, for its card.
    const runOf = {
      pistes: JSON.stringify(pistes),
      info: JSON.stringify(resort.pisteInfo),
      lines: Float64Array.from(shapes.pisteLines.flatMap((line) => (line ?? []).flat())),
      counts: Uint32Array.from(shapes.pisteLines.map((line) => line?.length ?? 0)),
    };
    const pisteRun = (k: number) =>
      JSON.parse(core.pisteRun(runOf.pistes, runOf.info, runOf.lines, runOf.counts, k)) as { pieces: number[]; downM: number | null };
    const mark = (hit: { kind: 'lift' | 'piste'; index: number } | null, run?: { pieces: number[] }) => {
      scene.setPickedCables(hit?.kind === 'lift' ? pickedCables(hit.index) : null);
      const marked = hit?.kind === 'piste' ? (run ?? pisteRun(hit.index)).pieces.map((j) => pistes[j]!) : null;
      scene.setPickedPiste(marked ? paintPicked(marked, cx, cy, half, groundScale, PICKED_PX) : null);
    };
    // The point of what was picked that was clicked, followed on screen as the camera moves.
    let anchor: Vec3 | null = null;
    let shown = { x: Number.NaN, y: Number.NaN };
    const follow = () => {
      if (!anchor || !options.onPickMove) return;
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      const s = projectToScreen(cameraMatrices(cam, w / h).raw, [...anchor], w, h);
      const on = s && s.x >= 0 && s.y >= 0 && s.x <= w && s.y <= h ? s : null;
      if (on ? Math.abs(on.x - shown.x) < 0.5 && Math.abs(on.y - shown.y) < 0.5 : Number.isNaN(shown.x)) return;
      shown = on ?? { x: Number.NaN, y: Number.NaN };
      options.onPickMove(on);
    };
    let down: { x: number; y: number } | null = null;
    canvas.addEventListener('pointerdown', (e) => {
      down = e.button === 0 ? { x: e.offsetX, y: e.offsetY } : null;
    });
    canvas.addEventListener('pointerup', (e) => {
      if (!down || !options.onPick || Math.hypot(e.offsetX - down.x, e.offsetY - down.y) > 5) return;
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      const { raw } = cameraMatrices(cam, w / h);
      const [x, y] = [e.offsetX, e.offsetY];
      const hit = pickAt(shapes, (p) => projectToScreen(raw, [p[0], p[1], p[2]], w, h), x, y);
      anchor = hit ? (hit.at ?? groundUnder(x, y, w, h)) : null;
      shown = { x, y };
      const run = hit?.kind === 'piste' ? pisteRun(hit.index) : undefined;
      mark(hit, run);
      if (!hit) options.onPick(null);
      else if (hit.kind === 'lift')
        options.onPick({ kind: 'lift', lift: resortLifts[hit.index]!, info: resort.liftInfo[hit.index]!, x, y });
      else {
        // Its length: the longest way down through what's marked, its own when that has no line.
        const info = resort.pisteInfo[hit.index]!;
        const lengthM = run?.downM ?? info.lengthM;
        options.onPick({ kind: 'piste', colour: pistes[hit.index]!.colour, info: { ...info, ...(lengthM ? { lengthM } : {}) }, x, y });
      }
    });
    canvas.addEventListener('wheel', () => (touched = true), { once: true });
    for (const event of ['pointerdown', 'wheel'] as const) canvas.addEventListener(event, () => (glide = null));
    const first = cam.distance;
    steer = {
      zoom(by) {
        touched = true;
        const from = glide ?? cam;
        glide = { yaw: from.yaw, distance: Math.min(first * ZOOM_RANGE[1]!, Math.max(first * ZOOM_RANGE[0]!, from.distance / by)) };
      },
      unpick() {
        anchor = null;
        mark(null);
      },
      north() {
        touched = true;
        // The nearest way round to a whole turn.
        glide = { distance: (glide ?? cam).distance, yaw: Math.round(cam.yaw / (2 * Math.PI)) * 2 * Math.PI };
      },
    };
    let turned = Number.POSITIVE_INFINITY; // the turn last said: none yet, so the first frame says it
    // The day there: the first and last quarter hour with the sun a little over the horizon.
    const up = (hour: number) => sunPosition(meta.date, lat, lng, hour * 3600, meta.utc_offset_s / 3600).elevation > DAYLIGHT_RAD;
    const quarters = Array.from({ length: 24 * 4 + 1 }, (_, k) => k / 4).filter(up);
    const daylight: [number, number] = quarters.length ? [quarters[0]!, quarters[quarters.length - 1]!] : [R.hour, R.hour];
    options.onInfo?.({ name: resort.name, lifts: resortLifts.length, pistes: pistes.length, halfM, towns: Boolean(towns), daylight });
    // The names: the places', each lift's halfway along it (the longer first), each piste's halfway along
    // its line or in the middle of its area; a lift or piste with neither name nor number has none.
    const labels: MapLabel[] = placeLabels(towns?.labels ?? []);
    const snowNames: (SnowName & { label: MapLabel })[] = [];
    resortLifts.forEach((lift, k) => {
      const info = resort.liftInfo[k];
      const name = info?.name || info?.ref;
      const at = midway(shapes.lifts[k]!);
      if (!name || !at) return;
      const label: MapLabel = {
        kind: 'lift',
        name,
        at,
        rank: info.lengthM / 1000,
        reach: 2,
        ...(lift.type ? { liftType: lift.type } : {}),
      };
      labels.push(label);
      snowNames.push({ name, lift: true, line: shapes.lifts[k]!.map((p): [number, number] => [p[0], p[2]]), label });
    });
    pistes.forEach((piste, k) => {
      const info = resort.pisteInfo[k];
      const name = info?.name || info?.ref;
      const ring = shapes.pisteAreas[k]?.[0];
      const middle = ring && inside(ring);
      const at: Vec3 | null = shapes.pisteLines[k]
        ? midway(shapes.pisteLines[k])
        : middle
          ? [middle[0], heightAt(middle[0], middle[1]), middle[1]]
          : null;
      if (!name || !at) return;
      const label: MapLabel = { kind: 'piste', name, at, rank: 0, reach: 1.3, colour: piste.colour };
      labels.push(label);
      const line = shapes.pisteLines[k];
      if (line) snowNames.push({ name, colour: piste.colour, line: line.map((p): [number, number] => [p[0], p[2]]), label });
    });
    // The pistes' and lifts' names written on the snow along them (snowNames.ts).
    const snowText = layOutSnowNames(snowNames);
    scene.setSnowNames(snowText);
    let snow = { ems: [] as number[], fades: [] as number[], kinds: [] as number[] };
    let written = '';
    options.onStatus('ready');

    const turn = ((options.turnsPerMinute ?? R.turnsPerMinute) * 2 * Math.PI) / 60;
    const hourAt = () => (REAL.hour >= 0 ? REAL.hour : R.hour) * 3600;
    let last = performance.now();
    let t = 0;
    let visible = true;
    const watch = new IntersectionObserver(([entry]) => {
      visible = entry?.isIntersecting ?? true;
    });
    watch.observe(canvas);
    cleanups.push(() => watch.disconnect());
    let pose = ''; // the camera and the canvas's size, as last drawn
    let drawnAt = Number.NEGATIVE_INFINITY;
    const frame = (now: number) => {
      if (destroyed) return;
      frameId = requestAnimationFrame(frame);
      const dt = Math.min((now - last) / 1000, 0.1);
      last = now;
      t += dt;
      if (!touched) cam.yaw += turn * dt;
      if (glide) {
        const k = 1 - Math.exp(-dt / GLIDE_S);
        cam.distance += (glide.distance - cam.distance) * k;
        cam.yaw += (glide.yaw - cam.yaw) * k;
        if (Math.abs(glide.distance / cam.distance - 1) < 1e-3 && Math.abs(glide.yaw - cam.yaw) < 1e-3) {
          [cam.distance, cam.yaw, glide] = [glide.distance, glide.yaw, null];
        }
      }
      if (Math.abs(cam.yaw - turned) > 1e-4) {
        turned = cam.yaw;
        options.onTurn?.(((cam.yaw % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI));
      }
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      const at = `${cam.target.join()} ${cam.distance} ${cam.yaw} ${cam.pitch} ${w} ${h}`;
      const moved = at !== pose;
      if (!visible || (!moved && now - drawnAt < 1000 / IDLE_FPS - 2)) return;
      const since = Math.min((now - drawnAt) / 1000, 0.1);
      drawnAt = now;
      pose = at;
      const { viewProj, eye, raw } = cameraMatrices(cam, w / h);
      // The names only move with the camera.
      if ((moved || relabel) && labels.length && options.onLabels) {
        relabel = false;
        const metresPerPx = (cam.distance * 2 * Math.tan(FOVY / 2)) / h;
        options.onZoom?.(metresPerPx);
        const zoom = options.labelZoom ?? LABEL_ZOOM;
        snow = {
          ...(layers.pistes || layers.lifts ? snowNamesShown(metresPerPx) : { ems: [], fades: [] }),
          kinds: [layers.pistes ? 1 : 0, layers.lifts ? 1 : 0],
        };
        // With their names on the snow, the pistes and lifts have no pills.
        const pills = snowText ? labels.filter((l) => l.kind !== 'piste' && l.kind !== 'lift') : labels;
        const shown = screenLabels(pills, layers, raw, [eye.x, eye.y, eye.z], w, h, wideDistance, heightAt, metresPerPx, zoom);
        const key = JSON.stringify(shown);
        if (key !== written) {
          written = key;
          options.onLabels(shown);
        }
      }
      const sun = sunPosition(meta.date, lat, lng, hourAt(), meta.utc_offset_s / 3600);
      stage.clear();
      lifts.placeChairs(stage, t, 0, t, true, since);
      follow();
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
        snow,
      );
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
    zoom: (by) => steer?.zoom(by),
    faceNorth: () => steer?.north(),
    unpick: () => steer?.unpick(),
    setLabels(next) {
      layers = next;
      relabel = true;
    },
    setHour(hour) {
      REAL.hour = hour;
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

/** A station's status ball (the core's scene.rs STATUS_BALL_*): its foot over the station's, its radius, metres, and
 * how many CSS pixels across it is at least, from afar (models.wgsl). */
const STATUS_BALL_RISE_M = 16;
const STATUS_BALL_M = 2.4;
const STATUS_BALL_PX = 9;
/** Metres a pixel at the ball closer than which it shrinks away, gone at 4/5 of that, where the roofs show the status. */
const STATUS_BALL_FROM = 5;

/** Over each station whose lift's status is known, a ball in it (models.wgsl's stationPaint), `unit` metres a model unit. */
function statusBalls(stations: { at: Vec3; status?: number }[], unit: number): Mark[] {
  return stations
    .filter((s) => s.status)
    .map(({ at, status }) => ({
      at: [at[0], at[1] + STATUS_BALL_RISE_M, at[2]] as Vec3,
      yaw: 0,
      pitch: STATUS_BALL_FROM,
      model: 'statusBall',
      stretch: STATUS_BALL_PX,
      size: STATUS_BALL_M / unit,
      status: 10 + (status ?? 0),
    }));
}
