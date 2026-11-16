// A small orbit camera for the 3D views: drag to rotate, right-drag or shift-drag to pan,
// wheel or pinch to zoom. World axes: x east, y up, z south (metres).

import * as d from 'typegpu/data';
import type { M4 } from './rig.ts';

type Vec3 = [number, number, number];

/** `wheel`: the mouse wheel zooms. Off inside a scrolling page, where it would trap the scroll. */
export function createOrbit(
  canvas: HTMLCanvasElement,
  init: { target: Vec3; distance: number; yaw: number; pitch: number },
  { wheel = true } = {},
) {
  const cam = { ...init, target: [...init.target] as Vec3 };
  const pointers = new Map<number, { x: number; y: number }>();
  let pinch = 0;

  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('pointerdown', (e) => {
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
  });
  canvas.addEventListener('pointerup', (e) => {
    pointers.delete(e.pointerId);
    pinch = 0;
  });
  canvas.addEventListener('pointercancel', (e) => {
    pointers.delete(e.pointerId);
    pinch = 0;
  });
  canvas.addEventListener('pointermove', (e) => {
    const prev = pointers.get(e.pointerId);
    if (!prev) return;
    const dx = e.clientX - prev.x,
      dy = e.clientY - prev.y;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()] as [typeof prev, typeof prev];
      const dist = Math.hypot(a.x - b.x, a.y - b.y);
      if (pinch) cam.distance *= pinch / dist;
      pinch = dist;
      return;
    }
    if (e.buttons === 2 || e.shiftKey) {
      // Pan in the ground plane, scaled so the ground under the cursor roughly follows it.
      const k = cam.distance / canvas.clientHeight;
      const sin = Math.sin(cam.yaw),
        cos = Math.cos(cam.yaw);
      // Right on screen is (cos, -sin) on the ground and up is ahead, away from the camera: (-sin, -cos).
      cam.target[0] -= (dx * cos + dy * sin) * k;
      cam.target[2] -= (-dx * sin + dy * cos) * k;
    } else {
      cam.yaw -= dx * 0.005;
      cam.pitch = Math.min(1.5, Math.max(0.08, cam.pitch + dy * 0.004));
    }
  });
  if (wheel) {
    canvas.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        cam.distance *= Math.exp(e.deltaY * 0.001);
      },
      { passive: false },
    );
  }

  return {
    cam,
    /** View-projection matrix (WebGPU clip space, z in 0..1) and the camera position. */
    matrices: (aspect: number) => cameraMatrices(cam, aspect),
  };
}

/**
 * Matrices for a camera orbiting `target` at `distance`, `yaw` around y and `pitch` above the ground.
 * `shift` moves the picture in clip space (-1..1), e.g. to centre it beside a side panel.
 */
export function cameraMatrices(
  cam: { target: Vec3; distance: number; yaw: number; pitch: number },
  aspect: number,
  shift: [number, number] = [0, 0],
) {
  const eye: Vec3 = [
    cam.target[0] + cam.distance * Math.cos(cam.pitch) * Math.sin(cam.yaw),
    cam.target[1] + cam.distance * Math.sin(cam.pitch),
    cam.target[2] + cam.distance * Math.cos(cam.pitch) * Math.cos(cam.yaw),
  ];
  const view = lookAt(eye, cam.target, [0, 1, 0]);
  const proj = perspective(FOVY, aspect, cam.distance * 0.01, cam.distance * 20);
  const raw = multiply(proj, view);
  for (let c = 0; c < 4; c++) {
    raw[c * 4]! += shift[0] * raw[c * 4 + 3]!;
    raw[c * 4 + 1]! += shift[1] * raw[c * 4 + 3]!;
  }
  return { viewProj: toMat(raw), eye: d.vec3f(...eye), raw };
}

export const FOVY = Math.PI / 4;

/** Project a world point to CSS pixels with a raw view-projection matrix; null if behind the camera. */
export function projectToScreen(m: M4, p: Vec3, width: number, height: number) {
  const x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
  const y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
  const w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
  if (w <= 0) return null;
  return { x: (x / w + 1) * 0.5 * width, y: (1 - y / w) * 0.5 * height };
}

// Column-major 4x4 helpers.
function perspective(fovy: number, aspect: number, near: number, far: number): M4 {
  const f = 1 / Math.tan(fovy / 2);
  const nf = 1 / (near - far);
  return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, far * nf, -1, 0, 0, far * near * nf, 0];
}

function lookAt(eye: Vec3, target: Vec3, up: Vec3): M4 {
  const z = normalize(sub(eye, target));
  const x = normalize(cross(up, z));
  const y = cross(z, x);
  return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1];
}

function multiply(a: M4, b: M4): M4 {
  const out = new Array<number>(16).fill(0) as M4;
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) out[c * 4 + r]! += a[k * 4 + r]! * b[c * 4 + k]!;
  return out;
}

const toMat = (m: M4) =>
  d.mat4x4f(
    d.vec4f(m[0], m[1], m[2], m[3]),
    d.vec4f(m[4], m[5], m[6], m[7]),
    d.vec4f(m[8], m[9], m[10], m[11]),
    d.vec4f(m[12], m[13], m[14], m[15]),
  );
const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const normalize = (a: Vec3): Vec3 => {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};
