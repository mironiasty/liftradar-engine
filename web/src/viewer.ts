// The viewer bundle (liftradar's docs/3d-engine-plan.md, step 2): a liftradar resort in 3D for
// liftradar.eu's 3d.html, built on its own (npm run viewer → dist-viewer/) with the engine and the
// core's WebAssembly, no app around it. Its API is viewer/viewer.d.ts, shipped with it.

import { LOOK } from './animation/look';
import type { LabelLayers, ScreenLabel } from './animation/mapLabels';
import { REAL } from './animation/realistic';
import { createResortViewer, type LiftInfo, type PisteInfo } from './animation/resort';

export type ResortStatus = 'tiles' | 'terrain' | 'ready' | { error: string };

export interface MountOptions {
  /** `<country>/<id>`, as liftradar has it. */
  resort: string;
  /** The site the ski tiles come from: https://tiles.liftradar.eu when unset. */
  base?: string;
  /**
   * liftradar's details files (`json/<country>/<id>.details.json`: the resort's and its linked area's
   * members'), as text: a ball over each of a running lift's stations is green, a closed one's red, and one's in
   * preparation green pulsing paler, its chairs edging back and forth as on a trial run. Unset: no balls.
   */
  details?: string[];
  /**
   * The resorts liftradar says are closed (`<country>/<id>`, its index's `status`), of the resort and its linked
   * area's members: every lift of theirs is closed whatever its details file says, its balls red and its chairs
   * standing still, as in the apps. Unset: each lift as its details file says.
   */
  closed?: string[];
  onStatus?(status: ResortStatus): void;
  /**
   * Once ready: the resort's name as the tiles have it, how many lifts and pistes are drawn, whether
   * the villages and roads round it are (from OpenFreeMap: credit OpenFreeMap, © OpenMapTiles, © OpenStreetMap contributors),
   * and `daylight`: the local hours (in quarters) between which the sun is over the horizon there today, for setHour.
   */
  onInfo?(info: { name: string; lifts: number; pistes: number; towns: boolean; daylight: [number, number] }): void;
  /** The sun as at this local hour today (11.5: half past eleven); the look's, 11.5, when unset. setHour changes it. */
  hour?: number;
  /**
   * Which names are written over the land at first (setLabels changes it): the places' only when unset.
   * A layer that's on shows by the zoom, as a map's names do: the places' always, every lift's from
   * closer, every piste's from closer still.
   */
  labels?: LabelLayers;
  /**
   * The names to write over the canvas, whenever they change as the camera moves or the layers change:
   * each centred at `x, y` (CSS pixels on the canvas). Places' (`major` for a village or bigger: the apps
   * write it larger, in a pale pill; none without towns), and lifts' and pistes' where those are on.
   */
  onLabels?(labels: MapLabel[]): void;
  /** A click (not a drag) on a lift or piste, null on neither. */
  onPick?(picked: Picked | null): void;
  /** While something is picked, where its clicked point now is on the canvas, as the camera moves; null while off it. */
  onPickMove?(at: { x: number; y: number } | null): void;
  /** The camera's turn when it changes, in radians: 0 looking north, growing as it goes round east. */
  onTurn?(yaw: number): void;
}

/**
 * What was clicked, where on the canvas (CSS pixels): a lift, with OpenSkiData's `type`, its seats
 * and capacity (people an hour) when the map has them, and its LiftInfo; or a piste, with its
 * colour on the signs and its PisteInfo.
 */
export type Picked = { x: number; y: number } & (
  | ({ kind: 'lift'; type?: string; seats?: number; capacity?: number; tunnel?: boolean } & LiftInfo)
  | ({ kind: 'piste'; colour: string } & PisteInfo)
);

export type { LabelLayers };

/** A name over the land: a place's, a lift's or a piste's (mapLabels.ts's ScreenLabel). */
export type MapLabel = ScreenLabel;

/** A place's name over the land (a MapLabel of kind `place`; the name before lifts and pistes had theirs). */
export type PlaceLabel = MapLabel;

export interface MountedResort {
  /** Glides `by` times closer (below 1 further back), as a map's + and − do. */
  zoom(by: number): void;
  /** Glides round to look north. */
  faceNorth(): void;
  /**
   * What was picked is no longer marked (as a click on nothing does): call it when its card is closed. A
   * picked lift's cables are drawn wider and amber, a picked piste (all its pieces) in its colour in full.
   */
  unpick(): void;
  /** Which names are written over the land: onLabels is told the new ones at the next frame. */
  setLabels(layers: LabelLayers): void;
  /** The sun as at this local hour today (11.5: half past eleven), from the next frame: shadows and light move with it. */
  setHour(hour: number): void;
  destroy(): void;
}

/** Whether this browser can draw it: WebGPU, with an adapter. Without it the page shows something else. */
export async function supported(): Promise<boolean> {
  try {
    return Boolean(navigator.gpu && (await navigator.gpu.requestAdapter()));
  } catch {
    return false;
  }
}

/** The resort drawn on `canvas`, sized as the canvas is laid out, the camera still until moved. */
export function mountResort(canvas: HTMLCanvasElement, options: MountOptions): MountedResort {
  REAL.pisteFill = LOOK.resort.pisteFill;
  REAL.hour = options.hour ?? LOOK.resort.hour;
  const view = createResortViewer(canvas, {
    resort: options.resort,
    ...(options.base ? { base: options.base } : {}),
    ...(options.details ? { details: options.details } : {}),
    ...(options.closed ? { closed: options.closed } : {}),
    onStatus: (status) => options.onStatus?.(status),
    onInfo: ({ name, lifts, pistes, towns, daylight }) => options.onInfo?.({ name, lifts, pistes, towns, daylight }),
    ...(options.labels ? { labels: options.labels } : {}),
    ...(options.onLabels ? { onLabels: (labels: MapLabel[]) => options.onLabels?.(labels) } : {}),
    onPickMove: (at) => options.onPickMove?.(at),
    onTurn: (yaw) => options.onTurn?.(yaw),
    onPick: (picked) => {
      if (!options.onPick) return;
      if (!picked) return options.onPick(null);
      const { x, y } = picked;
      if (picked.kind === 'piste') return options.onPick({ kind: 'piste', colour: picked.colour, ...picked.info, x, y });
      const { type, seats, capacity, tunnel } = picked.lift;
      options.onPick({ kind: 'lift', type, seats, capacity, tunnel, ...picked.info, x, y });
    },
  });
  return {
    zoom: (by) => view.zoom(by),
    faceNorth: () => view.faceNorth(),
    unpick: () => view.unpick(),
    setLabels: (layers) => view.setLabels(layers),
    setHour: (hour) => view.setHour(hour),
    destroy: () => view.destroy(),
  };
}
