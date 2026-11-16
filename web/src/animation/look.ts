// How the day looks: colors (hex) and proportions. The numbers live in shared/look.json, which the
// Rust core reads too (core/trailrider-core/src/look.rs) and tools/look.mjs turns into Swift and
// Kotlin; this file only types them and says what each one is. The solid shapes are the core's
// (core/trailrider-core/src/models, through models.ts); the flat ones in toonFigures.ts (trees,
// houses, the marker). `npm run dev`
// shows changes to look.json at once on /figures-cartoon.html, /figures-fantasy.html, /sheet.html
// and the real scene; what the core spreads by them (lifts, pines, the trail's colors) after it
// is built again, which `npm run dev` does as it starts.

import look from '../../../shared/look.json';

type Color = string;
/** `[r, g, b]`, 0 to 1, the same space as `#rrggbb` over 255 (not linear: the shaders mix the stored values). */
type Rgb = number[];

export type Look = {
  /** Lifts, skiers and trees against the mountain: 1 is toy-sized. ?scale= in the address overrides it for a page. */
  figureScale: number;
  /** Cartoon sizes are pixels of a wide view this wide across the scene. */
  wideViewPx: number;

  /** Sizes are screen pixels in the wide view; figures grow as the camera comes closer. */
  toon: {
    /** The outline around everything. */
    ink: Color;
    pine: Color;
    pineShade: Color;
    trunk: Color;
    /**
     * A groove in the snow in the wide view, its dark outline half as wide again; it narrows as the
     * camera comes closer (by the square root), so it reads from afar without becoming a road up close.
     */
    trackHalfPx: number;
    /** How much closer the follow camera is than the wide view. */
    followZoom: number;
  };

  /**
   * How light, shade and ink fall on the land and the solid models, the same in every engine
   * (docs/look-spec.md). Colors here are `[r, g, b]` lists, 0 to 1, exactly as the shaders mix them.
   */
  shading: {
    /** The cartoon sky, where the land fades to. */
    sky: Rgb;
    /** The land's light in flat bands: each step rises from `bandsFrom` to `bandsTo` by `bandsWeight`. */
    bandsFrom: number[];
    bandsTo: number[];
    bandsWeight: number[];
    /** An ink line where the land turns away from you: facing (normal · to the eye) from `facingTo` down to `facingFrom`. */
    ridgeInk: { color: Rgb; strength: number; facingFrom: number; facingTo: number };
    /** The snow in shade; in light it is white times the sun's color. */
    snowShade: Rgb;
    /** Bare rock where the land is too steep for snow: normal.y from `steepFrom` down to `steepTo`. */
    rock: { shade: Rgb; lit: Rgb; steepFrom: number; steepTo: number };
    /**
     * Your tracks pressed into the snow: the groove's walls tilt the light by `steep` (less so in a
     * mountain's shadow, `wallInShadow`); its floor packed snow, `packed` to `packedFast` with speed
     * (fastest at `fastKmh`); the wall turned from the sun shaded by `wallShade`. Its outline reaches
     * `outline` times its half width.
     */
    groove: {
      steep: number;
      wallInShadow: number;
      packed: Rgb;
      packedFast: Rgb;
      floorFrom: number;
      floorTo: number;
      wallShade: Rgb;
      wallStrength: number;
      outline: number;
      fastKmh: number;
    };
    /** A ride's street map, from `shade` to `lit` times its color across the light's bands. */
    street: { shade: number; lit: number };
    /** Water on the street map, from the shore out (pixels of the map), and the glints drifting on it. */
    water: { shallows: Rgb; water: Rgb; deep: Rgb; shallowsPx: number; deepPx: number; glint: Rgb; glintStrength: number };
    /** The land melts into the sky over this much of the map's width at its edge. */
    edgeHaze: number;
    /** The land fades into the sky from `fogNear` to `fogFar` times the wide view's distance. */
    fogNear: number;
    fogFar: number;
    /** The solid models: two bands, `shade` and `shade` plus the sun's color times `sunTint`, and a slight highlight. */
    models: {
      shade: Rgb;
      sunTint: number;
      bandFrom: number;
      bandTo: number;
      highlight: number;
      highlightFrom: number;
      highlightTo: number;
    };
    /**
     * The sun's light: never lower than `minElevationDeg`; warmer below `warmBelowDeg`, fully so
     * `warmOverDeg` lower, its green and blue down by `warmGreen` and `warmBlue`.
     */
    sun: { minElevationDeg: number; warmBelowDeg: number; warmOverDeg: number; warmGreen: number; warmBlue: number };
  };

  /** The lift (the core's models/lift.rs). Sizes are the same pixels as above. */
  lift3d: {
    /** The chair and its rider's skis have to clear the ground under it. */
    cableHeight: number;
    /** Half the gap between the up and down cables, also the bullwheel's radius. */
    cableGap: number;
    pylonSpacing: number;
    chairSpacing: number;
    /** Between the two bullwheels of a middle station. */
    middleGap: number;
    /** The outline. */
    inkWidth: number;
    /** The white line around it. */
    haloWidth: number;
    /** The phones draw a model with less detail (the core's far meshes) where its bounding radius is smaller than this on screen. */
    farBelowPx: number;
  };

  /** The skier (the core's models/skier.rs). Built at the chair's scale, like the rider on it, and brought down by `scale`, so both are the same person. */
  skierMesh: {
    scale: number;
    /** Never shorter than this on screen, or you'd lose them in the wide view. */
    minHeightPx: number;
    /** The outline never gets thinner than this on screen... */
    inkMinPx: number;
    /** ...nor the white line around it. */
    haloMinPx: number;
    poleLength: number;
  };

  /** Bike rides, regular and mountain biking: the rider's jacket for each, and the street map under them, repainted flat. */
  rides: {
    /** The cyclists themselves are the core's models/cyclist.rs, colored in `sports`. */
    road: { jacket: Color };
    mountain: { jacket: Color };
    /** A figure unit in metres, at most: on a long ride the map's scale would make a giant. */
    riderMaxM: number;
    /** Regular rides: the map's areas, repainted flat. */
    land: Record<
      'ground' | 'field' | 'meadow' | 'forest' | 'scrub' | 'park' | 'town' | 'roofs' | 'works' | 'beach' | 'road' | 'bigRoad',
      Color
    >;
    /** Pines on the map's forests and houses on its towns, for depth: a grid over the scene, loosely. */
    props: Record<'across' | 'most' | 'forestChance' | 'townChance' | 'treePx' | 'housePx' | 'clearancePx', number>;
    /** Regular rides are mostly gentle ground: hills this much taller give them some shape. */
    hillScale: number;
    /** With a white outline, to stand out from the roads. */
    trailWidthPx: number;
    /** The street map's width: one picture of the whole ride, about 64 tiles. */
    mapPx: number;
  };

  /** A trip's days, in order: each skier's jacket and marker. */
  dayColors: Color[];

  /** The marker over you, in screen pixels whatever the zoom. */
  pointer: {
    /** Half its box. */
    sizePx: number;
    /** Kept clear of your head. */
    gapPx: number;
    /** How far it floats up and down. */
    bobPx: number;
  };

  /**
   * The pistes painted on the snow (pistes.ts): each colour multiplies the snow, so light and shade
   * stay; pale, so the tracks and figures still stand out on them.
   */
  pistes: {
    /** A piste mapped as a line, painted this wide. */
    widthM: number;
    /** The pistes' picture, over the same square as the street map: a few metres a pixel on a ski day. */
    mapPx: number;
    green: Color;
    blue: Color;
    red: Color;
    black: Color;
    orange: Color;
    /** Its edge a little darker than the piste, as a groomer leaves it. */
    edge: number;
    /** A stretch two pistes share: its edges in the harder one's colour, this much darker. */
    sharedEdge: number;
  };

  /** Cartoon forests, for looks: there is no data on where trees really stand. */
  pines: {
    /** 0 for none. */
    count: number;
    treelineM: number;
    sizePx: number;
    /** Kept this far from your runs and lifts. */
    clearancePx: number;
  };

  /**
   * The fantasy map (terrainLayer.ts, the frame's finish in createTargets): the land drawn like a map
   * in an old book, on parchment, shaded with brown ink and hatching, with contour lines, the whole
   * frame toned warm, grained like paper and darkened toward its edges.
   */
  fantasyMap: {
    paper: Color;
    /** Soft blotches of age across the paper. */
    paperStain: Color;
    /** A touch of olive below the treeline. */
    lowland: Color;
    rock: Color;
    /** Ridges, contours, hatching. */
    ink: Color;
    /** What the paper turns to in shadow. */
    shade: Color;
    /** The paper beyond the land. */
    sky: Color;
    water: Color;
    waterDeep: Color;
    /** The ride map's woods. */
    forest: Color;
    /** Between contour lines; every fifth is bolder. */
    contourM: number;
    /** Slow to fast, vermilion to crimson ink. */
    trail: Color[];
    trailOutline: Color;
    rope: Color;
  };

  /**
   * The fantasy world's models (the core's models/fantasy.rs): an old, lived-in countryside of
   * thatch, timber and stone, with the canvas's muted purple on the castle's roofs. The figures are
   * the same people, dressed for it (FANTASY in models/parts.rs): `tunic` where a figure's own color isn't given, `horse` a bay
   * under the road riders, `pony` a dun, sturdier, under the mountain riders.
   */
  fantasy: Record<
    | 'thatch'
    | 'thatchDark'
    | 'plaster'
    | 'timber'
    | 'stone'
    | 'stoneDark'
    | 'slate'
    | 'banner'
    | 'lamp'
    | 'leaf'
    | 'leafDark'
    | 'fir'
    | 'birch'
    | 'birchMark'
    | 'birchLeaf'
    | 'deadWood'
    | 'moss'
    | 'sail'
    | 'rope'
    | 'tunic'
    | 'hood'
    | 'trousers'
    | 'boot'
    | 'glove'
    | 'woodSki'
    | 'staff'
    | 'eye'
    | 'horse'
    | 'pony'
    | 'mane'
    | 'saddle'
    | 'meadow',
    Color
  >;

  /** `boots` are also the gloves. */
  colors: Record<'boots' | 'steel' | 'tower' | 'crossarm' | 'wheel' | 'wall' | 'roof' | 'window' | 'concrete' | 'deck', Color>;

  /** The cartoon skier, near side then far side, a shade darker, of each part. `gear` is the gloves and the goggles' frame. */
  skierLook: Record<'torso' | 'leg' | 'ski' | 'pole' | 'helmet' | 'skin' | 'gear' | 'lens', Color>;

  chair: { seat: Color };

  /** The other kinds of lift (models/lift.rs): the gondola's cabin and the T-bar. */
  lifts: Record<'cabin' | 'glass' | 'tbar', Color>;

  /**
   * The other sports' figures (the core's models/snowboarder.rs, cyclist.rs, runner.rs), after the
   * trailrider app's icons. They share the skier's face, outfit and gloves. `mtbFrame` is the
   * mountain bike, `mtbHelmet` its rider's full-face helmet.
   */
  sports: Record<'board' | 'frame' | 'mtbFrame' | 'mtbHelmet' | 'tyre' | 'crank' | 'shoe', Color>;

  lift: { cable: Color };

  /** The solid models' colors that are nobody else's: snow on roofs and trees, and the houses' other two roofs (the first is `colors.roof`). */
  models: Record<'snow' | 'roofOrange' | 'roofBrown', Color>;

  /** A ride draws itself, and stays (a ski day leaves grooves instead). */
  trail: {
    /** The speeds, in km/h, the colors below are at (and the fantasy map's `trail`). */
    speedStops: number[];
    /** Slow to fast, one per speed stop. */
    speedColors: Color[];
    /** How fast the trail fades behind you... */
    fadePower: number;
    /** ...down to this. */
    minAlpha: number;
  };

  /**
   * The realistic map (docs/realistic-plan.md). Its colors are linear light, `[r, g, b]` 0 to 1, unlike
   * every other color here: it is lit in linear light and tone-mapped at the end.
   */
  /**
   * A liftradar resort seen on its own (resort.ts, the core's ski::resort_view): lifts and trees in
   * metres a model unit, pylons that far apart, the chairs at that many times their speed, the
   * pistes' fill and their picture's size (finer than a day's: it's seen closer), the land round the
   * outline, the camera's pitch and turns a minute, the sun's hour.
   */
  resort: Record<
    'liftM' | 'treeM' | 'pylonM' | 'idleRate' | 'pisteFill' | 'pisteMapPx' | 'marginM' | 'pitchDeg' | 'turnsPerMinute' | 'hour',
    number
  >;
  realistic: {
    /** How the core spreads its forest: each tree counts this far around it, this much at its foot. */
    forest: { reachM: number; perTree: number };
    /** The spruce's colors (sRGB `#rrggbb`, as every model's, from the core's palette). */
    spruce: Color;
    spruceShade: Color;
    spruceBark: Color;
    /** The realistic lifts' colors: steel, its dark parts, the cabin and its band, glass, seats, concrete, the canopy, the bubble. */
    liftSteel: Color;
    liftDark: Color;
    liftCabin: Color;
    liftAccent: Color;
    liftGlass: Color;
    liftSeat: Color;
    liftConcrete: Color;
    liftCanopy: Color;
    liftBubble: Color;
    /** The realistic figures': helmet, goggle strap and lens, trousers, gloves, boots, skis, bindings, poles, board. */
    realHelmet: Color;
    realStrap: Color;
    realLens: Color;
    realTrousers: Color;
    realGlove: Color;
    realBoot: Color;
    realSki: Color;
    realBinding: Color;
    realPole: Color;
    realBoard: Color;
    /** The numbers still being tuned (dev/realistic.html moves them; realistic.ts says what each is). */
    tuning: Record<
      | 'exposure'
      | 'tonemap'
      | 'sunStrength'
      | 'skyStrength'
      | 'wrap'
      | 'aoStrength'
      | 'rockFrom'
      | 'rockTo'
      | 'gullySnow'
      | 'northSnow'
      | 'forest'
      | 'detail'
      | 'haze'
      | 'sparkle'
      | 'pisteAccent'
      | 'groomed'
      | 'sunDisc'
      | 'vignette'
      | 'hour',
      number
    >;
    snow: Rgb;
    rock: Rgb;
    /** The paler strata in the rock. */
    rockPale: Rgb;
    /** The ground under the forest, seen from afar. */
    forestFloor: Rgb;
    /** The blue the sky lights the snow in shade with. */
    skyAmbient: Rgb;
    zenith: Rgb;
    horizon: Rgb;
    /** What a low sun warms the horizon toward. */
    dusk: Rgb;
  };
};

export const LOOK: Look = look;
