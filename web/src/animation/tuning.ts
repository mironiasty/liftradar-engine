// The numbers the engine draws by that are the Rust core's, not the look's (that is
// shared/look.json): the cameras' pitch, the hold at a replay's end, the figures' beat, and the
// cartoon size unit. How lifts are told apart, how the camera follows and frames the rider, how the
// rider is posed and how a set-length replay is paced and shot are all in the core
// (core/trailrider-core/src), run as WebAssembly.

import * as core from '../core/wasm/core.js';

export const TUNING = JSON.parse(core.tuning()) as {
  /** The wide view's pitch, ~31 degrees: steep enough to see the runs, low enough to feel the slopes. */
  widePitch: number;
  /** The follow camera's, higher, so the slope behind you doesn't get in the way. */
  followPitch: number;
  /** The hold on the finished picture of a replay at a set speed, in real seconds. */
  holdS: number;
  /** The figures' beat, in radians a real second: about 90 turns of a crank, or 86 strides, a minute. */
  cycleRate: number;
};

/**
 * A cartoon size unit in metres, for a day whose land is `halfM` either side of its centre: cartoon
 * sizes are pixels of the wide view (look.json's `wideViewPx`), so figures look the same on any
 * route. `figureScale` overrides look.json's.
 */
export const cartoonUnit = (halfM: number, figureScale?: number) => core.cartoonUnit(halfM, figureScale);
