// Cutting ski days into individual downhill runs (used by the race views).

import { type DayMeta, STATE_LIFT, STATE_RUN } from './common.ts';

export type Ghost = DayMeta['activities'][number];

// What counts as one downhill run.
const MOVING_KMH = 5; // slower is standing around
const MAX_STOP_S = 60; // a longer stop (a hut, a long wait) ends a piece of run...
const MIN_RUN_S = 30;
const MIN_DROP_M = 80;
// ...but the next piece continues the same run when it goes on downhill from where you stopped.
const JOIN_TOLERANCE_M = 10; // barometer noise: it may start this much higher
const JOIN_MIN_DROP_M = 20; // it must itself go downhill (shuffling in a lift queue does not)
const JOIN_MAX_PAUSE_S = 600; // a longer break (lunch at a hut) starts a new run

export const STATE_HIDDEN = -1; // a recording gap

/**
 * Cut every day into downhill runs: stretches skied without lifts, trimmed to when you were
 * actually moving, that drop at least MIN_DROP_M. A stop or recording gap splits the descent
 * into pieces; consecutive pieces are joined back into one run when no lift was taken between
 * them and the later piece starts no higher than the earlier one ended and goes on downhill.
 */
export function splitRuns(meta: DayMeta, s: Float32Array, altitude: Float32Array): Ghost[] {
  const runs: Ghost[] = [];
  const maxStop = Math.round(MAX_STOP_S / meta.sample_s);
  const moving = (i: number) => s[i * 4 + 3] === STATE_RUN && s[i * 4 + 2]! >= MOVING_KMH;

  for (const a of meta.activities) {
    const end = a.offset + a.count;
    // Pieces of descent: from the first moving sample, through short stops, to the last moving one.
    const pieces: { first: number; last: number }[] = [];
    let i = a.offset;
    while (i < end) {
      if (!moving(i)) {
        i++;
        continue;
      }
      let last = i,
        j = i + 1;
      while (j < end && s[j * 4 + 3] === STATE_RUN && j - last <= maxStop) {
        if (moving(j)) last = j;
        j++;
      }
      pieces.push({ first: i, last });
      i = last + 1;
    }

    const continues = (prev: { last: number }, next: { first: number; last: number }) => {
      if ((next.first - prev.last) * meta.sample_s > JOIN_MAX_PAUSE_S) return false;
      for (let k = prev.last + 1; k < next.first; k++) if (s[k * 4 + 3] === STATE_LIFT) return false;
      return (
        altitude[next.first]! <= altitude[prev.last]! + JOIN_TOLERANCE_M && altitude[next.first]! - altitude[next.last]! >= JOIN_MIN_DROP_M
      );
    };
    const joined: { first: number; last: number }[] = [];
    for (const piece of pieces) {
      const prev = joined.at(-1);
      if (prev && continues(prev, piece)) prev.last = piece.last;
      else joined.push({ ...piece });
    }

    for (const { first, last } of joined) {
      const count = last - first + 1;
      if (count * meta.sample_s >= MIN_RUN_S && altitude[first]! - altitude[last]! >= MIN_DROP_M) {
        runs.push({ offset: first, count, start_tod: a.start_tod + (first - a.offset) * meta.sample_s });
      }
    }
  }
  return runs;
}

/**
 * A joined run can span a recording gap, where the samples keep the last recorded position.
 * Views that draw every sample (rather than hiding gaps) call this on their own copy of the
 * samples to move the ghost along a straight line across the gap instead of freezing and jumping.
 */
export function bridgeGaps(s: Float32Array, runs: Ghost[]) {
  for (const r of runs) {
    const end = r.offset + r.count;
    for (let i = r.offset; i < end; i++) {
      if (s[i * 4 + 3] !== STATE_HIDDEN) continue;
      let j = i;
      while (j + 1 < end && s[(j + 1) * 4 + 3] === STATE_HIDDEN) j++;
      const before = i - 1,
        after = j + 1; // runs start and end on moving samples, so both exist
      for (let k = i; k <= j; k++) {
        const f = (k - before) / (after - before);
        s[k * 4] = s[before * 4]! + (s[after * 4]! - s[before * 4]!) * f;
        s[k * 4 + 1] = s[before * 4 + 1]! + (s[after * 4 + 1]! - s[before * 4 + 1]!) * f;
        s[k * 4 + 2] = s[before * 4 + 2]! + (s[after * 4 + 2]! - s[before * 4 + 2]!) * f;
      }
      i = j;
    }
  }
}
