// What liftradar.eu's ski tiles hold, and what a ski day is recognised as: the shapes the Rust
// core (core/trailrider-core/src/ski/types.rs) hands the web app.

import type { Day, PisteColour } from '../../animation-api';

type Position = [number, number] | [number, number, number];

/** A ski area as a tile has it. */
export interface SkiArea {
  name?: string;
  /** The liftradar resort most of its lifts belong to. */
  lr?: { id: string; name: string };
  osm?: string;
  /** A point in it, [lon, lat]. */
  p: [number, number];
  /** Outer rings, [lon, lat]. */
  outline?: [number, number][][];
}

/** A lift as a tile has it, with its areas resolved. */
export interface SkiLift {
  type?: string;
  name?: string;
  ref?: string;
  osm?: string;
  /** The liftradar resort, <country>/<id>. */
  lr?: string;
  areas: SkiArea[];
  /** Bottom station first: [lon, lat, elevation]. */
  c: Position[];
  /** Seats a chair, places a cabin. */
  occupancy?: number;
  /** People an hour. */
  capacity?: number;
  /** The ride, in seconds. */
  duration?: number;
  bubble?: boolean;
  tunnel?: boolean;
}

/** A piste or trail as a tile has it: a line, or an area's rings. */
export interface SkiRun {
  uses?: string[];
  difficulty?: string;
  /** The colour convention of `difficulty`, when not Europe's. */
  conv?: 'north_america' | 'japan';
  name?: string;
  /** Its number on the signs. */
  ref?: string;
  osm?: string;
  /** The liftradar resort, <country>/<id>. */
  lr?: string;
  c?: [number, number][];
  poly?: [number, number][][];
}

export interface SkiData {
  lifts: SkiLift[];
  areas: SkiArea[];
  runs: SkiRun[];
  attribution: string;
}

/** Where the day was: liftradar's resort when there is one, or OpenSkiData's area. */
export interface Resort {
  name: string;
  /** liftradar's id, <country>/<id>, and its page there. */
  lr?: string;
  url?: string;
}

/** A ride matched to a lift on the map. */
export interface LiftRide {
  from: number;
  to: number;
  lift: SkiLift;
}

/** A stretch of a descent: on one piste, or off them (null), and how far. */
export interface DescentStretch {
  from: number;
  to: number;
  run: SkiRun | null;
  colour: PisteColour | null;
  metres: number;
}

/** The day's descents piste by piste, and how far it went on each colour and off the pistes. */
export interface Descents {
  stretches: DescentStretch[];
  metres: Record<PisteColour | 'off', number>;
  /** The stretch each sample is in, -1 off any descent (on a lift, a gap). */
  stretchAt: Int32Array;
}

export interface Recognised {
  /** The day, with each recognised ride's lift in meta.lifts. */
  day: Day;
  rides: LiftRide[];
  resort: Resort | null;
  /** Null when there are no pistes around. */
  descents: Descents | null;
  attribution: string | null;
}
