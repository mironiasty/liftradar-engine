// One frozen frame of a sample day (dev/frame.html), a developer page, not the app: for comparing
// the look before and after a change, and the golden frames (tools/golden.mjs, shared/golden/).
//   npm run shot -- "dev/frame.html?a=ski&f=hintertux&map=fantasy&t=12" shots/frame.png --size 1000x700
// ?a= sport (ski, board, bike, run), ?f= hintertux (else kasprowy-zjazd), ?map= cartoon or fantasy,
// ?cam= far (the planned shots), mid, close or closest, as the app's camera setting, ?t= seconds
// into a 30 s replay: the frame of the video at that time. A ski day is recognised as the app does (lifts, pistes), from
// liftradar.eu. The title says "shot ready" once it is drawn.
import type { Activity, MapStyle } from '@animation';
import { createRecorder } from '@animation';
import hintertux from '../../../shared/samples/hintertux.gpx?raw';
import kasprowy from '../../../shared/samples/kasprowy-zjazd.gpx?raw';
import { REAL } from '../animation/realistic';
import { parseGpx } from '../core/gpx';
import { type Camera, cameraOf } from '../core/model';
import { prepare } from '../core/prepare';
import { recognise } from '../core/ski';

const q = new URLSearchParams(location.search);
const activity = (q.get('a') ?? 'bike') as Activity;
const map = (q.get('map') ?? 'cartoon') as MapStyle;
const camera = (q.get('cam') ?? 'far') as Camera;
for (const [key, value] of q) if (key.startsWith('r.') && key.slice(2) in REAL) REAL[key.slice(2) as keyof typeof REAL] = Number(value);
const text = q.get('f') === 'hintertux' ? hintertux : kasprowy;
let day = prepare(parseGpx(text, 'x.gpx').points, activity);
if (activity === 'ski' || activity === 'board') day = (await recognise(day)).day;
const canvas = document.createElement('canvas');
document.body.append(canvas);
let ready!: () => void;
const loaded = new Promise<void>((r) => (ready = r));
const rec = createRecorder(canvas, day, {
  activity,
  map,
  pace: { kind: 'fixed', seconds: 30 },
  shot: cameraOf(camera).shot,
  width: 1000,
  height: 700,
  keepPixels: true,
  onStatus: (s) => {
    if (s === 'ready') ready();
    else if (typeof s !== 'string') document.title = `failed ${s.error} ${s.detail ?? ''}`;
  },
} as Parameters<typeof createRecorder>[2]);
await loaded;
// Every frame up to `t`, as the video is made (preview/video.ts), only the last one drawn: the
// replay moves on by each frame's step, and the camera glides into its shots over many of them.
const FPS = 30;
const frames = Math.round(Number(q.get('t') ?? 1.5) * FPS);
for (let i = 0; i < frames; i++) rec.advance(i / FPS);
rec.draw(frames / FPS);
// The frame's pixels, read back from the GPU, on a plain canvas that stands in for it: a headless
// Chrome with no GPU surface draws a GPU canvas but can't show it or hand it to a 2D one.
// tools/golden.mjs reads the frame from here, not from a screenshot.
const still = document.createElement('canvas');
[still.width, still.height] = [canvas.width, canvas.height];
still.id = 'frame';
still.getContext('2d')!.putImageData(await rec.pixels(), 0, 0);
canvas.replaceWith(still);
document.title = 'shot ready';
