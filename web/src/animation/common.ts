// The day's data as the animation reads it, and coordinate and color helpers.

import * as d from 'typegpu/data';

// The route's shape is part of the engine's API, shared with the app.
export type { Day, DayMeta } from '../animation-api';

import type { DayMeta } from '../animation-api';

export const STATE_RUN = 0;
export const STATE_LIFT = 1;

/** Local "mercator metres" (the samples' x/y) <-> lng/lat. */
export function projection(meta: DayMeta) {
  return {
    toLngLat(x: number, y: number): [number, number] {
      const mx = meta.origin[0] + x / meta.unit_m;
      const my = meta.origin[1] + y / meta.unit_m;
      return [mx * 360 - 180, (Math.atan(Math.sinh(Math.PI * (1 - 2 * my))) * 180) / Math.PI];
    },
    toLocal(lng: number, lat: number): [number, number] {
      const s = Math.sin((lat * Math.PI) / 180);
      const mx = (lng + 180) / 360;
      const my = 0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI);
      return [(mx - meta.origin[0]) * meta.unit_m, (my - meta.origin[1]) * meta.unit_m];
    },
  };
}

export const SPEED_STOPS = [5, 15, 25, 35, 45, 60];

/** A hex color as [r, g, b], 0 to 1. */
export const rgb = (hex: string): [number, number, number] => {
  const n = parseInt(hex.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
};

export function hexToVec3(hex: string) {
  const n = parseInt(hex.slice(1), 16);
  return d.vec3f(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255);
}

/** Speed ramp packed for a uniform array: vec4 (r, g, b, km/h) per stop. */
export const speedRampData = (colors: string[]) => colors.map((hex, i) => d.vec4f(hexToVec3(hex), SPEED_STOPS[i]!));

/** Keep a canvas' pixel size in sync with its CSS size. Returns a function that stops it. */
export function autoResize(canvas: HTMLCanvasElement, onResize?: () => void) {
  const resize = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.round(canvas.clientWidth * dpr));
    canvas.height = Math.max(1, Math.round(canvas.clientHeight * dpr));
    onResize?.();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(canvas);
  resize();
  return () => observer.disconnect();
}

// OpenStreetMap's tiles: https://operations.osmfoundation.org/policies/tiles/ asks for visible credit,
// and only the tiles being looked at, never areas loaded ahead or saved for offline use.
export const MAP_TILES = 'https://tile.openstreetmap.org/{z}/{x}/{y}.png';
export const TERRAIN_TILES = 'https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png';
