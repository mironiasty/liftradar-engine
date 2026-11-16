// A liftradar resort in 3D with no route (dev/resort.html, steps 0 and 1 of liftradar's
// docs/3d-engine-plan.md): the realistic map, the lifts and trees in metres, as look.json's `resort`
// has them. Sliders for the lifts' and trees' size, the land's margin, the camera's pitch and the
// sun's hour, to try other numbers. Not part of the app.
//   ?r=<country>/<id> (else at/hintertux), ?lift=, ?tree=, ?pylon= (m), ?speed= (times real), ?fill=, ?margin=, ?pitch= (degrees), ?hour=, ?turn= (turns a minute), ?zoom=, ?at=<lon>,<lat> (the camera looks there)
import { LOOK } from '../animation/look';
import { REAL } from '../animation/realistic';
import { createResortViewer } from '../animation/resort';

const RESORTS: [string, string][] = [
  ['at/hintertux', 'Hintertux'],
  ['at/ski-arlberg', 'Ski Arlberg'],
  ['ch/zermatt', 'Zermatt'],
  ['at/pitztal', 'Pitztal'],
  ['fr/les-arcs', 'Les Arcs'],
  ['pl/kasprowy-wierch', 'Kasprowy'],
  ['fr/val-thorens', 'Val Thorens'],
  ['cz/spindleruv-mlyn', 'Špindlerův Mlýn'],
];

const q = new URLSearchParams(location.search);
const num = (key: string, fallback: number) => (q.has(key) ? Number(q.get(key)) : fallback);
const resort = q.get('r') ?? RESORTS[0]![0];
// look.json's `resort` unless the address says otherwise.
const R = LOOK.resort;
const values = {
  lift: num('lift', R.liftM),
  tree: num('tree', R.treeM),
  pylon: num('pylon', R.pylonM),
  speed: num('speed', R.idleRate),
  fill: num('fill', R.pisteFill),
  margin: num('margin', R.marginM),
  pitch: num('pitch', R.pitchDeg),
  hour: num('hour', R.hour),
  turn: num('turn', R.turnsPerMinute),
  zoom: num('zoom', 1),
};
REAL.hour = values.hour;
REAL.pisteFill = values.fill;

const panel = document.querySelector<HTMLElement>('#panel')!;
const link = (id: string, label: string) => {
  const next = new URLSearchParams(q);
  next.set('r', id);
  return `<a href="?${next}" class="${id === resort ? 'on' : ''}">${label}</a>`;
};
panel.innerHTML = `
  <h1>Ośrodek w 3D</h1>
  <nav>${RESORTS.map(([id, label]) => link(id, label)).join('')}</nav>
  <div id="sliders"></div>
  <nav><button id="link">link z liczbami</button></nav>
  <pre id="status"></pre>`;

// [key, label, min, max, step, live]: one that isn't live builds the scene again when let go.
const SLIDERS: [keyof typeof values, string, number, number, number, boolean][] = [
  ['lift', 'wyciągi, m na jednostkę', 0.2, 3, 0.05, false],
  ['tree', 'drzewa, m na jednostkę', 0.2, 3, 0.05, true],
  ['pylon', 'podpory co, m', 30, 400, 10, false],
  ['speed', 'kanapy, razy ich prędkość', 0.25, 28, 0.25, false],
  ['fill', 'trasy, wypełnienie kolorem (ponad 1 ciemniej)', 0, 3, 0.05, true],
  ['margin', 'teren wokół, m', 0, 3000, 100, false],
  ['pitch', 'kamera, stopnie nad ziemią', 10, 80, 1, false],
  ['hour', 'słońce, godzina', 7, 17, 0.25, true],
  ['turn', 'obroty na minutę', 0, 3, 0.1, false],
  ['zoom', 'odległość kamery', 0.01, 1.5, 0.01, false],
];
const status = panel.querySelector<HTMLElement>('#status')!;
const sliders = panel.querySelector<HTMLElement>('#sliders')!;
const canvas = document.querySelector('canvas')!;

let view: ReturnType<typeof createResortViewer> | null = null;
const show = () => {
  view?.destroy();
  // A canvas keeps the GPU context it was configured with: a fresh one for each build.
  const fresh = canvas.cloneNode() as HTMLCanvasElement;
  document.querySelector('canvas')!.replaceWith(fresh);
  document.title = 'Ośrodek w 3D';
  view = createResortViewer(fresh, {
    resort,
    liftM: values.lift,
    treeM: values.tree,
    pylonM: values.pylon,
    idleRate: values.speed,
    marginM: values.margin,
    pitch: (values.pitch * Math.PI) / 180,
    turnsPerMinute: values.turn,
    zoom: values.zoom,
    ...(q.has('at') ? { target: q.get('at')!.split(',').map(Number) as [number, number] } : {}),
    onStatus: (s) => {
      status.textContent = typeof s === 'string' ? s : `błąd: ${s.error}`;
      if (s === 'ready') setTimeout(() => (document.title = 'Ośrodek w 3D ready'), 1500);
      else if (typeof s !== 'string') document.title = 'Ośrodek w 3D failed';
    },
    onPick: (picked) => {
      if (picked) status.textContent = JSON.stringify(picked.kind === 'lift' ? { ...picked.lift, ...picked.info } : picked, null, 1);
    },
    onInfo: (info) => {
      status.textContent = `${info.name}\n${info.lifts} wyciągów, ${info.pistes} tras\nteren ${(info.halfM / 500).toFixed(1)} km na bok`;
    },
  });
};

for (const [key, label, min, max, step, live] of SLIDERS) {
  const row = document.createElement('label');
  row.innerHTML = `${label} <output></output><input type="range" min="${min}" max="${max}" step="${step}">`;
  const input = row.querySelector('input')!;
  const out = row.querySelector('output')!;
  input.value = String(values[key]);
  out.textContent = input.value;
  input.addEventListener('input', () => {
    values[key] = Number(input.value);
    out.textContent = input.value;
    if (key === 'tree') view?.setTreeM(values.tree);
    if (key === 'hour') REAL.hour = values.hour;
    if (key === 'fill') REAL.pisteFill = values.fill;
  });
  if (!live) input.addEventListener('change', show);
  sliders.append(row);
}

panel.querySelector('#link')!.addEventListener('click', () => {
  const next = new URLSearchParams(q);
  for (const [key, value] of Object.entries(values)) next.set(key, String(value));
  history.replaceState(null, '', `?${next}`);
  void navigator.clipboard.writeText(location.href);
});

show();
