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
 * The resort view's camera (resort.ts), handled as Apple's Maps handles its 3D map. Touch: one finger moves the
 * land; two pinch closer or further and twist it round, both round the point between them, and moved up or down
 * together they tip the view; a double tap glides closer there, a two-finger tap further. Mouse: drag moves the
 * land, right-drag (or with Ctrl, Alt or Shift) turns it and tips it, the wheel (and a trackpad's pinch) zooms
 * round the cursor, a double click glides closer. The same as the phones' (trailrider-ffi's Scene::orbit_*).
 * Never closer or further than `range` times the first distance.
 */
export function createMapOrbit(
  canvas: HTMLCanvasElement,
  init: { target: Vec3; distance: number; yaw: number; pitch: number },
  { range = [0.02, 4] as [number, number] } = {},
) {
  const cam = { ...init, target: [...init.target] as Vec3 };
  const first = init.distance;
  const size = () => ({ w: canvas.clientWidth || 1, h: canvas.clientHeight || 1 });
  // The ground under the pointer moved dx, dy pixels.
  const pan = (dx: number, dy: number) => {
    const k = cam.distance / size().h;
    const sin = Math.sin(cam.yaw),
      cos = Math.cos(cam.yaw);
    cam.target[0] -= (dx * cos + dy * sin) * k;
    cam.target[2] -= (-dx * sin + dy * cos) * k;
  };
  // `scale` times closer round (x, y): the land there stays (zoomed, then moved back by what the zoom pushed it).
  const zoomAt = (scale: number, x: number, y: number) => {
    if (!Number.isFinite(scale) || scale <= 0) return;
    const { w, h } = size();
    const before = cam.distance;
    cam.distance = Math.min(first * range[1], Math.max(first * range[0], before / scale));
    const applied = before / cam.distance;
    pan((1 - applied) * (x - w / 2), (1 - applied) * (y - h / 2));
  };
  // Twisted `turn` radians clockwise round (x, y): the map turns with the fingers, the land there under them.
  const rotateAt = (turn: number, x: number, y: number) => {
    const { w, h } = size();
    cam.yaw += turn;
    const [fx, fy] = [x - w / 2, y - h / 2];
    const [tx, ty] = [fx * Math.cos(turn) - fy * Math.sin(turn), fx * Math.sin(turn) + fy * Math.cos(turn)];
    pan(fx - tx, fy - ty);
  };
  const tilt = (dy: number) => (cam.pitch = Math.min(1.5, Math.max(0.08, cam.pitch + dy * 0.004)));
  // A double tap's or click's zoom, gliding there.
  let glide: { left: number; x: number; y: number } | null = null;
  let glideFrame = 0;
  let last = 0;
  const glideTo = (scale: number, x: number, y: number) => {
    glide = { left: Math.log(scale), x, y };
    cancelAnimationFrame(glideFrame);
    last = performance.now();
    const step = (now: number) => {
      if (!glide) return;
      const dt = Math.min((now - last) / 1000, 0.1);
      last = now;
      const part = glide.left * (1 - Math.exp(-dt / 0.25));
      zoomAt(Math.exp(part), glide.x, glide.y);
      glide.left -= part;
      if (Math.abs(glide.left) > 1e-3) glideFrame = requestAnimationFrame(step);
      else glide = null;
    };
    glideFrame = requestAnimationFrame(step);
  };

  const at = (e: { clientX: number; clientY: number }) => {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const pointers = new Map<number, { x: number; y: number }>();
  // Two fingers: tipping the view, or moving, pinching and twisting the map, once they've moved enough to tell.
  let two: 'undecided' | 'tilt' | 'move' = 'undecided';
  let twoStart: { a: { x: number; y: number }; b: { x: number; y: number } } | null = null;
  // How far the two fingers have twisted since they went down: a twist alone tells a move from a tilt too.
  let twisted = 0;
  let twoDownAt = 0;
  let twoMoved = false;
  let lastTap = { t: 0, x: 0, y: 0 };
  let downAt = { t: 0, x: 0, y: 0 };
  const middle = () => {
    const [a, b] = [...pointers.values()] as [{ x: number; y: number }, { x: number; y: number }];
    return {
      a,
      b,
      x: (a.x + b.x) / 2,
      y: (a.y + b.y) / 2,
      apart: Math.hypot(a.x - b.x, a.y - b.y),
      angle: Math.atan2(b.y - a.y, b.x - a.x),
    };
  };

  canvas.style.touchAction = 'none';
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('pointerdown', (e) => {
    canvas.setPointerCapture(e.pointerId);
    glide = null;
    const p = at(e);
    pointers.set(e.pointerId, p);
    if (pointers.size === 1) downAt = { t: e.timeStamp, ...p };
    if (pointers.size === 2) {
      const m = middle();
      two = 'undecided';
      twoStart = { a: m.a, b: m.b };
      twoDownAt = e.timeStamp;
      twoMoved = false;
      twisted = 0;
    }
  });
  const up = (e: PointerEvent) => {
    if (!pointers.has(e.pointerId)) return;
    if (pointers.size === 2 && e.type === 'pointerup') {
      // Two fingers down and up again, without moving: further, gliding, round where they were.
      const m = middle();
      if (!twoMoved && e.timeStamp - twoDownAt < 300) glideTo(0.5, m.x, m.y);
    }
    if (pointers.size === 1 && e.type === 'pointerup' && e.pointerType !== 'mouse') {
      // A double tap: closer, gliding, round it (a mouse's double click is its own event).
      const p = at(e);
      const still = Math.hypot(p.x - downAt.x, p.y - downAt.y) < 10 && e.timeStamp - downAt.t < 300;
      if (still && e.timeStamp - lastTap.t < 300 && Math.hypot(p.x - lastTap.x, p.y - lastTap.y) < 30) {
        glideTo(2, p.x, p.y);
        lastTap = { t: 0, x: 0, y: 0 };
      } else if (still) {
        lastTap = { t: e.timeStamp, ...p };
      }
    }
    pointers.delete(e.pointerId);
    if (pointers.size < 2) twoStart = null;
  };
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', up);
  canvas.addEventListener('pointermove', (e) => {
    const prev = pointers.get(e.pointerId);
    if (!prev) return;
    const p = at(e);
    if (pointers.size === 2) {
      const before = middle();
      pointers.set(e.pointerId, p);
      const now = middle();
      let turn = now.angle - before.angle;
      if (turn > Math.PI) turn -= 2 * Math.PI;
      if (turn < -Math.PI) turn += 2 * Math.PI;
      twisted += turn;
      if (two === 'undecided' && twoStart) {
        const mx = now.x - (twoStart.a.x + twoStart.b.x) / 2;
        const my = now.y - (twoStart.a.y + twoStart.b.y) / 2;
        if (
          Math.abs(twisted) > 0.15 ||
          Math.hypot(mx, my) > 10 ||
          Math.abs(now.apart / Math.hypot(twoStart.a.x - twoStart.b.x, twoStart.a.y - twoStart.b.y) - 1) > 0.15
        ) {
          twoMoved = true;
          const apart = Math.hypot(twoStart.a.x - twoStart.b.x, twoStart.a.y - twoStart.b.y);
          const sideBySide = Math.abs(twoStart.a.y - twoStart.b.y) < Math.abs(twoStart.a.x - twoStart.b.x);
          two = Math.abs(my) > 2 * Math.abs(mx) && Math.abs(now.apart - apart) < apart * 0.15 && sideBySide ? 'tilt' : 'move';
        }
      }
      if (two === 'tilt') tilt(now.y - before.y);
      else if (two === 'move') {
        pan(now.x - before.x, now.y - before.y);
        if (before.apart > 0) zoomAt(now.apart / before.apart, now.x, now.y);
        rotateAt(turn, now.x, now.y);
      }
      return;
    }
    pointers.set(e.pointerId, p);
    const [dx, dy] = [p.x - prev.x, p.y - prev.y];
    if (e.pointerType === 'mouse' && (e.buttons === 2 || e.ctrlKey || e.altKey || e.shiftKey)) {
      // Turned round the middle and tipped, as a map's right-drag does.
      cam.yaw -= dx * 0.005;
      tilt(dy);
    } else {
      pan(dx, dy);
    }
  });
  canvas.addEventListener('dblclick', (e) => {
    const p = at(e);
    glideTo(2, p.x, p.y);
  });
  canvas.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      glide = null;
      const p = at(e);
      // A trackpad's pinch comes as a wheel with Ctrl held, in smaller steps.
      zoomAt(Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.002)), p.x, p.y);
    },
    { passive: false },
  );

  return { cam, matrices: (aspect: number) => cameraMatrices(cam, aspect) };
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
