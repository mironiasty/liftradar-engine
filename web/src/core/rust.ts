// What the wrappers of the Rust core (gpx.ts, prepare.ts) share. The module itself is built from
// core/trailrider-wasm into ./wasm by `npm run wasm`, which dev, build and test run first.

/** The browser's zone, which the core reads dates and times of day on. */
export const timeZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/**
 * The core throws a plain Error for a file it can't use: that becomes `kind`, with its message. A
 * crash inside the core (a RuntimeError) is a bug, and goes on as it is.
 */
export function rethrow(error: unknown, kind: new (message: string) => Error): never {
  if (error instanceof Error && !(error instanceof WebAssembly.RuntimeError)) throw new kind(error.message);
  throw error;
}
