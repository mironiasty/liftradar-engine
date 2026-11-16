// What the app sees of the animation engine (src/animation). The app imports it as '@animation'
// (tsconfig paths and the Vite alias point there): TypeScript checks the app against this file
// alone, and src/animation/player.ts is checked against it.

export type Activity = 'ski' | 'board' | 'bike' | 'run';

/**
 * A route as evenly timed samples, as src/core/prepare.ts builds it from a GPX file: vec4 (x, y, km/h,
 * state) per sample in `samples` (state 0 moving, 1 on a lift, -1 a recording gap), and the
 * altitude of each in `altitude`. x and y are mercator metres from `origin`.
 */
export interface DayMeta {
  /** Local date of the start, YYYY-MM-DD. */
  date: string;
  /** A bike ride or a run: one long run on the street map, with no lifts. None for skiing. */
  kind?: 'road' | 'mountain' | 'run';
  /** True when the file has no elevation: a ski route is then one long run. */
  one_run?: boolean;
  /** Lifts, riders and trees against the mountain, instead of the engine's default. */
  figure_scale?: number;
  /** The local clock's offset from UTC, in seconds. */
  utc_offset_s: number;
  /** Mercator 0..1 of local (0, 0). */
  origin: [number, number];
  /** Local units per mercator unit. */
  unit_m: number;
  sample_s: number;
  samples: number;
  /** One activity per recording: its first sample, how many, and its local time of day in seconds. */
  activities: { offset: number; count: number; start_tod: number }[];
  /** The lifts recognised on the map (src/core/ski/). Rides without one are chairlifts along the route. */
  lifts?: RecognisedLift[];
  /** The resort's other lifts, nobody rode (src/core/ski/): standing where the map has them, cut at the land's edge. */
  resort_lifts?: ResortLift[];
  /** The resort's downhill pistes around the route (src/core/ski/), painted on the snow. */
  pistes?: Piste[];
}

/** A piste's colour on the signs: its difficulty in its country's convention (orange: freeride). */
export type PisteColour = 'green' | 'blue' | 'red' | 'black' | 'orange';

/**
 * A downhill piste, in the samples' units (local mercator metres from `origin`): a line along it, or
 * the area it covers, as outer rings.
 */
export interface Piste {
  colour: PisteColour;
  /** A harder piste that runs along this one here (a stretch two pistes share): its edges. */
  also?: PisteColour;
  line?: [number, number][];
  areas?: [number, number][][];
}

/** The kinds of lift the engine has models for. */
/**
 * As the core numbers them: a platter is a button lift, a J-bar half a T-bar, a carpet a conveyor belt,
 * a tram an aerial tramway (two cabins shuttling), a funicular one (or a railway) on a track.
 */
export type LiftKind = 'chair' | 'gondola' | 'tbar' | 'platter' | 'jbar' | 'ropetow' | 'carpet' | 'tram' | 'funicular';

/**
 * What the map says a lift is, beyond the kind it's drawn as (the core's LiftFacts): OpenSkiData's
 * type, its seats, a bubble, a tunnel, and its speed in m/s from the map's ride time. Unset where the map doesn't say.
 */
export interface LiftFacts {
  type?: string;
  seats?: number;
  bubble?: boolean;
  tunnel?: boolean;
  speed?: number;
  /** People an hour. */
  capacity?: number;
}

/** A lift of the day's resort that no ride went up: its kind, id and line, as RecognisedLift's. */
export interface ResortLift extends LiftFacts {
  kind: LiftKind;
  id: string;
  /** Bottom station first, in the samples' units. */
  line: [[number, number], [number, number]];
  /** A funicular's or railway's whole line, bottom first, where it bends. */
  path?: [number, number][];
}

/** A ride on a lift found on the map: its samples, the lift's kind, and the lift itself. */
export interface RecognisedLift extends LiftFacts {
  /** The ride's first and last sample. */
  from: number;
  to: number;
  kind: LiftKind;
  /** The lift's own id: rides with the same one are the same lift, and different ones never are. */
  id: string;
  /**
   * Its line on the map, bottom station first, in the samples' units (local mercator metres from
   * `origin`). The lift runs along it, between where its rides begin and end.
   */
  line: [[number, number], [number, number]];
  /** A funicular's or railway's whole line, bottom first, where it bends. */
  path?: [number, number][];
}

export interface Day {
  meta: DayMeta;
  samples: Float32Array;
  altitude: Float32Array;
}

/** Played at a multiple of real time, or fitted into a set length. */
export type PlayerPace = { kind: 'speed'; factor: number } | { kind: 'fixed'; seconds: number };

/** What the preview is doing: loading, playing, or why it can't. */
export type PlayerStatus = 'terrain' | 'map' | 'ready' | { error: 'webgpu' | 'tiles' | 'no-runs' | 'failed'; detail?: string };

export interface PlayerFrame {
  /** Seconds into the animation, and its whole length. */
  clipS: number;
  totalS: number;
  /** How much of the route is behind the rider, 0 to 1. */
  doneFraction: number;
  /** How much of the day's time is behind the rider, 0 to 1: the x of the elevation profile (rideStats). */
  dayFraction: number;
  /** The day's sample the rider is at. */
  sample: number;
  playing: boolean;
}

/**
 * How the world looks: the cartoon one, or the fantasy map, with its own lift, figures and props.
 * 'realistic' is winter mountains lit as in nature (docs/realistic-plan.md), for ski days only: a ride
 * shows it as cartoon.
 */
export type MapStyle = 'cartoon' | 'fantasy' | 'realistic';

/** Trees and houses: solid models, or the older flat cartoons facing the camera. */
export type PropLook = 'flat' | 'solid';

export interface PlayerOptions {
  activity: Activity;
  pace: PlayerPace;
  /** Solid unless asked. Flat ones are cartoon only. */
  props?: PropLook;
  /** Cartoon unless asked. */
  map?: MapStyle;
  /** How close the 30 s / 45 s camera comes (an experiment); unset values keep the planned shots. */
  shot?: ShotTuning;
  onStatus(status: PlayerStatus): void;
  onFrame(frame: PlayerFrame): void;
}

export interface Player {
  setPace(pace: PlayerPace): void;
  /** Another 30 s / 45 s camera, without reloading anything. */
  setShot(shot: ShotTuning): void;
  play(): void;
  pause(): void;
  readonly playing: boolean;
  /** Jump to a point of the animation, 0 to 1. */
  seek(fraction: number): void;
  /** Jump to a point of the day's time, 0 to 1: where the elevation profile was clicked. */
  seekDay(fraction: number): void;
  /** Stops drawing and frees the GPU. The canvas can't be used again. */
  destroy(): void;
}

/**
 * The 30 s / 45 s camera stands back as far as the larger of two needs: the part of the day's own
 * distance (`zoom` times it, 1 as planned), and keeping where you are `reachS` seconds either way
 * within `frame` of its distance from the middle of the picture.
 */
export interface ShotTuning {
  zoom?: number;
  reachS?: number;
  frame?: number;
}

export interface RecorderOptions {
  activity: Activity;
  pace: PlayerPace;
  props?: PropLook;
  map?: MapStyle;
  shot?: ShotTuning;
  /** The video's size in pixels. */
  width: number;
  height: number;
  /** Loading and errors, as for the preview; 'ready' once `draw` can be called. */
  onStatus(status: PlayerStatus): void;
  /** Keep each drawn frame's pixels for `pixels()` (golden frames; a headless browser can't show the canvas). */
  keepPixels?: boolean;
}

export interface Recorder {
  /**
   * Draws the frame `seconds` into the animation on the canvas and says where it is. Call it with
   * times from 0 upwards, the canvas then holds the frame until the next call.
   */
  draw(seconds: number): PlayerFrame;
  /**
   * Moves on to `seconds` as `draw` does, without drawing: for a single frame late in the
   * animation, reached as the video reaches it (the camera glides into its shots over many frames).
   */
  advance(seconds: number): PlayerFrame;
  /** Resolves once the GPU has finished drawing every frame asked for so far. */
  settled(): Promise<void>;
  /** The last frame drawn, as RGBA, when made with `keepPixels`. */
  pixels(): Promise<ImageData>;
  /** Frees the GPU. The canvas can't be used again. */
  destroy(): void;
}

/** Draws the animation frame by frame on `canvas`, for a video. It loads the terrain first. */
export function createRecorder(canvas: HTMLCanvasElement, day: Day, options: RecorderOptions): Recorder;

/** Starts the live preview on `canvas`. It loads the terrain first, reporting through `onStatus`. */
export function createPlayer(canvas: HTMLCanvasElement, day: Day, options: PlayerOptions): Player;
