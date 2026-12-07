# LiftRadar engine

The 3D engine that TrailRider and LiftRadar share: the Rust core, the renderers for iPhone (Metal), Android
(OpenGL ES) and the web (WebGPU), and the resort viewer for liftradar.eu. The apps take it from this repo's
[releases](#releases), so they don't build Rust; for work on the engine and an app together, an app can build
against a checkout of this repo instead ([below](#building-an-app-against-a-checkout)).

| Folder    | What                                                                                                                      |
| --------- | ------------------------------------------------------------------------------------------------------------------------- |
| `core/`    | The core in Rust: GPX files, the day's plan, lifts, pistes, terrain, models, camera (`trailrider-core`), its bindings for the web (`trailrider-wasm`) and the phones (`trailrider-ffi`, UniFFI), the shader generator (`trailrider-shaders`) |
| `apple/`   | The iPhone engine: Metal renderer, shaders, look constants, tile fetching (`Sources/`), the core's build (`core.sh`) and the XcodeGen template (`engine.yml`, `engine-release.yml`) |
| `android/` | The Android engine, an Android library (`eu.liftradar:engine`): OpenGL ES renderer, shaders, look constants, tile fetching, the core built by cargo-ndk |
| `web/`     | The web engine (`@liftradar/engine`): the animation (`src/animation`), the core's wrappers (`src/core`), the viewer (`src/viewer.ts`), dev pages (`dev/`) |
| `shared/`  | What all three read: `look.json` (colours and proportions), `shaders/` (WGSL, the source of every engine's shaders), the core's fixtures, the golden frames, sample GPX files |
| `docs/`    | The engine's plans (in Polish): the core, the look, the shared shaders, the realistic map, the lift models, ski data |

## Core

```sh
cd core
cargo test       # its own tests, and the same results as shared/fixtures
cargo lint       # clippy on everything, every warning an error (.cargo/config.toml)
cargo fmt        # 140 columns
cargo run -q -p trailrider-shaders   # the engines' shaders from shared/shaders, after changing them
```

`rust-toolchain.toml` pins Rust and its targets (WebAssembly, iOS and its simulator, Android).
`shared/fixtures/` is what the core makes of each GPX file (see its README): the web engine's WebAssembly has to
make exactly that, the native build the same within a float's last bit.

After changing `shared/look.json`, `node tools/look.mjs` writes the iPhone and Android look constants and
`shared/shaders/look.wgsl`.

## Web

```sh
cd web
npm install
npm test          # builds the core as WebAssembly first (npm run wasm: wasm-bindgen-cli at Cargo.lock's version)
npm run dev       # the dev pages: dev/resort.html, dev/realistic.html, dev/frame.html, dev/bench.html…
npx tsc --noEmit && npx biome check .
npm run golden    # renders the golden frames (dev/frame.html) and compares them with shared/golden
npm run viewer    # the resort viewer for liftradar.eu, as viewer.tar.gz
```

## Releases

`tools/release.sh <version>` builds everything on a Mac and publishes the release `v<version>` here, for a commit
on `main` with nothing changed (`--dry-run` builds into `dist/` and uploads nothing):

| File                                       | For                                                                         |
| ------------------------------------------ | --------------------------------------------------------------------------- |
| `engine-apple-<version>.zip`               | the iPhone apps: `engine.yml`, `Sources/`, the core's Swift bindings and its static library for iPhones and the simulator (arm64) |
| `engine-<version>.aar`, `.pom`, `.module`  | the Android apps: `eu.liftradar:engine:<version>`, the core's libraries (arm64-v8a, x86_64) and Kotlin bindings inside |
| `engine-<version>-host-macos-arm64.dylib`  | the Android apps' unit tests on a Mac (the core through JNA)                 |
| `liftradar-engine-web-<version>.tgz`       | the web apps: `@liftradar/engine` as TypeScript, with the core's WebAssembly |
| `viewer-<version>.tar.gz`                  | liftradar.eu's 3D view                                                      |
| `SHA256SUMS`                               |                                                                             |

The versions follow semver: a change an app has to follow (an API, a file the app reads) raises the major (the
minor while it's 0.x).

### Taking a release

**iPhone** (XcodeGen): download and unpack `engine-apple-<version>.zip` (a script in the app pins the version and
its SHA-256), include its `engine.yml` in `project.yml`, give the app's target the `Engine` template and set
`ENGINE_DIR` to the unpacked folder and `SWIFT_INCLUDE_PATHS` to `$(ENGINE_DIR)/build/core/include`. The engine's
Swift compiles into the app's module, as before; only the core comes built.

**Android**: GitHub's release downloads as an Ivy repository, in `settings.gradle.kts`:

```kotlin
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        ivy {
            name = "liftradar-engine"
            url = uri("https://github.com/mironiasty/liftradar-engine/releases/download")
            patternLayout { artifact("v[revision]/[artifact]-[revision](-[classifier]).[ext]") }
            metadataSources { gradleMetadata() }
            content { includeModule("eu.liftradar", "engine") }
        }
    }
}
```

and `implementation("eu.liftradar:engine:<version>")` in the app. The `.module` file brings Compose and JNA along.

**Web**: `npm install https://github.com/mironiasty/liftradar-engine/releases/download/v<version>/liftradar-engine-web-<version>.tgz`.
The package is TypeScript, built by the app's Vite with `unplugin-typegpu` and `vite-plugin-wasm`; `@liftradar/engine`
is the player (typed by `src/animation-api.d.ts`), and `@liftradar/engine/animation/*`, `/core/*`, `/core/ski`,
`/viewer`, `/wasm` and `/look.json` the parts an app reaches for itself.

### Building an app against a checkout

With this repo beside the app's (`../liftradar-engine`):

- **iPhone**: point the app's `project.yml` at `../liftradar-engine/apple/engine.yml` and `ENGINE_DIR` at
  `../liftradar-engine/apple`; the `Core` target builds the core with `core.sh` before the app.
- **Android**: `includeBuild("../liftradar-engine/android")` in `settings.gradle.kts`, and Gradle puts the
  checkout in place of `eu.liftradar:engine`; it builds the core with cargo-ndk.
- **Web**: `npm install ../liftradar-engine/web` (after `npm run wasm` there).
