// One frozen frame of a sample day (dev/frame.html), a developer page, not the app: for comparing
// the look before and after a change, and the start of step 3.3's golden frames.
//   npm run shot -- "dev/frame.html?a=ski&f=hintertux&map=fantasy&t=12" shots/frame.png --size 1000x700
// ?a= sport (ski, board, bike, run), ?f= hintertux (else kasprowy-zjazd), ?map= cartoon or fantasy,
// ?t= real seconds into a 30 s replay. The title says "shot ready" once it is drawn.
import type { Activity, MapStyle } from '@animation';
import { createRecorder } from '@animation';
import hintertux from '../../../shared/samples/hintertux.gpx?raw';
import kasprowy from '../../../shared/samples/kasprowy-zjazd.gpx?raw';
import { parseGpx } from '../core/gpx';
import { prepare } from '../core/prepare';

const q = new URLSearchParams(location.search);
const activity = (q.get('a') ?? 'bike') as Activity;
const map = (q.get('map') ?? 'cartoon') as MapStyle;
const text = q.get('f') === 'hintertux' ? hintertux : kasprowy;
const canvas = document.createElement('canvas');
document.body.append(canvas);
let ready!: () => void;
const loaded = new Promise<void>((r) => (ready = r));
const rec = createRecorder(canvas, prepare(parseGpx(text, 'x.gpx').points, activity), {
  activity,
  map,
  pace: { kind: 'fixed', seconds: 30 },
  width: 1000,
  height: 700,
  onStatus: (s) => {
    if (s === 'ready') ready();
    else if (typeof s !== 'string') document.title = `failed ${s.error} ${s.detail ?? ''}`;
  },
} as Parameters<typeof createRecorder>[2]);
await loaded;
rec.draw(Number(q.get('t') ?? 1.5));
await rec.settled();
document.title = 'shot ready';
