// The figure lab: the lift running, skiers lined up past it, the other sports (snowboarders, a road
// cyclist, a mountain biker, a runner), and a row of the flat figures (trees and houses), posed
// with sliders.
// It uses the same stages as the scene.

import tgpu from "typegpu";
import * as d from "typegpu/data";
import { autoResize, rgb } from "./common.ts";
import { requireWebGPU, segmented, setStatus } from "./dev.ts";
import { LOOK } from "./look.ts";
import { createLiftStage, withLift } from "./meshes.ts";
import { createOrbit, cameraMatrices } from "./orbit.ts";
import { cyclist, mountainBiker } from "./cyclistMesh.ts";
import { withFigures } from "./rig.ts";
import { runner } from "./runnerMesh.ts";
import { withMeshSkiers } from "./skierMesh.ts";
import { snowboarder } from "./snowboarderMesh.ts";
import { createToonStage } from "./sprites.ts";
import type { Pine, Pylon, Station, Vec3 } from "./stage.ts";
import { SAMPLES, createTargets } from "./terrainLayer.ts";

const DEPTH_FORMAT = "depth24plus";
const SUN = { sunDir: d.vec3f(-0.5, 0.75, 0.45).mul(1 / Math.hypot(0.5, 0.75, 0.45)), sunColor: d.vec3f(1, 1, 1) };
const BACKGROUNDS: Record<string, [number, number, number, number]> = {
  snow: [0.96, 0.97, 0.98, 1], sky: [0.84, 0.88, 0.93, 1], rock: [0.36, 0.36, 0.35, 1],
};

const SLIDERS = [
  { id: "speed", label: "Speed, km/h", min: 0, max: 70, step: 1, value: 35 },
  { id: "heading", label: "Skier direction, °", min: 0, max: 360, step: 5, value: 30 },
  { id: "slope", label: "Slope, °", min: 0, max: 40, step: 1, value: 15 },
  { id: "lean", label: "Lean into turn", min: -1, max: 1, step: 0.05, value: 0 },
  { id: "sway", label: "Chair sway, rad", min: -0.3, max: 0.3, step: 0.01, value: 0.05 },
  { id: "liftSpeed", label: "Lift speed", min: 0, max: 40, step: 1, value: 8 },
] as const;
type SliderId = typeof SLIDERS[number]["id"];

const LIFT_LENGTH = 150; // between the bullwheels
const LIFT_FOOT_DROP = 14; // the far pylon stands this much lower, to show a tower stretching
const SKIERS_Z = 125; // the line-up of skiers, past the top station, toward the camera
const SKIER_CROUCH = [0, 0.5, 1]; // the first three skiers; the last takes the sliders' speed
const SPORTS_Z = 170; // the other sports, in front of the skiers
const PROPS_Z = 240; // the row of flat figures, well in front of those
const prop = (x: number): Vec3 => [x, 0, PROPS_Z];
const VIEWS: Record<string, { target: [number, number, number]; distance: number; yaw: number; pitch: number }> = {
  whole: { target: [-15, 14, 95], distance: 480, yaw: 1.0, pitch: 0.3 },
  skiers: { target: [0, 8, SKIERS_Z], distance: 120, yaw: 0.9, pitch: 0.25 },
  sports: { target: [0, 8, SPORTS_Z], distance: 120, yaw: 0.7, pitch: 0.25 },
  props: { target: [-5, 10, PROPS_Z], distance: 150, yaw: 0.45, pitch: 0.3 },
  station: { target: [0, 14, -86], distance: 150, yaw: 0.75, pitch: 0.28 },
  pylon: { target: [0, 16, -25], distance: 80, yaw: 0.9, pitch: 0.1 },
  chair: { target: [0, 14, 0], distance: 62, yaw: 0.8, pitch: 0.16 },
  middle: { target: [90, 14, 0], distance: 150, yaw: 0.75, pitch: 0.3 },
};

/** Sliders that survive the reload after saving a file, by keeping their values in the URL. */
function createSliders() {
  const query = new URLSearchParams(location.search);
  const values = {} as Record<SliderId, number>;
  const box = document.getElementById("sliders")!;
  for (const s of SLIDERS) {
    values[s.id] = Number(query.get(s.id) ?? s.value);
    const row = document.createElement("div");
    row.className = "row";
    row.innerHTML = `<label>${s.label}<output></output></label>
      <input type="range" min="${s.min}" max="${s.max}" step="${s.step}" value="${values[s.id]}" aria-label="${s.label}">`;
    box.append(row);
    const input = row.querySelector("input")!, output = row.querySelector("output")!;
    output.textContent = String(values[s.id]);
    input.addEventListener("input", () => {
      output.textContent = input.value;
      values[s.id] = Number(input.value);
      query.set(s.id, input.value);
      history.replaceState(null, "", `?${query}`);
    });
  }
  return values;
}

/** The cable loop of the lab's lift: up its right side, round a bullwheel, down, round the other. */
function liftLoop() {
  const { cableHeight: y, cableGap: r } = LOOK.lift3d;
  const end = LIFT_LENGTH / 2;
  const perimeter = 2 * LIFT_LENGTH + 2 * Math.PI * r;
  const at = (distance: number): { at: Vec3; yaw: number } => {
    let s = ((distance % perimeter) + perimeter) % perimeter;
    if (s < LIFT_LENGTH) return { at: [r, y, s - end], yaw: 0 };
    s -= LIFT_LENGTH;
    if (s < Math.PI * r) {
      const a = s / r;
      return { at: [r * Math.cos(a), y, end + r * Math.sin(a)], yaw: -a }; // facing the way it goes round
    }
    s -= Math.PI * r;
    if (s < LIFT_LENGTH) return { at: [-r, y, end - s], yaw: Math.PI };
    s -= LIFT_LENGTH;
    const a = Math.PI + s / r;
    return { at: [r * Math.cos(a), y, -end + r * Math.sin(a)], yaw: -a };
  };
  const steps = 120;
  return { at, perimeter, cable: Array.from({ length: steps }, (_, k) => at((k * perimeter) / steps).at) };
}

async function main() {
  if (!requireWebGPU()) return;
  const canvas = document.getElementById("scene") as HTMLCanvasElement;
  const root = await tgpu.init();
  const context = root.configureContext({ canvas, alphaMode: "opaque" });
  const targets = createTargets(root, canvas, context, DEPTH_FORMAT);
  const query = new URLSearchParams(location.search);
  const values = createSliders();

  const loop = liftLoop();
  const chairs = Math.floor(loop.perimeter / LOOK.lift3d.chairSpacing);
  const top = LOOK.lift3d.cableHeight, end = LIFT_LENGTH / 2, third = LIFT_LENGTH / 6;
  const towers: Pylon[] = [[-third, 0], [third, LIFT_FOOT_DROP]].map(([z, drop]) =>
    ({ foot: [0, -drop, z], top: [0, top, z], side: [LOOK.lift3d.cableGap, 0, 0], yaw: 0 }));
  const ends: Station[] = [{ at: [0, 0, -end], yaw: 0 }, { at: [0, 0, end], yaw: Math.PI }, { at: [90, 0, 0], yaw: 0, middle: true }];
  // The row, left to right: snowy pines (ski days), houses with a light and a dark roof, then a
  // bare pine (bike rides).
  const snowy: Pine[] = [
    { foot: prop(-40), size: 16 }, { foot: prop(-28), size: 22 },
    { foot: prop(-10), size: 16, house: true, shade: 0 }, { foot: prop(6), size: 16, house: true, shade: 1 },
  ];
  const stage = withMeshSkiers(withLift(createToonStage(snowy, 1), createLiftStage(towers, ends, chairs, 1, loop.cable, 1)),
                               SKIER_CROUCH.length + 1, 1);
  const empty = () => createToonStage([], 1);
  const boarders = withFigures(empty(), snowboarder, 2, 1);
  // In the jackets they wear on bike-ride pages.
  const cyclists = withFigures(empty(), cyclist, 1, 1, [rgb(LOOK.rides.road.jacket)]);
  const bikers = withFigures(empty(), mountainBiker, 1, 1, [rgb(LOOK.rides.mountain.jacket)]);
  const runners = withFigures(empty(), runner, 1, 1);
  const bare = createToonStage([{ foot: prop(26), size: 20 }], 1, true);
  const clearPass = root.createRenderPipeline({
    vertex: tgpu.vertexFn({ in: { vertexIndex: d.builtin.vertexIndex }, out: { pos: d.builtin.position } })(() => {
      "use gpu";
      return { pos: d.vec4f(2, 2, 2, 1) };
    }),
    fragment: tgpu.fragmentFn({ out: d.vec4f })(() => {
      "use gpu";
      return d.vec4f(0, 0, 0, 0);
    }),
    depthStencil: { format: DEPTH_FORMAT, depthWriteEnabled: true, depthCompare: "always" },
    multisample: { count: SAMPLES },
  });
  const stages = [stage, boarders, cyclists, bikers, runners, bare];
  const layers = stages.map(s => s.layers(root, DEPTH_FORMAT));

  let background = BACKGROUNDS.sky;
  segmented("ground", value => { background = BACKGROUNDS[value]; });

  let view = VIEWS[query.get("view") ?? ""] ? query.get("view")! : "whole";
  const camera = (name: string) => ({ ...VIEWS[name], target: [...VIEWS[name].target] as [number, number, number] });
  const { cam } = createOrbit(canvas, camera(view));
  autoResize(canvas);
  document.querySelectorAll('.seg[data-control="view"] button').forEach(b =>
    b.setAttribute("aria-pressed", String((b as HTMLElement).dataset.value === view)));
  segmented("view", value => {
    view = value;
    Object.assign(cam, camera(value));
    query.set("view", value);
    history.replaceState(null, "", `?${query}`);
  });

  let travelled = 0, last = performance.now();
  const frame = (now = performance.now()) => {
    stages.forEach(s => s.clear());
    travelled += ((now - last) / 1000) * values.liftSpeed;
    last = now;
    for (let k = 0; k < chairs; k++) {
      const place = loop.at(travelled + (k * loop.perimeter) / chairs);
      stage.chair({ ...place, pitch: values.sway, occupied: k === 0 });
      if (k === 0 && view === "chair") cam.target = [place.at[0], place.at[1] - 12, place.at[2]];
    }
    // The line-up: upright, cruising, deepest crouch, then the sliders' speed.
    const lean = values.lean * Math.min(1, values.speed / 25);
    const crouch = Math.min(1, Math.max(0, (values.speed - 20) / 40)) * 0.75 + Math.abs(lean) * 0.25;
    const heading = (values.heading * Math.PI) / 180;
    [...SKIER_CROUCH, crouch].forEach((pose, k) => stage.skier({
      at: [-36 + k * 24, 0, SKIERS_Z], yaw: heading, body: heading, pitch: -(values.slope * Math.PI) / 180, lean, crouch: pose, tint: rgb(LOOK.skierLook.torso),
    }));
    // The other sports: a snowboarder in the deepest crouch, one at the sliders' speed, then a road
    // cyclist, a mountain biker and a runner, pedalling and running in time.
    const sport = { yaw: heading, body: heading, pitch: -(values.slope * Math.PI) / 180, lean, tint: rgb(LOOK.skierLook.torso) };
    boarders.skier({ ...sport, at: [-48, 0, SPORTS_Z], crouch: 1 });
    boarders.skier({ ...sport, at: [-24, 0, SPORTS_Z], crouch });
    const pace = Math.min(1, values.speed / 40);
    const pedal = (now / 1000) * (3 + 6 * pace);
    cyclists.skier({ ...sport, at: [0, 0, SPORTS_Z], crouch: pace, pitch: 0, phase: pedal });
    bikers.skier({ ...sport, at: [26, 0, SPORTS_Z], crouch: pace, pitch: 0, phase: pedal });
    runners.skier({ ...sport, at: [50, 0, SPORTS_Z], crouch: pace, pitch: 0, phase: (now / 1000) * (5 + 6 * pace) });

    const { color, depth } = targets.views();
    const { viewProj, eye } = cameraMatrices(cam, canvas.clientWidth / canvas.clientHeight);
    const figures = { viewProj, eye, viewPx: d.vec2f(canvas.clientWidth, canvas.clientHeight), ...SUN, scale: 560 / cam.distance, time: now / 1000 };
    clearPass
      .withColorAttachment({ view: color, clearValue: background, loadOp: "clear", storeOp: "store" })
      .withDepthStencilAttachment({ view: depth, depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "store" })
      .draw(3);
    for (const pass of ["drawTrees", "drawFixed", "drawMoving"] as const) layers.forEach(l => l[pass](figures, color, depth));
    targets.present();
    requestAnimationFrame(frame);
  };
  frame();
}

main().catch(err => {
  console.error(err);
  setStatus(`Something went wrong: ${err.message ?? err}`);
});
