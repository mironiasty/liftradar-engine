import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseGpx, type TrackPoint } from '../gpx';
import { prepare } from '../prepare';
import { liftKind, pisteColour, recognise, tilesFor, withPistes } from '.';

// liftradar.eu's tile 10/568/350 (Kasprowy Wierch and Nosal, Zakopane), cut down to those two
// resorts' areas and lifts, without the runs.
const TILE = readFileSync(join(__dirname, 'fixtures/ski-tile-10-568-350.json'), 'utf8');

/** liftradar.eu as far as the tests go: the meta, the one tile, and a 404 for every other. */
function liftradar(log: string[] = []): typeof fetch {
  return (async (input: string | URL | Request) => {
    const url = String(input);
    log.push(url);
    if (url.endsWith('/ski/v1/meta.json')) return new Response(JSON.stringify({ build: 'b1', attribution: 'OpenSkiData' }));
    if (url.includes('/ski/v1/10/568/350.json')) return new Response(TILE);
    return new Response('not found', { status: 404 });
  }) as typeof fetch;
}

const offline = (async () => {
  throw new TypeError('Failed to fetch');
}) as unknown as typeof fetch;

type At = [number, number, number]; // lon, lat, elevation

/** A straight leg from a to b over `seconds`, a point every 5 s, wandering `wiggleM` either side. */
function leg(points: TrackPoint[], a: At, b: At, seconds: number, wiggleM = 0) {
  const t0 = points[points.length - 1]!.time!;
  const n = Math.max(2, Math.round(seconds / 5));
  for (let k = 1; k <= n; k++) {
    const f = k / n;
    const w = (Math.sin(k * 1.7) * wiggleM) / 111_320;
    points.push({
      lon: a[0] + (b[0] - a[0]) * f + w,
      lat: a[1] + (b[1] - a[1]) * f + w,
      ele: a[2] + (b[2] - a[2]) * f,
      time: t0 + seconds * f,
    });
  }
}

const start = (at: At): TrackPoint[] => [{ lon: at[0], lat: at[1], ele: at[2], time: 1_770_000_000 }];

// The stations of three lifts in the tile.
const GASIENICOWA: [At, At] = [
  [19.99706, 49.23622, 1605],
  [19.98289, 49.23265, 1951],
]; // chairlift
const GORYCZKOWA: [At, At] = [
  [19.96941, 49.2449, 1354],
  [19.98099, 49.23247, 1958],
]; // chairlift
const DRAG: [At, At] = [
  [19.9657, 49.25876, 1198],
  [19.96177, 49.25678, 1274],
]; // drag lift

/** A morning at Kasprowy: Gąsienicowa twice, Goryczkowa, then the drag lift lower down. */
function kasprowyDay(): TrackPoint[] {
  const points = start(GASIENICOWA[0]);
  leg(points, ...GASIENICOWA, 480, 12);
  leg(points, GASIENICOWA[1], [19.99, 49.238, 1700], 300, 30);
  leg(points, [19.99, 49.238, 1700], GASIENICOWA[0], 60, 10);
  leg(points, ...GASIENICOWA, 480, 12);
  leg(points, GASIENICOWA[1], GORYCZKOWA[0], 400, 40);
  leg(points, ...GORYCZKOWA, 900, 15);
  leg(points, GORYCZKOWA[1], DRAG[0], 900, 40);
  leg(points, ...DRAG, 140, 8);
  return points;
}

describe('liftKind', () => {
  it('gives each OpenSkiData lift type a model', () => {
    expect(['chair_lift', 'gondola', 'cable_car', 'mixed_lift'].map(liftKind)).toEqual(['chair', 'gondola', 'tram', 'gondola']);
    expect(['t-bar', 'drag_lift', 'j-bar', 'platter', 'rope_tow', 'magic_carpet'].map(liftKind)).toEqual([
      'tbar',
      'tbar',
      'jbar',
      'platter',
      'ropetow',
      'carpet',
    ]);
    expect(['funicular', 'railway', undefined].map(liftKind)).toEqual(['funicular', 'funicular', 'chair']);
  });
});

describe('pisteColour', () => {
  const colours = (conv?: 'north_america' | 'japan') =>
    ['novice', 'easy', 'intermediate', 'advanced', 'expert', 'freeride', 'extreme', undefined].map((difficulty) =>
      pisteColour({ difficulty, conv }),
    );
  it("gives each difficulty its sign's colour, in each convention", () => {
    expect(colours()).toEqual(['green', 'blue', 'red', 'black', 'black', 'orange', 'orange', null]);
    expect(colours('north_america')).toEqual(['green', 'green', 'blue', 'black', 'black', 'orange', 'orange', null]);
    expect(colours('japan')).toEqual(['green', 'green', 'red', 'black', 'black', 'orange', 'orange', null]);
  });
});

describe('tilesFor', () => {
  it('takes the tile under a ski day', () => {
    expect(tilesFor(prepare(kasprowyDay(), 'ski'))).toEqual([[568, 350]]);
  });

  it('takes none for a route far bigger than a ski day', () => {
    const points = start([19.9, 49.2, 1000]);
    leg(points, [19.9, 49.2, 1000], [21.9, 50.9, 200], 36_000);
    expect(tilesFor(prepare(points, 'ski'))).toEqual([]);
  });
});

describe('recognise', () => {
  it('finds each lift ridden, its kind, and the resort by its liftradar name', async () => {
    const log: string[] = [];
    const { day, rides, resort, attribution } = await recognise(prepare(kasprowyDay(), 'ski'), liftradar(log));
    expect(rides.map((r) => r.lift.osm)).toEqual(['way/32130815', 'way/32130815', 'way/241576428', 'way/274723583']);
    expect(day.meta.lifts?.map((l) => [l.kind, l.id])).toEqual([
      ['chair', 'way/32130815'],
      ['chair', 'way/32130815'],
      ['chair', 'way/241576428'],
      ['tbar', 'way/274723583'],
    ]);
    expect(resort).toEqual({
      name: 'Kasprowy Wierch',
      lr: 'pl/kasprowy-wierch',
      url: 'https://liftradar.eu/resort.html?r=pl/kasprowy-wierch',
    });
    expect(attribution).toBe('OpenSkiData');
    expect(log.some((url) => url.endsWith('/ski/v1/10/568/350.json?b=b1'))).toBe(true);
  });

  it("puts a lift's stations in the samples' units, bottom first", async () => {
    const { day } = await recognise(prepare(kasprowyDay(), 'ski'), liftradar());
    const first = day.meta.lifts![0]!;
    // The ride starts at the bottom station, the day's first sample.
    expect(Math.hypot(first.line[0][0] - day.samples[0]!, first.line[0][1] - day.samples[1]!)).toBeLessThan(20);
    expect(first.from).toBe(0);
  });

  it("puts the lift's flat start and end on the ride too, but not the queue", async () => {
    // Queue at the bottom station for a minute, then up Gąsienicowa: its first and last 30% barely
    // climb, too slowly to tell from skiing by height alone.
    const [bottom, top] = GASIENICOWA;
    const along = (f: number, ele: number): At => [bottom[0] + (top[0] - bottom[0]) * f, bottom[1] + (top[1] - bottom[1]) * f, ele];
    const points = start(bottom);
    leg(points, bottom, bottom, 60);
    leg(points, bottom, along(0.3, 1615), 150, 2);
    leg(points, along(0.3, 1615), along(0.7, 1935), 200, 2);
    leg(points, along(0.7, 1935), along(1, 1945), 150, 2);
    leg(points, top, [19.99, 49.238, 1700], 300, 30);
    const day = prepare(points, 'ski');
    const { rides, day: played } = await recognise(day, liftradar());
    expect(rides).toHaveLength(1);
    const [ride] = rides;
    const at = (t: number) => Math.round(t / day.meta.sample_s);
    // From where the queue ends (60 s in) to the top (560 s), give or take a sample.
    expect(Math.abs(ride!.from - at(60))).toBeLessThanOrEqual(2);
    expect(Math.abs(ride!.to - at(560))).toBeLessThanOrEqual(2);
    const states = Array.from({ length: played.meta.samples }, (_, i) => played.samples[i * 4 + 3]);
    expect(states.slice(ride!.from, ride!.to + 1).every((s) => s === 1)).toBe(true);
    expect(states[at(30)]).toBe(0); // still queueing
  });

  it("makes a double T-bar's two tracks one lift, but not a neighbour 60 m away", async () => {
    const east = (m: number) => m / (111_320 * Math.cos((49.25 * Math.PI) / 180));
    const track = (dx: number): [At, At] => [
      [19.96 + east(dx), 49.25, 1200],
      [19.96 + east(dx), 49.255, 1350],
    ];
    const [a, b, c] = [track(0), track(10), track(60)];
    const tile = {
      v: 1,
      areas: [{ name: 'Twins', p: [19.96, 49.25] }],
      lifts: [a, b, c].map((line, k) => ({ type: 't-bar', name: `T${k + 1}`, osm: `way/${k + 1}`, areas: [0], c: line })),
      runs: [],
    };
    const fetcher = (async (input: string | URL | Request) =>
      String(input).endsWith('meta.json')
        ? new Response(JSON.stringify({ build: 'b1', attribution: 'x' }))
        : String(input).includes('/10/568/350.json')
          ? new Response(JSON.stringify(tile))
          : new Response('', { status: 404 })) as typeof fetch;
    // Up each, then down beside it, back to the next one's bottom.
    const points = start(a[0]);
    for (const [bottom, top] of [a, b, c]) {
      const last = points[points.length - 1]!;
      if (points.length > 1) leg(points, [last.lon, last.lat, last.ele!], bottom, 240, 5);
      leg(points, bottom, top, 300, 1);
      leg(points, top, [top[0] + east(200), 49.2525, 1275], 120, 5);
    }
    const { rides, day } = await recognise(prepare(points, 'ski'), fetcher);
    expect(rides.map((r) => r.lift.name)).toEqual(['T1', 'T2', 'T3']);
    const lifts = day.meta.lifts!;
    expect(lifts.map((l) => l.id)).toEqual(['way/1', 'way/1', 'way/3']);
    expect(lifts[1]!.line).toEqual(lifts[0]!.line); // between the twins
    expect(lifts[2]!.line).not.toEqual(lifts[0]!.line);
  });

  it("brings the day's downhill pistes, in the samples' units", async () => {
    const base = JSON.parse(TILE);
    const tile = {
      ...base,
      runs: [
        { uses: ['downhill'], difficulty: 'intermediate', c: [GASIENICOWA[1].slice(0, 2), GASIENICOWA[0].slice(0, 2)] },
        {
          uses: ['downhill'],
          difficulty: 'easy',
          poly: [
            [
              [19.99, 49.235],
              [19.995, 49.235],
              [19.995, 49.238],
              [19.99, 49.235],
            ],
          ],
        },
        {
          uses: ['nordic'],
          difficulty: 'easy',
          c: [
            [19.99, 49.235],
            [19.995, 49.236],
          ],
        }, // not downhill
        {
          uses: ['downhill'],
          c: [
            [19.99, 49.235],
            [19.995, 49.236],
          ],
        }, // no difficulty
        {
          uses: ['downhill'],
          difficulty: 'advanced',
          c: [
            [20.4, 49.2],
            [20.41, 49.21],
          ],
        }, // 30 km away
      ],
    };
    const fetcher = (async (input: string | URL | Request) =>
      String(input).endsWith('meta.json')
        ? new Response(JSON.stringify({ build: 'b1', attribution: 'x' }))
        : String(input).includes('/10/568/350.json')
          ? new Response(JSON.stringify(tile))
          : new Response('', { status: 404 })) as typeof fetch;
    const { day } = await recognise(prepare(kasprowyDay(), 'ski'), fetcher);
    const pistes = day.meta.pistes!;
    expect(pistes.map((p) => [p.colour, p.line ? 'line' : 'area'])).toEqual([
      ['red', 'line'],
      ['blue', 'area'],
    ]);
    // The red one runs down Gąsienicowa: from its top to the day's first sample, its bottom.
    const end = pistes[0]!.line!.at(-1)!;
    expect(Math.hypot(end[0] - day.samples[0]!, end[1] - day.samples[1]!)).toBeLessThan(20);
  });

  it('keeps every piece of a piste cut where it shares a stretch, and edges that stretch in the harder colour', async () => {
    // Black 19 down Gąsienicowa, sharing its middle with red 22: OpenSkiData's three runs, two of
    // them pieces of one way, and the shared one numbered for both and red.
    const [top, bottom] = [GASIENICOWA[1].slice(0, 2), GASIENICOWA[0].slice(0, 2)];
    const at = (f: number) => [top[0]! + (bottom[0]! - top[0]!) * f, top[1]! + (bottom[1]! - top[1]!) * f];
    const tile = {
      ...JSON.parse(TILE),
      runs: [
        { uses: ['downhill'], difficulty: 'advanced', ref: '19', osm: 'way/1', c: [at(0), at(0.3)] },
        { uses: ['downhill'], difficulty: 'intermediate', ref: '22, 19', osm: 'way/2', c: [at(0.3), at(0.6)] },
        { uses: ['downhill'], difficulty: 'advanced', ref: '19', osm: 'way/1', c: [at(0.6), at(1)] },
        { uses: ['downhill'], difficulty: 'intermediate', ref: '22', osm: 'way/3', c: [at(0.6), [19.999, 49.234]] },
      ],
    };
    const fetcher = (async (input: string | URL | Request) =>
      String(input).endsWith('meta.json')
        ? new Response(JSON.stringify({ build: 'b1', attribution: 'x' }))
        : String(input).includes('/10/568/350.json')
          ? new Response(JSON.stringify(tile))
          : new Response('', { status: 404 })) as typeof fetch;
    const { day } = await recognise(prepare(kasprowyDay(), 'ski'), fetcher);
    expect(day.meta.pistes!.map((p) => [p.colour, p.also ?? null])).toEqual([
      ['black', null],
      ['red', 'black'],
      ['black', null],
      ['red', null],
    ]);
  });

  it('names the piste of each stretch of a descent, and sums the day by colour', async () => {
    // Up Gąsienicowa, then down a red piste mapped in two pieces, across a blue one, and off the
    // pistes to the bottom.
    const [bottom, top] = GASIENICOWA;
    const east = (m: number) => m / (111_320 * Math.cos((49.23 * Math.PI) / 180));
    const north = (m: number) => m / 111_320;
    const mid: At = [top[0] + east(300), top[1] + north(300), 1800];
    const low: At = [mid[0] + east(300), mid[1] + north(300), 1700];
    const tile = {
      ...JSON.parse(TILE),
      runs: [
        { uses: ['downhill'], difficulty: 'intermediate', name: 'Dolina', ref: '5', c: [top.slice(0, 2), mid.slice(0, 2)] },
        { uses: ['downhill'], difficulty: 'intermediate', name: 'Dolina', ref: '5', c: [mid.slice(0, 2), low.slice(0, 2)] },
        // A blue piste across the red one: 40 m wide, 600 m long, two thirds of the way down it.
        {
          uses: ['downhill'],
          difficulty: 'easy',
          poly: [
            [
              [-20, -300],
              [20, -300],
              [20, 300],
              [-20, 300],
              [-20, -300],
            ].map(([dx, dy]) => [mid[0] + east(200 + dx!), mid[1] + north(200 + dy!)]),
          ],
        },
      ],
    };
    const fetcher = (async (input: string | URL | Request) =>
      String(input).endsWith('meta.json')
        ? new Response(JSON.stringify({ build: 'b1', attribution: 'x' }))
        : String(input).includes('/10/568/350.json')
          ? new Response(JSON.stringify(tile))
          : new Response('', { status: 404 })) as typeof fetch;
    const points = start(bottom);
    leg(points, bottom, top, 480, 5);
    leg(points, top, mid, 90, 5);
    leg(points, mid, low, 90, 5);
    leg(points, low, [low[0] + east(600), low[1] - north(200), 1600], 90, 5); // off the pistes
    const { descents } = await recognise(prepare(points, 'ski'), fetcher);
    // The red piste in one stretch (the blue one is crossed too briefly to count), then off it.
    const [red, off] = descents!.stretches;
    expect(descents!.stretches.map((s) => [s.colour, s.run?.ref ?? null])).toEqual([
      ['red', '5'],
      [null, null],
    ]);
    expect(red!.metres).toBeGreaterThan(800); // its two pieces, about 850 m
    expect(red!.metres).toBeLessThan(950);
    expect(off!.metres).toBeGreaterThan(500);
    expect(descents!.metres).toMatchObject({ red: red!.metres, off: off!.metres, blue: 0 });
  });

  it('leaves a climb on no lift of the map unmatched', async () => {
    // Straight up the Gąsienicowa line's altitudes, but 400 m to the east of it.
    const east = 400 / (111_320 * Math.cos((49.23 * Math.PI) / 180));
    const [a, b] = GASIENICOWA.map(([lon, lat, ele]) => [lon + east, lat, ele] as At);
    const points = start(a!);
    leg(points, a!, b!, 480, 5);
    const { rides, day } = await recognise(prepare(points, 'ski'), liftradar());
    expect(rides).toEqual([]);
    expect(day.meta.lifts).toBeUndefined();
  });

  it("names the resort by the day's highest point when no lift is recognised", async () => {
    const text = readFileSync(join(__dirname, '../../../../shared/samples/kasprowy-zjazd.gpx'), 'utf8');
    const { rides, resort } = await recognise(prepare(parseGpx(text, 'kasprowy-zjazd.gpx').points, 'ski'), liftradar());
    expect(rides).toEqual([]);
    expect(resort?.name).toBe('Kasprowy Wierch');
  });

  it('plays the day as before when liftradar.eu cannot be reached', async () => {
    const day = prepare(kasprowyDay(), 'ski');
    const result = await recognise(day, offline);
    expect(result).toEqual({ day, rides: [], resort: null, descents: null, attribution: null });
  });

  it('plays the day as before where the tiles have nothing', async () => {
    const empty = (async (input: string | URL | Request) =>
      String(input).endsWith('meta.json')
        ? new Response(JSON.stringify({ build: 'b1', attribution: 'x' }))
        : new Response('not found', { status: 404 })) as typeof fetch;
    const result = await recognise(prepare(kasprowyDay(), 'ski'), empty);
    expect(result.rides).toEqual([]);
    expect(result.resort).toBeNull();
    expect(result.attribution).toBeNull();
  });

  it("doesn't look for lifts on a bike ride", async () => {
    const log: string[] = [];
    const result = await recognise(prepare(kasprowyDay(), 'bike'), liftradar(log));
    expect(result.resort).toBeNull();
    expect(log).toEqual([]);
  });
});

describe('withPistes', () => {
  it('leaves the pistes out of the day only when they are hidden', () => {
    const day = { meta: { pistes: [] }, samples: new Float32Array() } as never as Parameters<typeof withPistes>[0];
    expect(withPistes(day, true)).toBe(day);
    expect(withPistes(day, false).meta).not.toHaveProperty('pistes');
    expect(day.meta).toHaveProperty('pistes'); // the day itself is kept as it was
  });
});
