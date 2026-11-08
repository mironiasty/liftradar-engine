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

## Ski days

`inputs/ski/` is liftradar.eu's ski tiles under the samples' ski days, as fetched on 2026-11-08
(build `58beeebd94f5`), at the paths the app asks for: `meta.json` and `10/<x>/<y>.json`. They are
OpenSkiData's, © OpenStreetMap contributors (ODbL); see `meta.json` for the full attribution.

`web/src/core/ski/fixtures.test.ts` serves them in place of liftradar.eu (a 404 for anything else)
and writes, in `ski/<file name without .gpx>/`, what `recognise()` makes of each day prepared as
skiing. The TypeScript wrote them first; the Rust core made the same rides, lifts, resort, stretches
and samples, its pistes' points and metres off by at most a few nanometres (another library's
`tan` and `log`), and its WebAssembly wrote them again. `core/trailrider-core/tests/ski_fixtures.rs`
holds the native build to them with the tolerances above.

| File | What |
|---|---|
| `tiles.json` | `tilesFor`: the zoom-10 tiles under the day, `[x, y]` |
| `requests.json` | Every URL asked for, in order: what the platform fetches for the core |
| `merged.json` | The tiles' lifts, areas and runs merged, each once, in order, by OSM id (or name): rides and stretches point into these lists by index |
| `recognised.json` | `rides` (`from`, `to`, `lift` index), `resort`, `attribution`, the day's `lifts` (`meta.lifts`) and its `descents` (stretches with a `run` index, metres by colour) |
| `pistes.json` | `meta.pistes`: the pistes painted on the snow, in the samples' units |
| `samples.f32` | The day's samples after recognition, as in `core/` (rides stretched over their lift's flat ends) |
| `stretch-at.i32` | `descents.stretchAt`: each sample's stretch, -1 off any descent, little-endian int32 |

## Day plans

`web/src/animation/fixtures.test.ts` writes, in `plan/<file name>-<sport>/`, what the engine's
`planDay()` (`web/src/animation/plan.ts`) makes of each day, prepared and, for skiing, recognised
on the ski tiles above, as the app hands it to the engine; and where the sun stands that day.
`inputs/hintertux-skok.gpx` is `samples/hintertux.gpx` without points 2300–2599: a gap of 1.6 km
in the middle of the day, too long to glide over. The TypeScript wrote them first; the Rust core
(`core/trailrider-core/src/plan.rs`) made the same samples and track to the bit, its sun and a few
other numbers off in the last bit, and its WebAssembly wrote them again.
`core/trailrider-core/tests/plan_fixtures.rs` holds the native build to them.

| File | What |
|---|---|
| `plan.json` | `null` for a day with no run to show; else the `runs` shown (`offset`, `count`, `start_tod`), `centre` and `lngLat` of the route, `groundScale`, `halfM` (half the side of the land around it), `dayStart` (local seconds), and the track's `ticks`, `leaps` and `stops` (replay seconds) |
| `samples.f32` | The samples the engine draws: the day's, with the recording gaps inside runs bridged |
| `track-x.f64`, `track-y.f64` | Where you are at every tick (`sample_s`) from `dayStart`, smoothed, in the samples' units |
| `sun.json` | `[elevation, azimuth]` in degrees every 15 minutes of the day's local clock, at `lngLat` |

## Heights

`web/src/animation/heights.test.ts` writes, in `heights/`, what `HeightGridBuilder`
(`web/src/animation/heights.ts`) makes of made-up Terrarium tiles that hold every case it handles:
a square across the seams of the elevation data at 20°E and 49°N, pixels kilometres deep, and an
empty tile whose tile above is empty too, so its heights come from two zooms up. Real tiles are
PNGs the platform decodes; the builder only ever sees their pixels. The TypeScript wrote them; the
Rust core (`core/trailrider-core/src/heights.rs`) makes the same, its WebAssembly to the bit
(`core/trailrider-core/tests/heights_fixtures.rs` holds the native build to them).

| File | What |
|---|---|
| `tiles/<z>-<x>-<y>.rgba` | Each tile handed to the builder: 256 × 256 RGBA pixels |
| `grid.json` | The square asked for (`origin`, `unit_m`, `cx`, `cy`, `half`, `n`, `zoom`), the `rounds` of tiles it asked for in order, and the grid's `x0`, `y0`, `step` |
| `heights.f32` | The grid, `n` × `n` heights in metres, row by row |
| `height-at.json` | `[x, y, heightAt(x, y)]` across the grid and off its edges |
| `raised.f32` | The grid with its flat land raised, at most 2.5 times (`raiseFlatLand`) |
| `sizes.json` | `terrainSize` for some planned days, and for longer rides |

## Lifts

`web/src/animation/lifts.test.ts` writes, in `lifts/<case>/`, what the engine's `buildLifts()`
(`web/src/animation/lifts.ts`) makes of a ski day over made-up land, and where its chairs and the
rider are through a fixed run of 80 frames. `hintertux` has its lifts recognised on the ski tiles
above; `hintertux-unmatched` is the same day with none, so its lifts are drawn from its rides alone
(joined when they ride one lift, with a middle station); `hintertux-przerwy` has a lift ridden
unrecorded.

| File | What |
|---|---|
| `input.json`, `land.f32` | The lifts' sizes in metres, and the made-up land: the grid's `n`, `x0`, `y0`, `step`, and its heights row by row |
| `lifts.json` | The `stations` (`kind` 0 chair, 1 gondola, 2 T-bar) and each kind's `parts`: pylons, stations and how many chairs |
| `cables.f32` | The cables, as `buildLifts` gives them to the scene: two points a piece, `x, y, z, 0` each |
| `paths.f64` | Every lift's line, sampled, `x, y, z` each, for trees to keep clear of |
| `chairs.f64` | Each frame's chairs: how many, then `x, y, z, yaw, pitch, occupied, kind, stretch` (NaN for none) each |
| `riders.json` | Each frame's replay time, the lift you ride (-1 for none) and how far up it, and where you are on it |

The frames are `lifts.test.ts`'s: replay time across the day, real seconds since the frame before
(0 for a seek), the chairs' sway clock, and whether you ski. The TypeScript wrote them first; the
Rust core (`core/trailrider-core/src/lifts.rs`) placed everything within a few picometres, and its
WebAssembly wrote them again. A chair right at a bullwheel can come out on either side of it, its
yaw a full turn different: `core/trailrider-core/tests/lifts_fixtures.rs` compares yaws so.
