// Takes a picture of a page in your installed Chrome, with WebGPU, for design rounds.
//   npm run shot                                              the figure sheet, to shots/sheet.png
//   npm run shot -- "dev/figures-cartoon.html?speed=60" shots/lab.png --size 1400x900 --wait 3000
//   npm run shot -- "/" shots/home.png --wait 15000          the app itself
// Starts its own dev server, so nothing else needs to run. A page that sets its title to
// "... ready" is pictured then; any other after --wait milliseconds (default 20000).
import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { createServer } from 'vite';

const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const i = args.indexOf(`--${name}`);
  return i < 0 ? fallback : args.splice(i, 2)[1];
};
const [width, height] = flag('size', '1400x900').split('x').map(Number);
const wait = Number(flag('wait', 20000));
const [page = 'dev/sheet.html', out = 'shots/sheet.png'] = args;

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const server = await createServer({ root, logLevel: 'error', server: { port: 0, host: '127.0.0.1' } });
await server.listen();
const browser = await chromium.launch({ channel: 'chrome', args: ['--enable-unsafe-webgpu'] });
try {
  const tab = await browser.newPage({ viewport: { width, height }, colorScheme: 'light' });
  const errors = [];
  tab.on('pageerror', (err) => errors.push(err.message));
  tab.on('console', (msg) => msg.type() === 'error' && errors.push(msg.text()));
  await tab.goto(new URL(page, server.resolvedUrls.local[0]).href);
  await tab.waitForFunction(() => /ready|failed/i.test(document.title), null, { timeout: wait }).catch(() => {});
  const title = await tab.title();
  mkdirSync(dirname(resolve(out)), { recursive: true });
  await tab.screenshot({ path: out, fullPage: true });
  console.log(`${out}: ${title}`);
  if (errors.length) console.log(errors.join('\n'));
  if (/failed/i.test(title)) process.exitCode = 1;
} finally {
  await browser.close();
  await server.close();
}
