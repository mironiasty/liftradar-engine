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

The realistic map's texture over the land (`terrain-look/`: `spec.json` says from which heights and
trees, `look.rgba` is what the core makes) and its detail tile (`detail.json` how to read it,
`detail.rgba`) are held natively to one in every byte.

The engine's fixtures (lifts, motion, props, camera, models) also hold to `shared/look.json`: the
core spreads, builds and colors by its `lift3d`, `skierMesh`, `pines`, `rides.props`, `pistes.widthM`
and `trail`, so a change there is a deliberate change too.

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
| `file.json` | What the library keeps of it (`storage/library.ts`, the core's `library.rs`): `id`, the first 16 bytes of the text's SHA-256 as hex; `outline`, the route's shape for its card; `startedAt`, ms since 1970 or `null`. Compared exactly: the outline is rounded to thousandths |
| `points.f64` | Every point, in the file's order: `lat, lon, ele, time` as little-endian float64, `NaN` where the file has none. `time` is Unix seconds |
| `prepare-<sport>.json` | `prepare(points, sport)`: the day's `meta` (`DayMeta`) |
| `prepare-<sport>.samples.f32` | Its samples, every `sample_s` seconds: `x, y, km/h, state` as little-endian float32. State 0 is a run, 1 a lift, -1 hidden (a gap) |
| `prepare-<sport>.altitude.f32` | Each sample's height in metres, float32 |
| `stats-<sport>.json` | `rideStats(day, timed)`: `maxKmh`, the top speed on a run held for three samples (`null` without timestamps), and `profile`, the height averaged into at most 200 stretches of the day's time |

## The clock

The day's `date`, `utc_offset_s` and `start_tod`, and GPX times written without an offset, are
read on a local clock. The core takes its time zone as an input (the web app passes the
browser's); the fixtures are made on `Europe/Warsaw`, and every test passes that.

## Comparing

The web test compares bytes. A native build's math (`sin`, `hypot` from the platform's library)
can differ in the last bits, so the native test compares with a tolerance instead:

- states, `samples`, `sample_s`, `date`, `utc_offset_s`, `start_tod`, `kind`, `one_run`, `activity`,
  `pointCount`, `durationS`, `error`: exactly
- `x`, `y`, altitude, the stats' profile: within 1 mm; km/h and `maxKmh` within 0.01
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

## Resorts on their own

`inputs/ski/resorts.geojson` is two of the ski tiles' resorts (`at/hintertux`, `pl/kasprowy-wierch`),
cut from liftradar.eu's on 2026-11-16, each over one of the tiles above. `fixtures.test.ts` writes, in
`resorts/<country>-<id>/`, what the core's WebAssembly makes of each seen on its own (`findResort`,
`resortTiles`, `resortView` with look.json's `resort.marginM`); `tests/ski_fixtures.rs` holds the
native build to them.

| File | What |
|---|---|
| `place.json` | The resort found: `id`, `name`, its `outline` as [lon, lat] |
| `tiles.json` | The zoom-10 tiles under the outline, `[x, y]` |
| `view.json` | `land` (origin, unitM, centre, halfM, groundScale, lat, lng), the `outline` in local units, its `lifts` (ResortLift) and `pistes`, and what the map says of each, in the same order (`liftInfo`, `pisteInfo`: name, ref, length…) |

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
| `input.json`, `land.f32` | The cartoon size unit `pxM` the lifts are sized by (`lift3d` of `shared/look.json`, 1.9 m a unit), and the made-up land: the grid's `n`, `x0`, `y0`, `step`, and its heights row by row |
| `lifts.json` | The `stations` (`kind` 0 chair, 1 gondola, 2 T-bar) and each kind's `parts`: pylons, stations and how many chairs |
| `cables.f32` | The cables, as `buildLifts` gives them to the scene: two points a piece, `x, y, z, 0` each |
| `paths.f64` | Every lift's line, sampled, `x, y, z` each, for trees to keep clear of |
| `chairs.f64` | Each frame's chairs: how many, then `x, y, z, yaw, pitch, occupied, kind, stretch` (NaN for none), `variant` (which of its kind's carriers, 0 on a map with three kinds) each |
| `riders.json` | Each frame's replay time, the lift you ride (-1 for none) and how far up it, and where you are on it |

The frames are `lifts.test.ts`'s: replay time across the day, real seconds since the frame before
(0 for a seek), the chairs' sway clock, and whether you ski. The TypeScript wrote them first; the
Rust core (`core/trailrider-core/src/lifts.rs`) placed everything within a few picometres, and its
WebAssembly wrote them again. A chair right at a bullwheel can come out on either side of it, its
yaw a full turn different: `core/trailrider-core/tests/lifts_fixtures.rs` compares yaws so.

## Motion

`web/src/animation/motion.test.ts` writes, in `motion/<case>/`, what the engine's `createMotion()`
(`web/src/animation/motion.ts`) makes of a day over the made-up land of the lifts above, with its
lifts built: a ski day with lifts and highlights, one with a leap, Hintertux as a mountain bike ride
(it climbs: climbs count as lifts), and Kasprowy as a run.

| File | What |
|---|---|
| `input.json`, `land.f32` | The cartoon size unit `pxM` (`cartoonUnit`), and the land, as for the lifts |
| `motion.json` | `viewYaw` (the way down the day), `meanY`, `duration` (replay seconds), `longestRun`, and the runs `packed` as the scene draws them (`offset`, `count`, `start`, `person`) |
| `points.f32` | The runs' samples on the land: `x, y, z, km/h` each, run after run |
| `framed.f64` | The places the wide view fits: `x, y, z` each |
| `parts.json` | Each tick's part of the day: 0 highlight, 1 run, 2 lift, 3 rest |
| `ticks.f64` | Each tick's metres to the next, the hop a stop leaves, where you are (`x, y, z`), how far along the day (0 to 1), and the day's sample |
| `pace.f64` | A 45 second replay: its length in real seconds; each tick's (plus 1 s) real time and replay speed; then the replay time every 0.1 s of real time from -0.5 s |
| `shot-wide.f64`, `shot-tall.f64` | Its planned camera at 16:9 and 9:16, every 1/15 s from -0.2 s: `target x, y, z, yaw, zoom, reach` |
| `figures.f64` | 120 frames: where the camera follows (`x, y, z`, heading `x, z`), then how many figures and each one's `x, y, z, yaw, body, pitch, lean, crouch, r, g, b, day, phase` |

The frames are `motion.test.ts`'s: replay time across the day, real seconds since the frame before,
the replay speed (fast every seventh frame, so poses start afresh), and the beat. The TypeScript
wrote them first; the Rust core (`core/trailrider-core/src/motion.rs`) made the same parts of the
day, runs and points, its pace, camera and figures within a relative 1e-12, and its WebAssembly
wrote them again (`core/trailrider-core/tests/motion_fixtures.rs` holds the native build to them).

## Props

`web/src/animation/props.test.ts` writes, in `props/<case>/`, what stands around a day
(`web/src/animation/props.ts`) over the made-up land of the lifts: pines on Hintertux's and
Kasprowy's snow, clear of the runs, the lifts and the pistes; trees and houses along a ride on a
made-up street map (`street-map.u8`).

| File | What |
|---|---|
| `input.json`, `land.f32` | The cartoon size unit `pxM`, a pixel of the pistes' picture `pixelM` in metres, and the land. The look the props are spread by (`pines`, `rides.props`, the pistes' painted width `pistes.widthM`) is `shared/look.json`'s |
| `on-piste.json` | `pisteTest` over the day's square every 25 m, row by row from the north-west: 1 on a piste |
| `street-map.u8` | A ride's made-up street map, 512 × 512, north up: 0 nothing, 1 forest, 2 town |
| `pines.f64` | What stands, in drawing order: `x, y, z, size, house (1 or 0), shade (-1 for none)` each |

The Rust core (`core/trailrider-core/src/props.rs`) spreads the same, its WebAssembly to the bit
(`core/trailrider-core/tests/props_fixtures.rs` holds the native build to them).

## Camera

`web/src/animation/camera.test.ts` writes, in `camera/<case>/`, what the camera
(`web/src/animation/camera.ts`) makes of Hintertux and of Kasprowy as a run, in motion as above.

| File | What |
|---|---|
| `wide.json` | The wide view before fitting (`target`, `distance`, `yaw`, `pitch`), and its distance fitted to 1400 × 900, 900 × 1600 and 640 × 360 pictures |
| `views.f64` | 150 frames' views, `target x, y, z, distance, yaw, pitch` each, and every 30th frame its view-projection matrix (16 numbers, column-major, at 1400 × 900) after it |

The frames are `camera.test.ts`'s: a planned shot for the first 60, following you for the next 50,
the shot again, with the user's orbit turning and zooming and a jump every 25 frames. The TypeScript
wrote them first; the Rust core (`core/trailrider-core/src/camera.rs`) frames them within a
relative 1e-12, and its WebAssembly wrote them again
(`core/trailrider-core/tests/camera_fixtures.rs` holds the native build to them).

## Models

`web/src/animation/models.test.ts` writes, in `models/`, the solid models the core builds
(`core/trailrider-core/src/models`): every lift, tree, house and building of both worlds, and every
figure with its bones in a few poses. The engine's TypeScript (`liftModel.ts`, `fantasyModel.ts`,
`parts.ts`, `rig.ts` and the figures' `*Mesh.ts`) wrote them first; the Rust core builds the same,
its WebAssembly to the bit, natively with a few floats in a hundred off in their last bit (the
platform's `sin` and `cos`), the poses to the bit. `core/trailrider-core/tests/models_fixtures.rs`
holds the native build to them, the floats within 2e-5 of the larger of 1 and their size, the bone,
palette index, tint and stretch exactly.

A model is triangles, three vertices each, 16 float32 a vertex: position `x, y, z` and 1 if it moves
down with an instance's stretch (a pylon's foot, a T-bar's strap); normal `x, y, z` and the bone it
moves with (0 for a model that moves whole); its color's index in `palette.json`, 0, 0, and 1 where a
figure's own color (its jacket) replaces the palette's; and the way its outline is pushed out (the
normals averaged where corners meet, times the outline's width), then 0. Units are pixels of the
wide view: x to the model's right, y up, z forward.

| File | What |
|---|---|
| `palette.json` | The models' colors in order, `[name, "#rrggbb"]` each, from `shared/look.json` (`colors`, `skierLook`, `sports`, `fantasy`, `lifts`, `models`, then `chair.seat`, `toon.pine`, `toon.pineShade`, `toon.trunk`). A color change there leaves the meshes as they are |
| `meshes.json` | How many vertices each model has, and the `loop` of points the two cables go round |
| `meshes/<name>.f32` | Each model; `cable` and `rope` are the steel and the fantasy cable round `loop` |
| `figures.json` | The `poses` (`crouch`, `lean`, `turn`, `slope`, `phase`), and each figure's `bones`, `height` at a middling pose (scaled model units) and vertex `count` |
| `figures/<name>.f32` | Each figure's mesh, every part in its bone's frame |
| `figures/<name>.poses.f32` | Its bones in each pose, one after another: 16 float32 a bone, column-major |

## Street map

`web/src/animation/streetMap.test.ts` writes, in `street-map/`, what a ride's street map is made of
(`core/trailrider-core/src/street_map.rs`, which `web/src/animation/streetMap.ts` wraps): a made-up
street map in OpenStreetMap's colors that holds every case it handles (a lake with a ferry line
across it, an island, a thin and a thick label on the water, sea off the edge, forest, fields, a
town with roofs, roads, text, and the soft edges a scaled tile leaves), repainted; and the tiles
that make each planned ride's map. The TypeScript (`markWater` and `paintLand` in `terrain.ts`)
wrote them first; the Rust core paints the same bytes natively and as WebAssembly.
`core/trailrider-core/tests/street_map_fixtures.rs` holds the native build to them.

| File | What |
|---|---|
| `map.rgba` | The made-up map, 256 × 256 RGBA pixels, north up, as the platform hands it over |
| `painted.rgba` | It repainted in `shared/look.json`'s `rides.land`, each pixel's distance from land in the alpha (0 is land, up to 255) |
| `props.u8` | What may stand on each pixel: 0 nothing, 1 forest, 2 a house |
| `tiles.json` | For each planned ride (`plan/<case>`): the square (`cx`, `cy`, `half`, the picture's `size`), the tiles' `zoom`, and each tile's `x`, `y` and where it is drawn: `left`, `top`, `size` in the picture's pixels |

## Tiles for the golden frames

`inputs/net/<host>/<path>` holds every other file the golden frames (`shared/golden/`,
`web/tools/golden.mjs`) load from the network, at the path of its URL: OpenStreetMap's map tiles
(`tile.openstreetmap.org`, © OpenStreetMap contributors, CC BY-SA 2.0) under the bike ride, and
Mapzen's Terrarium height tiles (`s3.amazonaws.com/elevation-tiles-prod`, see
<https://github.com/tilezen/joerd/blob/master/docs/attribution.md>) under both days. A `.404` file
marks a URL that answered 404. They were fetched once, on 2026-11-11, with
`npm run golden -- --record`, which fetches only what is missing. OSM's tiles change as the map is
edited, and a ride's trees and houses stand where its map says, so a frame drawn from live tiles
would drift from day to day.
