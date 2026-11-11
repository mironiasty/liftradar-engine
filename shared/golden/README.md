# Golden frames

Frames of the sample days as the web engine draws them, the reference for how the day looks (step
3.3 of `docs/core-plan.md`, the formulas in `docs/look-spec.md`). `frames.json` lists them: each
is `web/dev/frame.html` with its query, a frame of the 30 s video at time `t`.

| Frame | What it holds |
|---|---|
| `ski-wide`, `bike-wide` | `t=0`: the wide view the video opens on, the whole day |
| `ski-follow`, `bike-follow` | `t=4`, camera "closest": the planned shot, close on the rider |
| `ski-fantasy`, `bike-fantasy` | `t=4`, camera "mid", on the fantasy map |

```sh
cd web
npm run golden                    # compare (CI does this: the Web workflow)
npm run golden -- --update        # after a deliberate change to the look: write them again
npm run golden -- --only ski-wide # one frame
```

- **The same on every Apple Silicon Mac:** the frames are drawn on Chrome's software GPU
  (SwiftShader), not the machine's own, so an M-series laptop and CI (the Web workflow's `golden`
  job, on `macos-latest`) draw the same pixels, 0 different. On x86 (Linux CI tried) they don't:
  SwiftShader's `sin`, which the fantasy map's paper and hatching hash with, and Chrome's scaling of
  the map tiles, which moves a ride's trees and houses, come out differently, 10 to 36% of the
  pixels. `--gpu native` draws on the real GPU, for a look, but its pixels differ too (about 0.6%).
- **Read from the GPU:** the page hands over the frame's pixels (`Recorder.pixels`), copied out of
  the canvas's texture, rather than a screenshot, as a headless Chrome with no GPU surface draws a
  WebGPU canvas but can't show it.
- **No network:** every tile comes from `shared/fixtures/` (ski tiles in `inputs/ski/`, map and
  height tiles in `inputs/net/`). A frame that needs a tile the fixtures don't have fails and lists
  it, and `npm run golden -- --record` fetches it once.
- **Passing:** at most `maxDiffer` of the pixels may differ by more than `tolerance` (of 255) in a
  channel. A failed frame's picture and a map of where it differs (red) go to `web/shots/golden/`,
  and in CI to the run's `golden-frames` artifact.
- A follow frame steps through every video frame up to `t` (the camera glides into its shot over
  many of them) but draws only the last (`Recorder.advance`), so it is the video's frame at `t`
  exactly and takes seconds. Drawing every frame gives the same pixels, only 10 to 20 times slower.
