# Core fixtures

What the core makes of each GPX file. The TypeScript core first wrote them; the Rust core
(`core/`) that replaced it makes the same, as WebAssembly in the web app exactly, natively within a
float's last bit. `web/src/core/fixtures.test.ts` checks the web app's WebAssembly against them
byte for byte, and `core/trailrider-core/tests/fixtures.rs` the native build with the tolerances
below:

```sh
cd web && npm test           # fails if the web app's core no longer makes these files
cd core && cargo test        # ...or the native core
cd web && npm run fixtures   # writes them again from the WebAssembly, after a deliberate change
```

`inputs/` holds GPX files made only for the fixtures. `hintertux-przerwy.gpx` is points 500–1299
of `samples/hintertux.gpx` with two holes cut out: points 520–759, a lift ridden with the watch
paused, after which every time is 5 minutes later (queueing), and points 950–1049, a stretch of a
run that was not recorded. Its samples go lift, queue (run), unrecorded lift, run, hidden, run, lift.

## Files

`core/manifest.json` lists the cases: each input file (path in `shared/`) and the sports it is
prepared as. `timeZone` is the clock the dates were made on (see below).

For each input, in `core/<file name without .gpx>/`:

| File | What |
|---|---|
| `gpx.json` | `parseGpx`: `fileName`, `pointCount`, `distanceM`, `durationS`, `descentM`, `activity`; or `{ "error": "GpxError", "message" }` for a file that is not GPX |
| `points.f64` | Every point, in the file's order: `lat, lon, ele, time` as little-endian float64, `NaN` where the file has none. `time` is Unix seconds |
| `prepare-<sport>.json` | `prepare(points, sport)`: the day's `meta` (`DayMeta`) |
| `prepare-<sport>.samples.f32` | Its samples, every `sample_s` seconds: `x, y, km/h, state` as little-endian float32. State 0 is a run, 1 a lift, -1 hidden (a gap) |
| `prepare-<sport>.altitude.f32` | Each sample's height in metres, float32 |

## The clock

The day's `date`, `utc_offset_s` and `start_tod`, and GPX times written without an offset, are
read on a local clock. The core takes its time zone as an input (the web app passes the
browser's); the fixtures are made on `Europe/Warsaw`, and every test passes that.

## Comparing

The web test compares bytes. A native build's math (`sin`, `hypot` from the platform's library)
can differ in the last bits, so the native test compares with a tolerance instead:

- states, `samples`, `sample_s`, `date`, `utc_offset_s`, `start_tod`, `kind`, `one_run`, `activity`,
  `pointCount`, `durationS`, `error`: exactly
- `x`, `y`, altitude: within 1 mm; km/h within 0.01
- `distanceM`, `descentM`, `origin`, points: within a relative 1e-9
