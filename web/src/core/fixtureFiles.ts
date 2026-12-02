// For the fixture tests (fixtures.test.ts, ski/fixtures.test.ts): writing shared/fixtures when
// updating (npm run fixtures), else checking each file is still exactly what the core makes.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';

export const SHARED = join(__dirname, '../../../shared');
const UPDATE = process.env.UPDATE_FIXTURES === '1';

/** The bytes of an array, little-endian as the platforms all are. */
export const bytes = (a: Float32Array | Float64Array | Int32Array) => new Uint8Array(a.buffer, a.byteOffset, a.byteLength);

export const json = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`;

/** Writes the file when updating, otherwise checks it is still exactly this. */
export function keep(dir: string, name: string, content: string | Uint8Array) {
  const path = join(dir, name);
  const data = typeof content === 'string' ? new TextEncoder().encode(content) : content;
  if (UPDATE) {
    mkdirSync(dir, { recursive: true });
    writeFileSync(path, data);
    return;
  }
  expect(existsSync(path), `${path} is missing: run npm run fixtures`).toBe(true);
  const kept = new Uint8Array(readFileSync(path));
  if (typeof content === 'string') expect(new TextDecoder().decode(kept)).toBe(content);
  else expect(Buffer.compare(kept, data), `${path} differs: run npm run fixtures if that is meant`).toBe(0);
}

/** liftradar.eu as kept in shared/fixtures/inputs/ski: what is there, and a 404 for the rest. */
export function fixtureLiftradar(log: string[] = []): typeof fetch {
  const base = 'https://tiles.liftradar.eu/ski/v1/';
  return (async (input: string | URL | Request) => {
    const url = String(input);
    log.push(url);
    const path = url.startsWith(base) ? join(SHARED, 'fixtures/inputs/ski', new URL(url).pathname.replace('/ski/v1/', '')) : null;
    return path && existsSync(path) ? new Response(readFileSync(path)) : new Response('not found', { status: 404 });
  }) as typeof fetch;
}

/**
 * A recognised day as the core's tests hand it to the engine (tests/common day_of): the lifts ridden
 * only, without the resort's other lifts, which the lifts and props fixtures leave out.
 */
export function ridden<D extends { meta: { resort_lifts?: unknown } }>(day: D): D {
  const { resort_lifts: _, ...meta } = day.meta;
  return { ...day, meta };
}
