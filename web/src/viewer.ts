// The viewer bundle (liftradar's docs/3d-engine-plan.md, step 2): a liftradar resort in 3D for
// liftradar.eu's 3d.html, built on its own (npm run viewer → dist-viewer/) with the engine and the
// core's WebAssembly, no app around it. Its API is viewer/viewer.d.ts, shipped with it.

import { LOOK } from './animation/look';
import { REAL } from './animation/realistic';
import { createResortViewer, type LiftInfo, type PisteInfo } from './animation/resort';

export type ResortStatus = 'tiles' | 'terrain' | 'ready' | { error: string };

export interface MountOptions {
  /** `<country>/<id>`, as liftradar has it. */
  resort: string;
  /** The site the ski tiles come from: https://liftradar.eu when unset. */
  base?: string;
  onStatus?(status: ResortStatus): void;
  /**
   * Once ready: the resort's name as the tiles have it, how many lifts and pistes are drawn, and whether
   * the villages and roads round it are (from OpenFreeMap: credit OpenFreeMap, © OpenMapTiles, © OpenStreetMap contributors).
   */
  onInfo?(info: { name: string; lifts: number; pistes: number; towns: boolean }): void;
  /**
   * The places' names to write over the canvas, whenever they change as the camera moves: each centred
   * at `x, y` (CSS pixels on the canvas), `major` for a village or bigger (the apps write it larger, in a
   * pale pill). Not told without towns.
   */
  onLabels?(labels: PlaceLabel[]): void;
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

/** A place's name over the land. */
export type PlaceLabel = { name: string; x: number; y: number; major: boolean };

export interface MountedResort {
  /** Glides `by` times closer (below 1 further back), as a map's + and − do. */
  zoom(by: number): void;
  /** Glides round to look north. */
  faceNorth(): void;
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
  REAL.hour = LOOK.resort.hour;
  const view = createResortViewer(canvas, {
    resort: options.resort,
    ...(options.base ? { base: options.base } : {}),
    onStatus: (status) => options.onStatus?.(status),
    onInfo: ({ name, lifts, pistes, towns }) => options.onInfo?.({ name, lifts, pistes, towns }),
    ...(options.onLabels ? { onLabels: (labels: PlaceLabel[]) => options.onLabels?.(labels) } : {}),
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
  return { zoom: (by) => view.zoom(by), faceNorth: () => view.faceNorth(), destroy: () => view.destroy() };
}
