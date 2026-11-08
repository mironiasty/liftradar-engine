// The numbers the preview is tuned by: how much land is shown around a day, how lifts and stops
// are told apart in a recording, how the camera follows and frames the rider, how the rider is
// posed, and how a fixed-length replay is paced and shot. Only src/animation/player.ts uses them.

export const MARGIN_M = 700; // terrain around the runs
export const HILL_RELIEF_M = 300; // land rising less than this, top to bottom, gets taller hills on the street map
export const RIDE_MARGIN_M = 1500; // land around a ride
export const RIDE_MARGIN = 0.3; // ...and this part of its width on top
export const RIDE_DETAIL_M = 14000; // a scene this wide can use the finest elevation tiles
export const RIDE_MAP_PX = 2048; // the street map's width: one picture of the whole ride, about 64 tiles
export const PISTE_MAP_PX = 2048; // the pistes' picture, over the same square: a few metres a pixel on a ski day
export const RIDE_PARTS_S = 21; // seconds around a moment that say if a mountain ride is climbing there
export const RIDE_CLIMB_MPS = 0.15;
export const FIT_REACH = 0.82; // the wide view fits the day into this much of the free space
export const FIT_TRACK_S = 30; // how often along the day it checks you are in it
export const PITCH = 0.55; // ~31 degrees: steep enough to see the runs, low enough to feel the slopes
export const HOLD_S = 2; // pause on the finished picture before the race restarts
export const MIN_LIFT_S = 60; // shorter "lift" stretches are misdetections
export const MIN_LIFT_GAIN_M = 40;
export const JOIN_M = 45; // rides whose cables run this close side by side are the same lift
export const JOIN_FAR_M = 60; // ...and this close too, if they top out at the same height: GPS can drift that far,
export const JOIN_TOP_M = 25; // but real neighboring lifts start at about 80 m apart, or end at different heights
export const JOIN_COS = Math.cos((12 * Math.PI) / 180); // ...and point the same way, within 12 degrees
export const MIDDLE_M = 200; // a lift ending this close to where another starts, going on the same way,
export const MIDDLE_COS = Math.cos((30 * Math.PI) / 180); // ...within 30 degrees, shares a middle station with it
export const LIFT_MPS = 5; // a chairlift's usual speed, for a lift whose rides give no speed
export const LEAD_S = 60; // "as skied" starts this long before the first run
export const MIN_GRID_N = 320; // terrain points along one side
export const MAX_GRID_N = 640;
export const GRID_M = 20; // metres between terrain points, as long as MAX_GRID_N allows it
export const WIDE_VIEW_PX = 1000; // cartoon sizes are pixels of a view this wide across the scene
export const FOLLOW_PITCH = 0.75; // higher than the wide view, so the slope behind you doesn't get in the way
export const FOLLOW_SETTLE_S = 0.15; // real seconds for the camera to catch up with you
export const FOLLOW_TURN_S = 0.6; // ...and to swing round behind you
export const FOLLOW_HEADING_SAMPLES = 6; // your direction, over this many samples each way: the turns of a run are too quick to chase
export const SKI_TURNS = { samples: 5, maxPerSample: (25 * Math.PI) / 180 }; // skis point the way you went over this many samples each way, swinging no faster than this
export const BODY_TURNS = { samples: 14, maxPerSample: (10 * Math.PI) / 180 }; // the upper body stays quiet, facing down the run while the skis turn under it
export const MAX_LEAN = 0.6;
export const CYCLE_RATE = 9; // radians a second: about 90 turns of a crank, or 86 strides, a minute
export const EASE_S = { yaw: 0.12, body: 0.4, pitch: 0.2, lean: 0.3, crouch: 0.4 }; // real seconds, so the pose stays calm at any replay speed
// Staying inside an area this wide for this long is a stop, however much the position wanders:
// indoors the GPS drifts for minutes, hundreds of metres in all, while you sit having lunch.
export const STOP_AREA_M = 60;
export const STOP_MIN_S = 90;
// Indoors the drift can wander further than that: stops this close together, in this wide an area
// and at the same height, are one long stop in one building.
export const STOP_JOIN_S = 180;
export const STOP_JOIN_AREA_M = 250;
export const STOP_JOIN_CLIMB_M = 15;
export const TRACK_SMOOTH_SAMPLES = 3; // off the runs and lifts, your position is averaged this many samples each way
export const TRACK_HEADING_S = 9; // ...and your direction and speed taken over this many seconds each way
export const TRACK_STILL_KMH = 3; // slower than this you keep facing the way you were
export const TRACK_TURN = 0.08; // how much of the way round to a new direction you turn each frame

// A set-length replay, as for 45 seconds: real seconds for each part of the day, then a hold on the
// finished picture. Other lengths keep the same shares.
export const QUICK_S = { highlight: 13, run: 21, lift: 6.5, rest: 0.5 }; // stops are all but cut out: you stand still, so nothing jumps
export const QUICK_LENGTH_S = 41;
export const QUICK_HOLD_S = 4;
export const QUICK_STILL_M = 4; // moving less than this per sample counts as stopped, and is all but cut, even in a run
export const QUICK_SPEED_SAMPLES = 5; // the pace evens out speed over this many moving samples each way
export const QUICK_MAX_GLIDE_M = 1000; // a recording gap up to this long is glided over; a longer one is a cut, a straight line would be a guess
export const QUICK_HIGHLIGHTS = 3; // your longest runs and your fastest
export const QUICK_DOUBLING_S = 0.25; // the replay speed changes no faster than doubling in this long, so it never jolts
export const QUICK_CHAIR_RATE = 40; // an idle lift's chairs keep this replay speed: any faster and they would strobe
export const QUICK_LIFT_JOIN_S = 0.15; // a lift you board shifts this fast to bring a chair under you, then runs at your speed
export const QUICK_LIFT_RELEASE_S = 0.4; // ...and slows back to the idle speed this fast when you get off
// Following in the 45 second replay is planned ahead, since where you will be is known.
export const SHOT_FPS = 30; // steps of the plan
export const SHOT_MOVE_S = 1; // the camera's path smooths yours over about this long each way
export const SHOT_REACH_S = 1.5; // it keeps in frame where you are this long either way
export const SHOT_FRAME = 0.27; // you stay within this part of the camera's distance from the middle of the picture, up and down
export const SHOT_TURN_S = 4; // it lines up with the way you are travelling over about this long each way...
export const SHOT_MAX_TURN = (45 * Math.PI) / 180; // ...this far at most from the wide view, so you never lose the mountain...
export const SHOT_TURN_RATE = (10 * Math.PI) / 180; // ...and no faster than this, in radians each second
export const SHOT_ZOOM = { highlight: 1, run: 1.5, lift: 2.4, rest: 1.5 }; // how far back each part is shot, at least
export const SHOT_OPEN_S = 2.5; // zooming in from the whole mountain
export const SHOT_CLOSE_S = 3; // ...and back out to the finished day
export const SHOT_SETTLE_S = 0.8; // gliding into the shot when you switch to it

export const TRAILS = {
  short: { seconds: 30, fadePower: 1.8, minAlpha: 0 },
  long: { seconds: 120, fadePower: 1.3, minAlpha: 0 },
  day: { seconds: Infinity, fadePower: 0.6, minAlpha: 0.55 }, // a ride draws itself, and stays (a ski day leaves grooves)
} satisfies Record<string, { seconds: number; fadePower: number; minAlpha: number }>;
