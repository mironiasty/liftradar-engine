// Where the camera is: the wide view pulled back until the whole day fits the picture, and each
// frame's view, gliding into a set-length replay's planned shot, or following you round. The user's
// own turn and zoom (the orbit) come on top. Working it out is the Rust core's
// (core/trailrider-core/src/camera.rs), run as WebAssembly; the engine turns the view into its matrices.

import * as core from '../core/wasm/core.js';

type Vec3 = [number, number, number];
/** A place in the scene, as the scene keeps it. */
type Place = readonly [number, number, number];

/** A camera orbiting `target` at `distance`, `yaw` around y and `pitch` above the ground. */
export type View = { target: Vec3; distance: number; yaw: number; pitch: number };

/** Where a planned camera is at a moment (motion.ts's Shot). */
export type ShotAt = { target: Vec3; yaw: number; zoom: number; reach: number };

const flat = (v: View) => Float64Array.of(...v.target, v.distance, v.yaw, v.pitch);
const view = (v: Float64Array): View => ({ target: [v[0]!, v[1]!, v[2]!], distance: v[3]!, yaw: v[4]!, pitch: v[5]! });

/** The view-projection matrix of a view, column-major, for a picture `aspect` wide to high. */
export const viewProjection = (v: View, aspect: number) => Array.from(core.viewProjection(flat(v), aspect));

/** How far back the wide view must be for every place in `framed` to fit a `w` by `h` picture. Starts from `wide`'s distance. */
export const fitDistance = (wide: View, framed: readonly Place[], w: number, h: number) =>
  core.fitDistance(flat(wide), Float64Array.from(framed.flatMap((p) => [...p])), w, h);

/**
 * The camera from frame to frame: how far it has glided into a planned shot, and where it follows
 * you. Call it once a frame, in the order the frames come. Free it when the scene goes.
 */
export function createRig() {
  const rig = new core.CameraRig();
  return {
    /**
     * A set-length replay's view `clip` real seconds into its `total`, `dt` after the last frame:
     * the planned `shot`, out from and back to the `wide` view at the ends, glided into when you
     * switch to it. `cam` is the user's orbit: its turn and pitch, and its distance as the nearest.
     */
    planned: (cam: View, wide: View, shot: ShotAt, clip: number, total: number, dt: number) =>
      view(rig.planned(flat(cam), flat(wide), Float64Array.of(...shot.target, shot.yaw, shot.zoom, shot.reach), clip, total, dt)),
    /** Following you round, `at` heading `heading` (x, z), `dt` after the last frame; `cam` is the user's orbit. */
    follow: (cam: View, at: Place, heading: readonly [number, number], dt: number) =>
      view(rig.follow(flat(cam), Float64Array.from(at), heading[0], heading[1], dt)),
    free: () => rig.free(),
  };
}
