// Golden frames (step 3.3 of docs/core-plan.md): frozen frames of the sample days, drawn by
// dev/frame.html and compared with the pictures in shared/golden/. Every request the page makes
// outside the dev server is answered from fixtures, so a frame never depends on the network: the
// ski tiles from shared/fixtures/inputs/ski/, everything else (OSM, heights, resorts) from
// shared/fixtures/inputs/net/<host>/<path>.
//   npm run golden                   compare every frame in shared/golden/frames.json
//   npm run golden -- --update       write the pictures again, after a deliberate change
//   npm run golden -- --record       fetch what the fixtures miss, once, and keep it
//   npm run golden -- --only <name>  just that frame
//   npm run golden -- --gpu <kind>   'swiftshader' (the default: the same on every machine) or 'native'
//   npm run golden -- --extra "<flags>"  more flags for Chrome, space-separated
// A frame fails when more than `maxDiffer` of its pixels differ by more than `tolerance` in any
// channel; the frame and a map of where it differs are written to shots/golden/.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { createServer } from 'vite';

const args = process.argv.slice(2);
const has = (name) => args.includes(`--${name}`);
const flag = (name, fallback) => {
  const i = args.indexOf(`--${name}`);
  return i < 0 ? fallback : args[i + 1];
};
const update = has('update');
const record = has('record');
const only = flag('only');
const gpu = flag('gpu', 'swiftshader');
const extra = (flag('extra') ?? '').split(' ').filter(Boolean);

const web = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const shared = resolve(web, '../shared');
const goldenDir = resolve(shared, 'golden');
const outDir = resolve(web, 'shots/golden');
const spec = JSON.parse(readFileSync(resolve(goldenDir, 'frames.json'), 'utf8'));
const frames = spec.frames.filter((f) => !only || f.name === only);
if (frames.length === 0) throw new Error(`no frame named ${only}`);
const [width, height] = spec.size;

/** Where a request outside the dev server is kept. */
function fixtureOf(url) {
  const u = new URL(url);
  if (u.host === 'liftradar.eu' && u.pathname.startsWith('/ski/v1/')) {
    return resolve(shared, 'fixtures/inputs/ski', u.pathname.slice('/ski/v1/'.length));
  }
  return resolve(shared, 'fixtures/inputs/net', u.host + u.pathname);
}

const missing = new Set();
async function answer(route) {
  const url = route.request().url();
  const file = fixtureOf(url);
  if (existsSync(file)) return route.fulfill({ path: file });
  if (existsSync(`${file}.404`)) return route.fulfill({ status: 404, body: '' });
  if (!record) {
    missing.add(url);
    return route.abort('internetdisconnected');
  }
  // Once, politely: OSM asks for an app's name, and nothing fetched ahead.
  const response = await fetch(url, { headers: { 'User-Agent': 'TrailRider-fixtures/1 (golden frames)' } });
  mkdirSync(dirname(file), { recursive: true });
  if (response.status === 404) {
    writeFileSync(`${file}.404`, '');
    return route.fulfill({ status: 404, body: '' });
  }
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  writeFileSync(file, Buffer.from(await response.arrayBuffer()));
  console.log(`recorded ${url}`);
  return route.fulfill({ path: file });
}

/** In the page: how many pixels of two PNGs differ by more than `tolerance`, and a map of where. */
async function compare({ actual, expected, tolerance }) {
  const pixels = async (base64) => {
    const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob());
    const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
    ctx.drawImage(bitmap, 0, 0);
    return ctx.getImageData(0, 0, bitmap.width, bitmap.height);
  };
  const [a, b] = await Promise.all([pixels(actual), pixels(expected)]);
  if (a.width !== b.width || a.height !== b.height) return { differ: a.width * a.height, total: a.width * a.height, map: null };
  const map = new ImageData(a.width, a.height);
  let differ = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    const d = Math.max(Math.abs(a.data[i] - b.data[i]), Math.abs(a.data[i + 1] - b.data[i + 1]), Math.abs(a.data[i + 2] - b.data[i + 2]));
    const grey = (a.data[i] + a.data[i + 1] + a.data[i + 2]) / 12; // the frame, faint, under the differences
    const off = d > tolerance;
    if (off) differ++;
    map.data.set(off ? [255, 0, 0, 255] : [grey, grey, grey, 255], i);
  }
  const canvas = new OffscreenCanvas(a.width, a.height);
  canvas.getContext('2d').putImageData(map, 0, 0);
  const blob = await canvas.convertToBlob({ type: 'image/png' });
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let binary = '';
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return { differ, total: a.width * a.height, map: differ ? btoa(binary) : null };
}

const gpuArgs = {
  // Chrome's own software Vulkan: slower, but the same pixels on a laptop and in CI.
  // On Linux it has no surface to show a frame on (--disable-vulkan-surface, or the GPU process
  // dies), so the page hands over the frame's pixels instead (dev/frame.ts). A slow frame mustn't
  // look like a hung GPU.
  swiftshader: [
    '--enable-unsafe-webgpu',
    '--enable-features=Vulkan',
    '--use-webgpu-adapter=swiftshader',
    '--use-vulkan=swiftshader',
    '--use-angle=swiftshader',
    '--disable-vulkan-surface',
    '--disable-gpu-watchdog',
    '--ignore-gpu-blocklist',
  ],
  native: ['--enable-unsafe-webgpu'],
}[gpu]?.concat(extra);
if (!gpuArgs) throw new Error(`--gpu swiftshader or native, not ${gpu}`);

const server = await createServer({ root: web, logLevel: 'error', server: { port: 0, host: '127.0.0.1' } });
await server.listen();
const origin = new URL(server.resolvedUrls.local[0]).origin;
const browser = await chromium.launch({ channel: 'chrome', args: gpuArgs });
mkdirSync(outDir, { recursive: true });
const failed = [];
try {
  for (const frame of frames) {
    const tab = await browser.newPage({ viewport: { width, height }, colorScheme: 'light' });
    await tab.route(
      (url) => url.origin !== origin,
      (route) => answer(route),
    );
    const errors = [];
    // A page that has thrown won't finish: stop waiting for it then, not at the timeout.
    let thrown;
    const threw = new Promise((resolve) => (thrown = resolve));
    tab.on('pageerror', (err) => {
      errors.push(err.message);
      thrown();
    });
    tab.on('console', (msg) => msg.type() === 'error' && errors.push(msg.text()));
    const started = Date.now();
    await tab.goto(`${origin}/dev/frame.html?${frame.query}`);
    await Promise.race([
      tab.waitForFunction(() => /ready|failed/i.test(document.title), null, { timeout: spec.timeoutMs }).catch(() => {}),
      threw,
    ]);
    const title = await tab.title();
    if (frame === frames[0]) {
      const adapter = await tab.evaluate(async () => {
        const info = (await navigator.gpu.requestAdapter())?.info;
        return info ? [info.vendor, info.architecture, info.description].filter(Boolean).join(' ') : 'none';
      });
      console.log(`WebGPU (--gpu ${gpu}): ${adapter}`);
    }
    const seconds = ((Date.now() - started) / 1000).toFixed(0);
    if (!/ready/.test(title)) {
      failed.push(frame.name);
      console.log(`✗ ${frame.name}: not drawn (${title}) ${errors.join(' ')}`);
      await tab.close();
      continue;
    }
    const url = await tab.evaluate(() => document.querySelector('#frame').toDataURL('image/png'));
    const shot = Buffer.from(url.slice(url.indexOf(',') + 1), 'base64');
    const golden = resolve(goldenDir, `${frame.name}.png`);
    if (update || !existsSync(golden)) {
      writeFileSync(golden, shot);
      console.log(`✎ ${frame.name}: written (${seconds} s)`);
    } else {
      const { differ, total, map } = await tab.evaluate(compare, {
        actual: shot.toString('base64'),
        expected: readFileSync(golden).toString('base64'),
        tolerance: spec.tolerance,
      });
      const share = differ / total;
      const ok = share <= spec.maxDiffer;
      if (!ok) failed.push(frame.name);
      if (differ) {
        writeFileSync(resolve(outDir, `${frame.name}.png`), shot);
        writeFileSync(resolve(outDir, `${frame.name}.diff.png`), Buffer.from(map, 'base64'));
      }
      console.log(`${ok ? '✓' : '✗'} ${frame.name}: ${differ} px differ (${(share * 100).toFixed(3)}%, ${seconds} s)`);
    }
    await tab.close();
  }
} finally {
  await browser.close();
  await server.close();
}
if (missing.size) {
  console.log(`Not in the fixtures (npm run golden -- --record fetches them):\n${[...missing].join('\n')}`);
}
if (failed.length || missing.size) {
  console.log(`Failed: ${failed.join(', ') || 'missing fixtures'}. Pictures and maps of the differences: ${outDir}`);
  process.exitCode = 1;
}
