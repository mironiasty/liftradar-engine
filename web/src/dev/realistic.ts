// The realistic map's trial (dev/realistic.html, stage 0 of docs/realistic-plan.md): a sample day
// playing in the realistic style, with a slider for each of its numbers (src/animation/realistic.ts),
// changed while it plays. Not part of the app.
//   ?f= hintertux (else kasprowy-zjazd), ?cam= far, mid, close or closest, ?r.<name>= a starting value.
import type { PlayerStatus } from '@animation';
import { createPlayer } from '@animation';
import hintertux from '../../../shared/samples/hintertux.gpx?raw';
import kasprowy from '../../../shared/samples/kasprowy-zjazd.gpx?raw';
import { REAL, REAL_RANGES } from '../animation/realistic';
import { parseGpx } from '../core/gpx';
import { type Camera, cameraOf } from '../core/model';
import { prepare } from '../core/prepare';
import { recognise } from '../core/ski';

type Key = keyof typeof REAL;
const q = new URLSearchParams(location.search);
for (const [key, value] of q) if (key.startsWith('r.') && key.slice(2) in REAL) REAL[key.slice(2) as Key] = Number(value);
const sample = q.get('f') === 'hintertux' ? 'hintertux' : 'kasprowy';
const camera = (q.get('cam') ?? 'far') as Camera;

const panel = document.querySelector<HTMLElement>('#panel')!;
const link = (key: string, value: string, label: string) => {
  const next = new URLSearchParams(q);
  next.set(key, value);
  const on = (q.get(key) ?? (key === 'f' ? 'kasprowy' : 'far')) === value;
  return `<a href="?${next}" class="${on ? 'on' : ''}">${label}</a>`;
};
panel.innerHTML = `
  <h1>Realistyczna, próba</h1>
  <nav>${link('f', 'kasprowy', 'Kasprowy')}${link('f', 'hintertux', 'Hintertux')}</nav>
  <nav>${(['far', 'mid', 'close', 'closest'] as const).map((c) => link('cam', c, c)).join('')}</nav>
  <nav><button id="play">pauza</button><button id="copy">kopiuj liczby</button><button id="link">link z liczbami</button></nav>
  <label>czas <output id="t-out"></output><input id="t" type="range" min="0" max="1" step="0.001" value="0"></label>
  <div id="sliders"></div>
  <pre id="status"></pre>`;

const sliders = panel.querySelector<HTMLElement>('#sliders')!;
for (const key of Object.keys(REAL_RANGES) as Key[]) {
  const [min, max, step] = REAL_RANGES[key];
  const label = document.createElement('label');
  label.innerHTML = `${key} <output></output><input type="range" min="${min}" max="${max}" step="${step}">`;
  const input = label.querySelector('input')!;
  const out = label.querySelector('output')!;
  input.value = String(REAL[key]);
  const show = () =>
    (out.textContent =
      key === 'tonemap'
        ? REAL[key] > 0.5
          ? 'AgX'
          : 'ACES'
        : key === 'hour'
          ? REAL[key] < 0
            ? 'z jazdy'
            : `${Math.floor(REAL[key])}:${String(Math.round((REAL[key] % 1) * 60)).padStart(2, '0')}`
          : String(REAL[key]));
  input.addEventListener('input', () => {
    REAL[key] = Number(input.value);
    show();
  });
  show();
  sliders.append(label);
}

const status = panel.querySelector<HTMLElement>('#status')!;
const numbers = () => JSON.stringify(REAL, null, 2);
panel.querySelector('#copy')!.addEventListener('click', () => void navigator.clipboard.writeText(numbers()));
panel.querySelector('#link')!.addEventListener('click', () => {
  const next = new URLSearchParams(q);
  for (const key of Object.keys(REAL) as Key[]) next.set(`r.${key}`, String(REAL[key]));
  history.replaceState(null, '', `?${next}`);
  void navigator.clipboard.writeText(location.href);
});

let day = prepare(parseGpx(sample === 'hintertux' ? hintertux : kasprowy, 'x.gpx').points, 'ski');
day = (await recognise(day)).day;
const time = panel.querySelector<HTMLInputElement>('#t')!;
const timeOut = panel.querySelector<HTMLElement>('#t-out')!;
const player = createPlayer(document.querySelector('canvas')!, day, {
  activity: 'ski',
  map: 'realistic',
  pace: { kind: 'fixed', seconds: 30 },
  shot: cameraOf(camera).shot,
  onStatus: (s: PlayerStatus) => (status.textContent = typeof s === 'string' ? s : `${s.error} ${s.detail ?? ''}`),
  onFrame: (f) => {
    if (document.activeElement !== time) time.value = String(f.clipS / f.totalS);
    timeOut.textContent = `${f.clipS.toFixed(1)} s`;
  },
});
time.addEventListener('input', () => player.seek(Number(time.value)));
const play = panel.querySelector<HTMLButtonElement>('#play')!;
play.addEventListener('click', () => {
  if (player.playing) player.pause();
  else player.play();
  play.textContent = player.playing ? 'pauza' : 'graj';
});
