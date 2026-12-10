// What draws the figures of the day. main.ts works out where everything is; a stage draws it:
// sprites.ts the flat ones (trees, houses, cyclists), meshes.ts the solid lift, trees and houses, and rig.ts the figures.

import type { TgpuRoot } from 'typegpu';
import type * as d from 'typegpu/data';
import type { ModelName } from './models.ts';
import type { ModelLookValue } from './realistic.ts';

export type Vec3 = readonly [number, number, number];

export type Pylon = { foot: Vec3; top: Vec3; side: Vec3; yaw: number; pitch?: number }; // side: half the way to a cable; pitch: a magic carpet's belt up the slope
export type Station = { at: Vec3; yaw: number; pitch?: number; middle?: boolean; variant?: number; status?: number }; // middle: two lifts meet here; variant: which of its kind's; status: its lift's, 0 none, 1 open, 2 closed, 3 in preparation
/** A model standing on its own on a resort's land (the core's lift_scene::Mark), facing (+z) `yaw`. */
/** A model standing on its own; `pitch`, `stretch`, `size`, `status` as an Instance's (meshes.ts). */
export type Mark = { at: Vec3; yaw: number; model: ModelName; pitch?: number; stretch?: number; size?: number; status?: number };
export type Pine = { foot: Vec3; size: number; house?: boolean; shade?: number; yaw?: number }; // or a house, with its roof shade, 0 to 1, and its own turn if it has one
/** The kinds of lift there are models for (meshes.ts LIFT_KITS). */
export type LiftType = 'chair' | 'gondola' | 'tbar' | 'platter' | 'jbar' | 'ropetow' | 'carpet' | 'tram' | 'funicular';

/** What every draw needs. `scale` is how much cartoon figures grow as the camera comes closer. */
export type FigureFrame = {
  viewProj: d.m4x4f;
  viewPx: d.v2f;
  eye: d.v3f;
  sunDir: d.v3f;
  sunColor: d.v3f;
  scale: number;
  time?: number; // time: real seconds
  /** How the solid models are lit; cartoon when unset (realistic.ts). */
  look?: ModelLookValue;
};

export type Stage = {
  clear(): void; // forget the moving figures, before placing this frame's
  // stretch: how much further down a T-bar reaches, in model units, to where the snow is. kind: which
  // lift's chair, where a stage has several kinds (createLiftsStage); a chair when unset.
  chair(place: { at: Vec3; yaw: number; pitch: number; occupied: boolean; stretch?: number; kind?: LiftType; variant?: number }): void;
  // yaw: the skis (or board, bike, feet); body: the upper body, which turns less; day: which of a
  // trip's days; phase: where a pedalling or running figure is in its cycle, in radians.
  skier(place: {
    at: Vec3;
    yaw: number;
    body: number;
    pitch: number;
    lean: number;
    crouch: number;
    tint: Vec3;
    day?: number;
    phase?: number;
  }): void;
  layers(
    root: TgpuRoot,
    depthFormat: GPUTextureFormat,
  ): {
    drawFixed(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView): void; // stations, pylons
    drawTrees(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView): void;
    drawMoving(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView): void; // chairs, skiers
  };
};
