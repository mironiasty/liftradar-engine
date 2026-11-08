// The flat-vs-solid props benchmark (dev/bench.html), a developer page, not the app. It renders the
// same frames as a video export through the engine's recorder and times each one until the GPU is done.

import type { Activity, PropLook } from '@animation';
import { createRecorder } from '@animation';
import sample from '../../../shared/samples/kasprowy-zjazd.gpx?raw';
import { parseGpx } from '../core/gpx';
import { prepare } from '../core/prepare';

const WIDTH = 1920,
  HEIGHT = 1080,
  FPS = 30,
  SECONDS = 30,
  WARMUP = 30;
/** Frames pictured for the side-by-side: the opening wide view, and the rider up close. */
const SHOTS = [
  { frame: 45, name: 'wide view' },
  { frame: 450, name: 'close up' },
];
const CASES: { name: string; activity: Activity }[] = [
  { name: 'Ski day (snowy pines, lift)', activity: 'ski' },
  { name: 'Bike ride (forest and town props)', activity: 'bike' },
];

type Result = { case: string; props: PropLook; run: number; median: number; p95: number; worst: number; mean: number };

const status = (text: string) => {
  document.getElementById('status')!.textContent = text;
};
const results: Result[] = [];
(window as unknown as { bench: Result[] }).bench = results;

async function run(activity: Activity, props: PropLook, shots: boolean, label: string) {
  const track = parseGpx(sample, 'kasprowy-zjazd.gpx');
  const canvas = document.createElement('canvas');
  let ready!: () => void, failed!: (e: Error) => void;
  const loaded = new Promise<void>((resolve, reject) => {
    ready = resolve;
    failed = reject;
  });
  const recorder = createRecorder(canvas, prepare(track.points, activity), {
    activity,
    props,
    pace: { kind: 'fixed', seconds: SECONDS },
    width: WIDTH,
    height: HEIGHT,
    onStatus: (s) => {
      if (s === 'ready') ready();
      else if (typeof s !== 'string') failed(new Error(`${s.error} ${s.detail ?? ''}`));
    },
  });
  try {
    await loaded;
    const times: number[] = [];
    for (let i = 0; i < SECONDS * FPS; i++) {
      const start = performance.now();
      recorder.draw(i / FPS);
      const shot = shots && SHOTS.find((s) => s.frame === i);
      if (shot) picture(canvas, `${label} · ${props} · ${shot.name}`, shot.frame);
      await recorder.settled();
      times.push(performance.now() - start);
      if (i % 60 === 0) status(`${label}, ${props}: frame ${i} of ${SECONDS * FPS}`);
    }
    return times.slice(WARMUP);
  } finally {
    recorder.destroy();
  }
}

/** A copy of the canvas, taken right after the frame is drawn, before the browser lets it go. */
function picture(source: HTMLCanvasElement, caption: string, order: number) {
  const figure = document.createElement('figure');
  const copy = document.createElement('canvas');
  [copy.width, copy.height] = [960, 540];
  copy.getContext('2d')!.drawImage(source, 0, 0, copy.width, copy.height);
  const text = document.createElement('figcaption');
  text.textContent = caption;
  figure.append(text, copy);
  figure.style.order = String(order);
  document.getElementById('shots')!.append(figure);
}

const quantile = (sorted: number[], q: number) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))]!;

function report(result: Result) {
  results.push(result);
  const row = document.createElement('tr');
  const cells = [
    result.case,
    result.props,
    String(result.run),
    ...[result.median, result.p95, result.worst, result.mean].map((v) => v.toFixed(2)),
    (1000 / result.mean).toFixed(0),
    ((result.mean * SECONDS * FPS) / 1000).toFixed(1),
  ];
  row.innerHTML = cells.map((c) => `<td>${c}</td>`).join('');
  document.querySelector('#results tbody')!.append(row);
}

async function main() {
  const adapter = await navigator.gpu?.requestAdapter();
  if (!adapter) throw new Error('no WebGPU adapter');
  const { vendor, architecture, description } = adapter.info;
  document.getElementById('gpu')!.textContent = `GPU: ${[vendor, architecture, description].filter(Boolean).join(' · ')}`;
  for (const { name, activity } of CASES) {
    for (const round of [1, 2]) {
      for (const props of ['flat', 'solid'] as const) {
        const times = await run(activity, props, round === 1, name);
        const sorted = [...times].sort((a, b) => a - b);
        report({
          case: name,
          props,
          run: round,
          median: quantile(sorted, 0.5),
          p95: quantile(sorted, 0.95),
          worst: sorted[sorted.length - 1]!,
          mean: times.reduce((sum, t) => sum + t, 0) / times.length,
        });
      }
    }
  }
  status('Done.');
  document.title = 'Bench ready';
}

main().catch((error) => {
  console.error(error);
  status(`Failed: ${error.message ?? error}`);
  document.title = `Bench failed: ${error.message ?? error}`;
});
