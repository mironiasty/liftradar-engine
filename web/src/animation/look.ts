// How the day looks: the place to change colors (hex) and proportions. The solid shapes are in
// liftModel.ts (the lift) and the figure files (skierMesh.ts, cyclistMesh.ts and the rest, on
// rig.ts and parts.ts); the flat ones in toonFigures.ts (trees, houses, the marker). `npm run dev`
// shows changes at once on /figures.html, /sheet.html and the real scene. Afterwards run
// `npm run build` and generate.py again for the finished pages.

export const LOOK = {
  // Lifts, skiers and trees against the mountain: 1 is toy-sized. generate.py --figure-scale, or
  // ?scale= in the address, overrides it for a page.
  figureScale: 0.5,

  // Sizes are screen pixels in the wide view; figures grow as the camera comes closer.
  toon: {
    ink: "#1d2436", // the outline around everything
    pine: "#3f9d6b",
    pineShade: "#2b7a54",
    trunk: "#7a5238",
    trackHalfPx: 1.6,
    followZoom: 4, // how much closer the follow camera is than the wide view
  },

  // The lift (liftModel.ts). Sizes are the same pixels as above.
  lift3d: {
    cableHeight: 27, // the chair and its rider's skis have to clear the ground under it
    cableGap: 8, // half the gap between the up and down cables, also the bullwheel's radius
    pylonSpacing: 100,
    chairSpacing: 52,
    middleGap: 34, // between the two bullwheels of a middle station
    inkWidth: 0.42, // the outline
    haloWidth: 0.28, // the white line around it
  },

  // The skier (skierMesh.ts). Built at the chair's scale, like the rider on it, and brought down by
  // `scale`, so both are the same person.
  skierMesh: {
    scale: 0.65,
    minHeightPx: 16, // never shorter than this on screen, or you'd lose them in the wide view
    inkMinPx: 1, // the outline never gets thinner than this on screen...
    haloMinPx: 1, // ...nor the white line around it
    poleLength: 12.5,
  },

  // Bike rides, regular and mountain biking: the rider's jacket for each, and the street map under
  // them, repainted flat.
  rides: {
    road: { jacket: "#2a78d6" }, // the cyclists themselves are cyclistMesh.ts, colored in `sports`
    mountain: { jacket: "#2fae7a" },
    riderMaxM: 2.7, // a figure unit in metres, at most: on a long ride the map's scale would make a giant
    land: { // regular rides: the map's areas, repainted flat
      ground: "#f1ead2",
      field: "#ece5a6",
      meadow: "#c4e28e",
      forest: "#74b873",
      scrub: "#a9cf85",
      park: "#a2dc82",
      town: "#ecd9c3",
      roofs: "#dcbd9f",
      works: "#e3d3d3",
      beach: "#fae6a6",
      road: "#fff8e8",
      bigRoad: "#ffd98f",
    },
    // Pines on the map's forests and houses on its towns, for depth: a grid over the scene, loosely.
    props: { across: 240, most: 6000, forestChance: 0.35, townChance: 0.4, treePx: 7, housePx: 6.5, clearancePx: 10 },
    hillScale: 2.5, // regular rides are mostly gentle ground: hills this much taller give them some shape
    trailWidthPx: 6, // with a white outline, to stand out from the roads
  },

  // A trip's days, in order: each skier's jacket and marker.
  dayColors: ["#e8483f", "#3b8de0", "#f2a31b", "#2fae7a", "#8a5cf6", "#ff4f9a", "#13a8b8", "#7a5238"],

  // The marker over you, in screen pixels whatever the zoom.
  pointer: {
    sizePx: 21, // half its box
    gapPx: 14, // kept clear of your head
    bobPx: 3, // how far it floats up and down
  },

  // Cartoon forests, for looks: there is no data on where trees really stand.
  pines: {
    count: 800, // 0 for none
    treelineM: 1900,
    sizePx: 12,
    clearancePx: 10, // kept this far from your runs and lifts
  },

  colors: {
    boots: "#292b33", // also gloves
    steel: "#808794",
    tower: "#526e94",
    crossarm: "#db4238",
    wheel: "#34373f",
    wall: "#f7f0e0",
    roof: "#d63d33",
    window: "#4d80c7",
    concrete: "#a7a8a6",
    deck: "#a9764a",
  },

  // The cartoon skier, near side then far side, a shade darker, of each part.
  skierLook: {
    torso: "#dcc08f",
    leg: "#b8955f",
    ski: "#c4520f",
    pole: "#ff4f9a",
    helmet: "#141414",
    skin: "#f2c3a0",
    gear: "#1b2336", // gloves and the goggles' frame
    lens: "#3b8de0",
  },

  chair: {
    seat: "#3875db",
  },

  // The other sports' figures (snowboarderMesh.ts, cyclistMesh.ts, runnerMesh.ts), after the
  // trailrider app's icons. They share the skier's face, outfit and gloves.
  sports: {
    board: "#c2530f",
    frame: "#c2530f",
    mtbFrame: "#f2a31b", // the mountain bike
    mtbHelmet: "#3a4152", // its rider's full-face helmet
    tyre: "#1b2338",
    crank: "#e0661a",
    shoe: "#c2530f",
  },

  lift: {
    cable: "#3f4046",
  },

  trail: {
    widthPx: 3.5,
    speedColors: ["#ec8583", "#e34948", "#c8302f", "#a3211f", "#7d1715", "#5c0f0d"], // slow to fast, one per SPEED_STOPS
  },
};
