// The figure sheet: each figure (skier, snowboarder, cyclist, runner) in every pose and from every
// camera, at follow-camera size and at the small sizes of the wide view. ?figure=snowboarder (or
// mountain-biker) shows just one. Drawn once, so a headless browser can take a picture of it (npm run shot); the title
// says when it's done.

import tgpu from 'typegpu';
import * as d from 'typegpu/data';
import { cyclist, mountainBiker } from './cyclistMesh.ts';
import { cameraMatrices, FOVY } from './orbit.ts';
import { type Figure, withFigures } from './rig.ts';
import { runner } from './runnerMesh.ts';
import { skier } from './skierMesh.ts';
import { snowboarder } from './snowboarderMesh.ts';
import { createToonStage } from './sprites.ts';
import { createTargets, SAMPLES } from './terrainLayer.ts';

const DEPTH_FORMAT = 'depth24plus';
const DPR = 2;
const SNOW = [0.96, 0.97, 0.98, 1] as const;
const SUN = { sunDir: d.vec3f(-0.5, 0.75, 0.45).mul(1 / Math.hypot(0.5, 0.75, 0.45)), sunColor: d.vec3f(1, 1, 1) };
const PX_PER_UNIT_DEPTH = 0.5 / Math.tan(FOVY / 2);

type Pose = { name: string; crouch: number; lean?: number; turn?: number; slope?: number; phase?: number };
type View = { name: string; yaw: number; pitch: number };

// Cyclists and runners also step through their cycle from one pose to the next.
const POSES: Pose[] = [
  { name: 'Slow', crouch: 0, phase: 0 },
  { name: 'Cruising', crouch: 0.5, phase: Math.PI / 2 },
  { name: 'Fast', crouch: 1, phase: Math.PI },
  { name: 'Turning right', crouch: 0.6, lean: 0.6, turn: 0.35, phase: Math.PI * 1.5 },
  { name: 'Steep, 25°', crouch: 0.5, slope: 25, phase: Math.PI / 4 },
];
const FIGURES: { name: string; figure: Figure; wide?: boolean }[] = [
  { name: 'Skier', figure: skier },
  { name: 'Snowboarder', figure: snowboarder },
  { name: 'Cyclist', figure: cyclist, wide: true },
  { name: 'Mountain biker', figure: mountainBiker, wide: true },
  { name: 'Runner', figure: runner },
];
// The skier faces +z; the camera sits at `yaw` round from it.
const VIEWS: View[] = [
  { name: 'Behind', yaw: Math.PI, pitch: 0.35 },
  { name: 'Three-quarter', yaw: 2.4, pitch: 0.4 },
  { name: 'Side', yaw: Math.PI / 2, pitch: 0.3 },
  { name: 'Front', yaw: 0, pitch: 0.3 },
  { name: 'Above', yaw: 2.4, pitch: 1.1 },
];

async function main() {
  const root = await tgpu.init();
  const gpuCanvas = document.createElement('canvas');
  const context = root.configureContext({ canvas: gpuCanvas, alphaMode: 'opaque' });
  const targets = createTargets(root, gpuCanvas, context, DEPTH_FORMAT);
  const only = new URLSearchParams(location.search).get('figure');
  const shown = FIGURES.filter((f) => !only || f.name.toLowerCase().replace(' ', '-') === only.toLowerCase())
    .map((f) => ({ ...f, stage: withFigures(createToonStage([], 1), f.figure, 1, 1) }))
    .map((f) => ({ ...f, layers: f.stage.layers(root, DEPTH_FORMAT) }));
  const clearPass = root.createRenderPipeline({
    vertex: tgpu.vertexFn({ in: { vertexIndex: d.builtin.vertexIndex }, out: { pos: d.builtin.position } })(() => {
      'use gpu';
      return { pos: d.vec4f(2, 2, 2, 1) };
    }),
    fragment: tgpu.fragmentFn({ out: d.vec4f })(() => {
      'use gpu';
      return d.vec4f(0, 0, 0, 0);
    }),
    depthStencil: { format: DEPTH_FORMAT, depthWriteEnabled: true, depthCompare: 'always' },
    multisample: { count: SAMPLES },
  });

  type Shown = (typeof shown)[number];
  /** One picture: the figure in `pose`, seen from `view`, `heightPx` CSS pixels tall. */
  const picture = (
    { figure: { height: HEIGHT }, stage, layers }: Shown,
    pose: Pose,
    view: View,
    w: number,
    h: number,
    heightPx: number,
    zoom = 1,
  ) => {
    gpuCanvas.width = w * DPR;
    gpuCanvas.height = h * DPR;
    const distance = (HEIGHT * h * PX_PER_UNIT_DEPTH) / heightPx;
    const cam = { target: [0, HEIGHT * 0.45, 0] as [number, number, number], distance, yaw: view.yaw, pitch: view.pitch };
    const { viewProj, eye } = cameraMatrices(cam, w / h);
    stage.clear();
    stage.skier({
      at: [0, 0, 0],
      yaw: 0,
      body: pose.turn ?? 0,
      pitch: -((pose.slope ?? 0) * Math.PI) / 180,
      lean: pose.lean ?? 0,
      crouch: pose.crouch,
      tint: [0.86, 0.75, 0.56],
      phase: pose.phase,
    });
    const { color, depth } = targets.views();
    clearPass
      .withColorAttachment({ view: color, clearValue: SNOW, loadOp: 'clear', storeOp: 'store' })
      .withDepthStencilAttachment({ view: depth, depthClearValue: 1, depthLoadOp: 'clear', depthStoreOp: 'store' })
      .draw(3);
    layers.drawMoving({ viewProj, eye, viewPx: d.vec2f(w, h), ...SUN, scale: 1 }, color, depth);
    targets.present();
    const out = document.createElement('canvas');
    out.width = w * DPR;
    out.height = h * DPR;
    out.style.width = `${w * zoom}px`;
    out.style.height = `${h * zoom}px`;
    out.getContext('2d')!.drawImage(gpuCanvas, 0, 0);
    return out;
  };

  const cellOf = (f: Shown, pose: Pose, view: View, w: number, h: number, heightPx: number, zoom = 1) => {
    const cell = document.createElement('td');
    cell.append(picture(f, pose, view, w, h, heightPx, zoom));
    return cell;
  };

  const section = (
    title: string,
    note: string,
    columns: string[],
    rows: [string, (td: number) => HTMLTableCellElement][],
    zoom = false,
  ) => {
    const sheet = document.getElementById('sheet')!;
    const h2 = document.createElement('h2');
    h2.textContent = title;
    const p = document.createElement('p');
    p.textContent = note;
    const table = document.createElement('table');
    if (zoom) table.className = 'zoom';
    table.innerHTML = `<tr><th></th>${columns.map((c) => `<th>${c}</th>`).join('')}</tr>`;
    for (const [name, cell] of rows) {
      const tr = document.createElement('tr');
      tr.innerHTML = `<th>${name}</th>`;
      columns.forEach((_, i) => {
        tr.append(cell(i));
      });
      table.append(tr);
    }
    sheet.append(h2, p, table);
  };

  const small = VIEWS.filter((v) => v.name !== 'Front');
  for (const f of shown) {
    const w = f.wide ? 1.5 : 1;
    section(
      `${f.name}: follow camera`,
      'About 80 px tall, as when following you.',
      POSES.map((p) => p.name),
      VIEWS.map((v) => [v.name, (i) => cellOf(f, POSES[i]!, v, 110 * w, 110, 80)]),
    );
    section(
      `${f.name}: small sizes, zoomed 3×`,
      'As the camera draws back: 40 px, 22 px, and the smallest it will go (LOOK.skierMesh.minHeightPx).',
      small.map((v) => v.name),
      [
        [40, '40 px'],
        [22, '22 px'],
        [4, 'Smallest'],
      ].map(([px, name]) => [name as string, (i: number) => cellOf(f, POSES[3]!, small[i]!, 50 * w, 50, px as number, 3)]),
      true,
    );
  }
  document.title = 'Sheet ready';
}

main().catch((err) => {
  console.error(err);
  document.title = `Sheet failed: ${err.message ?? err}`;
  document.body.append(String(err?.stack ?? err));
});
