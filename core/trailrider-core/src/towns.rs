//! The towns round a resort, so a village in its valley shows as one: a patch where it's built up, a
//! few houses on it, the roads that matter and its name, from OpenFreeMap's vector tiles (OpenMapTiles'
//! `building`, `landuse`, `transportation` and `place` layers, © OpenStreetMap contributors).
//!
//! Not every building is drawn. The land is cut into cells (`CELL_M`); a cell with a few buildings, or
//! some in a residential area, is built up, and the built-up cells that hang together with enough
//! buildings make a village (`villages`): its cells are painted on the snow and its biggest buildings
//! stand on them as houses, at most three a cell. A barn or a hut alone on a slope is left out.
//!
//! The platform fetches OpenFreeMap's TileJSON (`TILEJSON_URL`) and the tiles it names, and hands
//! them over as they come (decompressed: they're served gzipped); the rest is here. Only those four
//! layers of a tile are read, and the protobuf by hand: there's nothing else to read.

/// OpenFreeMap's TileJSON: its `tiles` say where this week's tiles are.
pub const TILEJSON_URL: &str = "https://tiles.openfreemap.org/planet";
/// The tiles' deepest zoom, the only one with every building (13 keeps only the big ones).
pub const ZOOM: u32 = 14;
/// At most this many tiles (12 by 12, some 20 km a side in the Alps): a bigger resort's land
/// keeps the ones nearest its middle.
const MOST_TILES: usize = 144;
/// At most this many houses, the biggest buildings first.
const MOST_HOUSES: usize = 6000;
/// Sheds, garages and kiosks are left out: a house for each would only crowd the towns.
const LEAST_AREA_M2: f64 = 30.0;
/// The side of a village's cell, in metres.
pub const CELL_M: f64 = 80.0;
/// A cell is built up with this many buildings, or with one in a residential area.
const BUILT_CELL: usize = 4;
/// Built-up cells that hang together are a village with this many buildings in all; fewer are a
/// farm, a hamlet's barns or a few huts up a slope, and are left out.
const VILLAGE_BUILDINGS: usize = 10;
/// At most this many houses stand on a cell.
const CELL_HOUSES: usize = 3;

/// The tiles' URL template, from OpenFreeMap's TileJSON; None when it has none.
pub fn tile_template(tilejson: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(tilejson).ok()?;
    json.get("tiles")?.get(0)?.as_str().map(str::to_owned)
}

/// A tile's URL, from the template.
pub fn tile_url(template: &str, [z, x, y]: [u32; 3]) -> String {
    template.replace("{z}", &z.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string())
}

/// The tiles over a square of land: its middle `centre` and half its side `half`, in the local units
/// of `origin` (web mercator) and `unit_m` (as a resort's land has them). The middle ones first.
pub fn tiles_over(origin: [f64; 2], unit_m: f64, centre: [f64; 2], half: f64) -> Vec<[u32; 3]> {
    let n = f64::from(1u32 << ZOOM);
    let tile = |local: f64, offset: f64| (((offset + local / unit_m) * n).floor().max(0.0) as u32).min((1 << ZOOM) - 1);
    let (x0, x1) = (tile(centre[0] - half, origin[0]), tile(centre[0] + half, origin[0]));
    let (y0, y1) = (tile(centre[1] - half, origin[1]), tile(centre[1] + half, origin[1]));
    let (mx, my) = (f64::from(x0 + x1) / 2.0, f64::from(y0 + y1) / 2.0);
    let mut tiles: Vec<[u32; 3]> = (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| [ZOOM, x, y])).collect();
    tiles.sort_by(|a, b| {
        let d = |t: &[u32; 3]| (f64::from(t[1]) - mx).hypot(f64::from(t[2]) - my);
        d(a).total_cmp(&d(b))
    });
    tiles.truncate(MOST_TILES);
    tiles
}

/// A building's outline, in web mercator (0 to 1 across, y growing southwards), not closed.
pub type Outline = Vec<[f64; 2]>;

/// A road's class, the smallest first (they're painted in this order, so the bigger shows on top).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoadClass {
    Minor,
    Tertiary,
    Secondary,
    Primary,
    Motorway,
}

impl RoadClass {
    /// OpenMapTiles' `class`; None for what isn't a road for cars, or a lane to a barn: services,
    /// tracks and paths would be taken for pistes.
    fn of(class: &str) -> Option<RoadClass> {
        Some(match class {
            "motorway" | "trunk" => RoadClass::Motorway,
            "primary" => RoadClass::Primary,
            "secondary" => RoadClass::Secondary,
            "tertiary" => RoadClass::Tertiary,
            "minor" => RoadClass::Minor,
            _ => return None,
        })
    }

    /// How wide it's painted, in ground metres: much wider than it is, as the pistes are (look.json's
    /// `pistes.widthM`), so it reads on a picture some metres a pixel and from afar.
    pub fn width_m(self) -> f64 {
        match self {
            RoadClass::Motorway => 44.0,
            RoadClass::Primary => 36.0,
            RoadClass::Secondary => 30.0,
            RoadClass::Tertiary => 24.0,
            RoadClass::Minor => 15.0,
        }
    }
}

/// A road's line, in web mercator, and its class.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub class: RoadClass,
    pub line: Vec<[f64; 2]>,
}

/// The stretches of the roads in the valleys: where the ground (`height` of a point in web mercator)
/// is no higher than `ceiling`. Above it, in winter, a road is mostly a closed pass or a summer lane
/// up to a hut, and would be taken for a piste.
pub fn below(roads: &[Road], height: impl Fn([f64; 2]) -> f64, ceiling: f64) -> Vec<Road> {
    kept(roads, |_, p| height(p) <= ceiling)
}

/// The stretches of the roads where `keep` (the road's index in `roads`, a point of it) holds, two
/// points or more each.
pub fn kept(roads: &[Road], keep: impl Fn(usize, [f64; 2]) -> bool) -> Vec<Road> {
    let mut out = Vec::new();
    for (k, road) in roads.iter().enumerate() {
        let mut stretch: Vec<[f64; 2]> = Vec::new();
        for &p in &road.line {
            if keep(k, p) {
                stretch.push(p);
            } else if !stretch.is_empty() {
                if stretch.len() >= 2 {
                    out.push(Road { class: road.class, line: std::mem::take(&mut stretch) });
                }
                stretch.clear();
            }
        }
        if stretch.len() >= 2 {
            out.push(Road { class: road.class, line: stretch });
        }
    }
    out
}

/// What a place is, the smallest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaceClass {
    Hamlet,
    Village,
    Town,
    City,
}

impl PlaceClass {
    /// OpenMapTiles' `class`; None for a suburb, a farm, a single house or anything not a settlement.
    fn of(class: &str) -> Option<PlaceClass> {
        Some(match class {
            "city" => PlaceClass::City,
            "town" => PlaceClass::Town,
            "village" => PlaceClass::Village,
            "hamlet" => PlaceClass::Hamlet,
            _ => return None,
        })
    }
}

/// A settlement's name where the map puts it, in web mercator.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub class: PlaceClass,
    pub at: [f64; 2],
}

/// What a tile has of a town: its buildings' outlines, its residential areas' outlines, its roads (out
/// of their tunnels) and its places' names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Town {
    pub buildings: Vec<Outline>,
    pub areas: Vec<Outline>,
    pub roads: Vec<Road>,
    pub places: Vec<Place>,
}

impl Town {
    pub fn extend(&mut self, other: Town) {
        self.buildings.extend(other.buildings);
        self.areas.extend(other.areas);
        self.roads.extend(other.roads);
        self.places.extend(other.places);
    }
}

/// What a tile (its protobuf, decompressed) has of a town. Of its buildings, each polygon's outer
/// ring, and only those whose middle is on the tile itself, not in the margin it shares with its
/// neighbours (so one cut by a tile's edge is had once); its residential areas' outer rings and its
/// roads as they are, a bit of each in the margin too, which only paints or tests the same twice; its
/// places on the tile. None when the tile can't be read.
pub fn decode(pbf: &[u8], [z, x, y]: [u32; 3]) -> Option<Town> {
    let mut town = Town::default();
    for field in Fields(pbf) {
        let (3, Value::Bytes(layer)) = field? else { continue };
        let mut name = "";
        let mut extent = 4096.0;
        let mut features = Vec::new();
        let (mut keys, mut values) = (Vec::new(), Vec::new());
        for f in Fields(layer) {
            match f? {
                (1, Value::Bytes(b)) => name = std::str::from_utf8(b).ok()?,
                (2, Value::Bytes(b)) => features.push(b),
                (3, Value::Bytes(b)) => keys.push(std::str::from_utf8(b).ok()?),
                // A value message: only strings are wanted (its field 1).
                (4, Value::Bytes(b)) => values.push(Fields(b).find_map(|f| match f {
                    Some((1, Value::Bytes(s))) => std::str::from_utf8(s).ok(),
                    _ => None,
                })),
                (5, Value::Int(e)) => extent = e as f64,
                _ => {}
            }
        }
        if !matches!(name, "building" | "transportation" | "landuse" | "place") {
            continue;
        }
        let n = f64::from(1u32 << z);
        let merc = |&[px, py]: &[i64; 2]| [(f64::from(x) + px as f64 / extent) / n, (f64::from(y) + py as f64 / extent) / n];
        for feature in features {
            let (mut geometry, mut kind, mut tags) = (None, 0, None);
            for f in Fields(feature) {
                match f? {
                    (2, Value::Bytes(b)) => tags = Some(b),
                    (3, Value::Int(t)) => kind = t,
                    (4, Value::Bytes(b)) => geometry = Some(b),
                    _ => {}
                }
            }
            let Some(geometry) = geometry else { continue };
            let tags = match tags {
                Some(b) => packed(b)?,
                None => Vec::new(),
            };
            let tag = |wanted: &str| -> Option<&str> {
                let kv =
                    tags.as_chunks::<2>().0.iter().find(|kv| usize::try_from(kv[0]).ok().and_then(|k| keys.get(k)) == Some(&wanted))?;
                *values.get(usize::try_from(kv[1]).ok()?)?
            };
            if name == "landuse" && kind == 3 {
                if !matches!(tag("class"), Some("residential" | "commercial" | "retail")) {
                    continue;
                }
                for ring in parts(geometry)?.into_iter().filter(|r| r.len() >= 3) {
                    let points: Vec<[f64; 2]> = ring.iter().map(|&[px, py]| [px as f64, py as f64]).collect();
                    if area_and_middle(&points).0 > 0.0 {
                        town.areas.push(ring.iter().map(merc).collect());
                    }
                }
            } else if name == "place" && kind == 1 {
                let (Some(class), Some(place_name)) = (tag("class").and_then(PlaceClass::of), tag("name")) else { continue };
                for point in parts(geometry)?.into_iter().flatten() {
                    let [px, py] = point;
                    if px < 0 || py < 0 || px as f64 >= extent || py as f64 >= extent {
                        continue;
                    }
                    town.places.push(Place { name: place_name.to_owned(), class, at: merc(&point) });
                }
            } else if name == "building" && kind == 3 {
                for ring in parts(geometry)?.into_iter().filter(|r| r.len() >= 3) {
                    // An outer ring goes round the right way (a positive area, y down); a hole the other.
                    let points: Vec<[f64; 2]> = ring.iter().map(|&[px, py]| [px as f64, py as f64]).collect();
                    let (area, [cx, cy]) = area_and_middle(&points);
                    if area <= 0.0 || cx < 0.0 || cy < 0.0 || cx >= extent || cy >= extent {
                        continue;
                    }
                    town.buildings.push(ring.iter().map(merc).collect());
                }
            } else if name == "transportation" && kind == 2 {
                let Some(class) = tag("class").and_then(RoadClass::of) else { continue };
                if tag("brunnel") == Some("tunnel") {
                    continue;
                }
                for line in parts(geometry)?.into_iter().filter(|l| l.len() >= 2) {
                    town.roads.push(Road { class, line: line.iter().map(merc).collect() });
                }
            }
        }
    }
    Some(town)
}

/// A house where a building stands, in ground metres from the land's middle (x east, z south).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct House {
    pub x: f64,
    pub z: f64,
    /// Its footprint, in square metres.
    pub area_m2: f64,
    /// Which way its longest wall runs, as the engine turns a model (x east, z south).
    pub yaw: f64,
}

/// A resort's square of land: its middle `centre` and half its side `half`, in the local units of
/// `origin` (web mercator) and `unit_m`, `ground_scale` ground metres a local unit (as its land has them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Square {
    pub origin: [f64; 2],
    pub unit_m: f64,
    pub centre: [f64; 2],
    pub half: f64,
    pub ground_scale: f64,
}

impl Square {
    /// A point in web mercator, in ground metres from the middle (x east, z south).
    pub fn ground(&self, [mx, my]: [f64; 2]) -> [f64; 2] {
        let s = self;
        [((mx - s.origin[0]) * s.unit_m - s.centre[0]) * s.ground_scale, ((my - s.origin[1]) * s.unit_m - s.centre[1]) * s.ground_scale]
    }

    /// Whether a point in ground metres is on it.
    pub fn holds(&self, [x, z]: [f64; 2]) -> bool {
        let half_m = self.half * self.ground_scale;
        x.abs() <= half_m && z.abs() <= half_m
    }
}

/// A house for each building whose middle is on the square and big enough, the biggest first.
pub fn houses(outlines: &[Outline], square: &Square) -> Vec<House> {
    let mut houses: Vec<House> = outlines
        .iter()
        .filter_map(|outline| {
            let ring: Vec<[f64; 2]> = outline.iter().map(|&p| square.ground(p)).collect();
            let (area, [x, z]) = area_and_middle(&ring);
            // y grows southwards here as on the tile, so an outer ring is still the positive way round.
            if area < LEAST_AREA_M2 || !square.holds([x, z]) {
                return None;
            }
            let (mut longest, mut yaw) = (0.0, 0.0);
            for (k, a) in ring.iter().enumerate() {
                let b = ring[(k + 1) % ring.len()];
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                if dx.hypot(dz) > longest {
                    longest = dx.hypot(dz);
                    // The engine turns a model's x (its long side) to (cos yaw, -sin yaw).
                    yaw = (-dz).atan2(dx);
                }
            }
            Some(House { x, z, area_m2: area, yaw })
        })
        .collect();
    houses.sort_by(|a, b| b.area_m2.total_cmp(&a.area_m2));
    houses
}

/// A cell's place in the grid of `CELL_M` cells, from ground metres.
fn cell_of(x: f64, z: f64) -> (i64, i64) {
    ((x / CELL_M).floor() as i64, (z / CELL_M).floor() as i64)
}

/// The villages on a square of land: where it's built up, and the houses that stand for its buildings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Villages {
    /// Each built-up cell's middle, in ground metres from the land's middle (x east, z south), row by
    /// row from the north.
    pub cells: Vec<[f64; 2]>,
    /// At most `CELL_HOUSES` on a cell, its biggest buildings, the biggest first.
    pub houses: Vec<House>,
    set: std::collections::HashSet<(i64, i64)>,
}

impl Villages {
    /// Whether a point in ground metres is in a village or a cell from one: a road there is its street.
    pub fn near(&self, [x, z]: [f64; 2]) -> bool {
        let (i, j) = cell_of(x, z);
        (-1..=1).any(|di| (-1..=1).any(|dj| self.set.contains(&(i + di, j + dj))))
    }
}

impl Villages {
    /// Each village's outline, in ground metres from the land's middle: round its built-up cells,
    /// smoothed so it has no corners (Chaikin's corner cutting). Holes in a village are left out, so it's
    /// painted whole; cells touching only at a corner are outlined apart.
    pub fn outlines(&self) -> Vec<Vec<[f64; 2]>> {
        // Each built-up cell's sides that face an empty cell, going round it clockwise on the map (x east,
        // y south), so a village's outer edge goes round clockwise and a hole's the other way.
        let mut from: std::collections::HashMap<(i64, i64), Vec<(i64, i64)>> = std::collections::HashMap::new();
        for &(i, j) in &self.set {
            let sides = [
                ((i, j - 1), (i, j), (i + 1, j)),
                ((i + 1, j), (i + 1, j), (i + 1, j + 1)),
                ((i, j + 1), (i + 1, j + 1), (i, j + 1)),
                ((i - 1, j), (i, j + 1), (i, j)),
            ];
            for (beside, a, b) in sides {
                if !self.set.contains(&beside) {
                    from.entry(a).or_default().push(b);
                }
            }
        }
        let mut rings = Vec::new();
        let starts: Vec<(i64, i64)> = {
            let mut s: Vec<(i64, i64)> = from.keys().copied().collect();
            s.sort_unstable();
            s
        };
        for start in starts {
            while from.get(&start).is_some_and(|v| !v.is_empty()) {
                let mut ring = vec![start];
                let mut at = start;
                let mut came = (0, 0);
                loop {
                    let next = from.get_mut(&at).expect("an edge leaves each corner reached");
                    // Where two leave (cells touching at a corner), the right turn: round the cell it came along.
                    let k = (0..next.len())
                        .max_by_key(|&k| {
                            let d = (next[k].0 - at.0, next[k].1 - at.1);
                            came.0 * d.1 - came.1 * d.0
                        })
                        .expect("an edge leaves");
                    let to = next.swap_remove(k);
                    came = (to.0 - at.0, to.1 - at.1);
                    at = to;
                    if at == start {
                        break;
                    }
                    ring.push(at);
                }
                let points: Vec<[f64; 2]> = ring.iter().map(|&(i, j)| [i as f64 * CELL_M, j as f64 * CELL_M]).collect();
                if area_and_middle(&points).0 > 0.0 {
                    rings.push(smoothed(points, OUTLINE_SMOOTHING));
                }
            }
        }
        rings
    }
}

/// How many times a village's outline has its corners cut.
const OUTLINE_SMOOTHING: usize = 3;

/// A closed ring with its corners cut `times` times: each side gives way to points a quarter and three
/// quarters along it, which rounds a staircase of cells into a curve.
fn smoothed(mut ring: Vec<[f64; 2]>, times: usize) -> Vec<[f64; 2]> {
    for _ in 0..times {
        let n = ring.len();
        ring = (0..n)
            .flat_map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % n]);
                [[a[0] * 0.75 + b[0] * 0.25, a[1] * 0.75 + b[1] * 0.25], [a[0] * 0.25 + b[0] * 0.75, a[1] * 0.25 + b[1] * 0.75]]
            })
            .collect();
    }
    ring
}

/// Whether a point is inside a ring (either way round).
fn inside(ring: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let mut holds = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            holds = !holds;
        }
        j = i;
    }
    holds
}

/// The villages on a square of land, from its buildings' and residential areas' outlines (see the top).
pub fn villages(buildings: &[Outline], areas: &[Outline], square: &Square) -> Villages {
    let all = houses(buildings, square);
    let mut by_cell: std::collections::HashMap<(i64, i64), Vec<&House>> = std::collections::HashMap::new();
    for house in &all {
        by_cell.entry(cell_of(house.x, house.z)).or_default().push(house);
    }
    // The residential areas in ground metres, each with its bounds, to test a cell's middle against.
    let areas: Vec<(Vec<[f64; 2]>, [f64; 4])> = areas
        .iter()
        .map(|outline| {
            let ring: Vec<[f64; 2]> = outline.iter().map(|&p| square.ground(p)).collect();
            let bounds = ring
                .iter()
                .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
            (ring, bounds)
        })
        .collect();
    let middle = |(i, j): (i64, i64)| [(i as f64 + 0.5) * CELL_M, (j as f64 + 0.5) * CELL_M];
    let residential = |c: (i64, i64)| {
        let p = middle(c);
        areas.iter().any(|(ring, b)| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3] && inside(ring, p))
    };
    let built: std::collections::HashSet<(i64, i64)> =
        by_cell.iter().filter(|(c, hs)| hs.len() >= BUILT_CELL || residential(**c)).map(|(c, _)| *c).collect();
    // The built-up cells that hang together (sides or corners), kept when they have enough buildings.
    let mut kept = std::collections::HashSet::new();
    let mut seen = std::collections::HashSet::new();
    for &start in &built {
        if !seen.insert(start) {
            continue;
        }
        let (mut group, mut todo) = (vec![start], vec![start]);
        while let Some((i, j)) = todo.pop() {
            for (di, dj) in [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)] {
                let next = (i + di, j + dj);
                if built.contains(&next) && seen.insert(next) {
                    group.push(next);
                    todo.push(next);
                }
            }
        }
        if group.iter().map(|c| by_cell[c].len()).sum::<usize>() >= VILLAGE_BUILDINGS {
            kept.extend(group);
        }
    }
    let mut order: Vec<(i64, i64)> = kept.iter().copied().collect();
    order.sort_by_key(|&(i, j)| (j, i));
    let mut houses: Vec<House> = order
        .iter()
        .flat_map(|c| {
            let in_cell = &by_cell[c];
            // Already the biggest first: a third of them, one at least.
            in_cell.iter().take(in_cell.len().div_ceil(3).clamp(1, CELL_HOUSES)).map(|h| **h)
        })
        .collect();
    houses.sort_by(|a, b| b.area_m2.total_cmp(&a.area_m2));
    houses.truncate(MOST_HOUSES);
    Villages { cells: order.into_iter().map(middle).collect(), houses, set: kept }
}

/// The roads that matter round a resort: in a village or beside one, any road, its streets; else a
/// tertiary road or bigger, or a minor one that reaches a lift's station (within `STATION_ROAD_M`), up
/// to the treeline (look.json's `pines.treelineM`) or a little over the highest village, whichever is
/// higher. Above it a road is mostly a closed pass or a summer lane, and a lane anywhere would be taken
/// for a piste.
///
/// `stations` are the lifts' stations in ground metres from the land's middle (x east, z south), and
/// `ground_at` the land's height there. The apps' scene (trailrider-ffi) and the web's resort viewer
/// (trailrider-wasm) both paint these.
pub fn valley_roads(
    roads: &[Road],
    villages: &Villages,
    stations: &[[f64; 2]],
    square: &Square,
    ground_at: &dyn Fn([f64; 2]) -> f64,
) -> Vec<Road> {
    let treeline_m = crate::look::look().pines.treeline_m;
    let highest = villages.cells.iter().map(|&c| ground_at(c) + VILLAGE_ROAD_RISE_M).fold(f64::MIN, f64::max);
    let ceiling = treeline_m.max(highest);
    let by_station: Vec<bool> = roads
        .iter()
        .map(|road| {
            road.class == RoadClass::Minor
                && road.line.iter().any(|&p| {
                    let [x, z] = square.ground(p);
                    stations.iter().any(|s| (s[0] - x).hypot(s[1] - z) < STATION_ROAD_M)
                })
        })
        .collect();
    kept(roads, |k, p| {
        let at = square.ground(p);
        villages.near(at) || ((roads[k].class > RoadClass::Minor || by_station[k]) && ground_at(at) <= ceiling)
    })
}

/// A minor road this near a lift's station is its way there, and kept.
const STATION_ROAD_M: f64 = 120.0;
/// Roads go up this far over the highest village's cell, as far as it has roads.
const VILLAGE_ROAD_RISE_M: f64 = 100.0;

/// A place's name to show over the land, where it stands in ground metres from the middle.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceLabel {
    pub name: String,
    pub class: PlaceClass,
    pub x: f64,
    pub z: f64,
}

/// The places on the square worth a name: towns and villages, and the hamlets in a village's patch;
/// each name once (a place on two tiles' edges is on both).
pub fn labels(places: &[Place], square: &Square, villages: &Villages) -> Vec<PlaceLabel> {
    let mut out: Vec<PlaceLabel> = Vec::new();
    let mut sorted: Vec<&Place> = places.iter().collect();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.class));
    for place in sorted {
        let [x, z] = square.ground(place.at);
        if !square.holds([x, z]) || (place.class == PlaceClass::Hamlet && !villages.near([x, z])) {
            continue;
        }
        if out.iter().any(|l| l.name == place.name && (l.x - x).hypot(l.z - z) < 1000.0) {
            continue;
        }
        out.push(PlaceLabel { name: place.name.clone(), class: place.class, x, z });
    }
    out
}

/// The footprint of a house model's walls at size 1, in square metres (look.json's `resort.treeM`
/// metres a unit: the house is 8.6 by 7.2 units, PROP_SIZE 12 tall).
const HOUSE_AREA_M2: f64 = 140.0;
/// Houses are drawn a little smaller than they are: a village's patch already reads from afar, and
/// a house as big as its footprint dwarfs the lifts' stations.
const HOUSE_GROW: f64 = 0.9;

impl House {
    /// The size to draw its house at (an instance's `size`), from its footprint.
    pub fn size(&self) -> f64 {
        ((self.area_m2 / HOUSE_AREA_M2).sqrt() * HOUSE_GROW).clamp(0.5, 1.6)
    }

    /// A number from 0 to 1 of its own, the same on every load: which roof it has.
    pub fn shade(&self) -> f64 {
        ((self.x * 12.9898 + self.z * 78.233).sin() * 43758.5453).rem_euclid(1.0)
    }
}

/// A ring's area (positive when it goes round clockwise on a map with y down) and the middle of its area.
fn area_and_middle(ring: &[[f64; 2]]) -> (f64, [f64; 2]) {
    let (mut twice, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for (k, a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        let ([ax, ay], [bx, by]) = (*a, b);
        let cross = ax * by - bx * ay;
        twice += cross;
        cx += (ax + bx) * cross;
        cy += (ay + by) * cross;
    }
    if twice == 0.0 {
        let n = ring.len().max(1) as f64;
        let mean = |i: usize| ring.iter().map(|p| p[i]).sum::<f64>() / n;
        return (0.0, [mean(0), mean(1)]);
    }
    (twice / 2.0, [cx / (3.0 * twice), cy / (3.0 * twice)])
}

/// A geometry's parts, in tile coordinates: each MoveTo starts one, LineTo goes on, ClosePath ends a
/// ring (which isn't closed here), as the spec has them.
fn parts(geometry: &[u8]) -> Option<Vec<Vec<[i64; 2]>>> {
    let ints = packed(geometry)?;
    let mut parts: Vec<Vec<[i64; 2]>> = Vec::new();
    let (mut x, mut y) = (0i64, 0i64);
    let mut k = 0;
    while k < ints.len() {
        let (command, count) = (ints[k] & 7, ints[k] >> 3);
        k += 1;
        if command == 7 {
            continue;
        }
        for _ in 0..count {
            let (dx, dy) = (*ints.get(k)?, *ints.get(k + 1)?);
            k += 2;
            x += zigzag(dx);
            y += zigzag(dy);
            if command == 1 || parts.is_empty() {
                parts.push(Vec::new());
            }
            parts.last_mut()?.push([x, y]);
        }
    }
    Some(parts)
}

/// Packed varints.
fn packed(bytes: &[u8]) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let (v, next) = varint(bytes, i)?;
        out.push(v);
        i = next;
    }
    Some(out)
}

fn zigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

fn varint(bytes: &[u8], mut i: usize) -> Option<(u64, usize)> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(i)?;
        i += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some((value, i));
        }
    }
    None
}

/// A protobuf field's value: a varint, or bytes (fixed 32 and 64 bit ones are skipped as bytes).
enum Value<'a> {
    Int(u64),
    Bytes(&'a [u8]),
}

/// A protobuf message's fields, as (number, value); an Err at the first broken one.
struct Fields<'a>(&'a [u8]);

impl<'a> Iterator for Fields<'a> {
    type Item = Option<(u64, Value<'a>)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() {
            return None;
        }
        let field = (|| {
            let (key, i) = varint(self.0, 0)?;
            let (value, rest) = match key & 7 {
                0 => {
                    let (v, j) = varint(self.0, i)?;
                    (Value::Int(v), j)
                }
                2 => {
                    let (len, j) = varint(self.0, i)?;
                    let end = j.checked_add(usize::try_from(len).ok()?)?;
                    (Value::Bytes(self.0.get(j..end)?), end)
                }
                1 => (Value::Bytes(self.0.get(i..i + 8)?), i + 8),
                5 => (Value::Bytes(self.0.get(i..i + 4)?), i + 4),
                _ => return None,
            };
            self.0 = &self.0[rest..];
            Some((key >> 3, value))
        })();
        if field.is_none() {
            self.0 = &[];
        }
        Some(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earth::EARTH_CIRCUMFERENCE_M as MERCATOR_M;

    fn varint_bytes(mut v: u64, out: &mut Vec<u8>) {
        while v >= 0x80 {
            out.push((v as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn field(number: u64, bytes: &[u8], out: &mut Vec<u8>) {
        varint_bytes((number << 3) | 2, out);
        varint_bytes(bytes.len() as u64, out);
        out.extend_from_slice(bytes);
    }

    fn int(number: u64, v: u64, out: &mut Vec<u8>) {
        varint_bytes(number << 3, out);
        varint_bytes(v, out);
    }

    /// A polygon feature's geometry: each ring a MoveTo, a LineTo for the rest, a ClosePath.
    fn polygon(rings: &[&[[i64; 2]]]) -> Vec<u8> {
        let zz = |v: i64| ((v << 1) ^ (v >> 63)) as u64;
        let mut ints = Vec::new();
        let (mut x, mut y) = (0, 0);
        for ring in rings {
            for (k, &[px, py]) in ring.iter().enumerate() {
                if k == 0 {
                    ints.push((1 << 3) | 1);
                } else if k == 1 {
                    ints.push(((ring.len() as u64 - 1) << 3) | 2);
                }
                ints.extend([zz(px - x), zz(py - y)]);
                (x, y) = (px, py);
            }
            ints.push((1 << 3) | 7);
        }
        let mut out = Vec::new();
        for v in ints {
            varint_bytes(v, &mut out);
        }
        out
    }

    fn tile(layer_name: &str, rings: &[&[[i64; 2]]]) -> Vec<u8> {
        let mut feature = Vec::new();
        int(3, 3, &mut feature);
        field(4, &polygon(rings), &mut feature);
        layer_tile(layer_name, &[feature], &[], &[])
    }

    fn layer_tile(layer_name: &str, features: &[Vec<u8>], keys: &[&str], values: &[&str]) -> Vec<u8> {
        let mut layer = Vec::new();
        int(15, 2, &mut layer);
        field(1, layer_name.as_bytes(), &mut layer);
        for feature in features {
            field(2, feature, &mut layer);
        }
        for key in keys {
            field(3, key.as_bytes(), &mut layer);
        }
        for value in values {
            let mut v = Vec::new();
            field(1, value.as_bytes(), &mut v);
            field(4, &v, &mut layer);
        }
        int(5, 4096, &mut layer);
        let mut out = Vec::new();
        field(3, &layer, &mut out);
        out
    }

    /// A line feature with its tags (pairs of key and value indexes).
    fn road(tags: &[u64], points: &[[i64; 2]]) -> Vec<u8> {
        let zz = |v: i64| ((v << 1) ^ (v >> 63)) as u64;
        let mut ints = vec![(1 << 3) | 1, zz(points[0][0]), zz(points[0][1]), ((points.len() as u64 - 1) << 3) | 2];
        for w in points.windows(2) {
            ints.extend([zz(w[1][0] - w[0][0]), zz(w[1][1] - w[0][1])]);
        }
        let (mut geometry, mut packed_tags) = (Vec::new(), Vec::new());
        for v in ints {
            varint_bytes(v, &mut geometry);
        }
        for &t in tags {
            varint_bytes(t, &mut packed_tags);
        }
        let mut feature = Vec::new();
        field(2, &packed_tags, &mut feature);
        int(3, 2, &mut feature);
        field(4, &geometry, &mut feature);
        feature
    }

    /// A square of land 2 km a side at the equator, a local unit a metre.
    const EQUATOR: Square = Square { origin: [0.5, 0.5], unit_m: MERCATOR_M, centre: [0.0, 0.0], half: 1000.0, ground_scale: 1.0 };

    /// A building 12 m by 10 m, its south-west corner `x`, `z` ground metres from the middle.
    fn building(x: f64, z: f64) -> Outline {
        let m = 1.0 / MERCATOR_M;
        let (x0, y0) = (0.5 + x * m, 0.5 + z * m);
        vec![[x0, y0], [x0 + 12.0 * m, y0], [x0 + 12.0 * m, y0 + 10.0 * m], [x0, y0 + 10.0 * m]]
    }

    /// A point feature with its tags.
    fn point(tags: &[u64], [x, y]: [i64; 2]) -> Vec<u8> {
        let zz = |v: i64| ((v << 1) ^ (v >> 63)) as u64;
        let (mut geometry, mut packed_tags) = (Vec::new(), Vec::new());
        for v in [(1 << 3) | 1, zz(x), zz(y)] {
            varint_bytes(v, &mut geometry);
        }
        for &t in tags {
            varint_bytes(t, &mut packed_tags);
        }
        let mut feature = Vec::new();
        field(2, &packed_tags, &mut feature);
        int(3, 1, &mut feature);
        field(4, &geometry, &mut feature);
        feature
    }

    #[test]
    fn residential_areas_and_places_are_read() {
        let mut area = Vec::new();
        field(2, &[0, 0], &mut area);
        int(3, 3, &mut area);
        field(4, &polygon(&[&SQUARE]), &mut area);
        let mut farm = Vec::new();
        field(2, &[0, 1], &mut farm);
        int(3, 3, &mut farm);
        field(4, &polygon(&[&SQUARE]), &mut farm);
        let landuse = layer_tile("landuse", &[area, farm], &["class"], &["residential", "farmland"]);
        let place = layer_tile(
            "place",
            &[point(&[0, 0, 1, 2], [500, 600]), point(&[0, 1, 1, 2], [700, 600]), point(&[0, 0, 1, 2], [-20, 600])],
            &["class", "name"],
            &["village", "isolated_dwelling", "Zwieselstein"],
        );
        let town = decode(&[landuse, place].concat(), [14, 0, 0]).expect("a tile");
        assert_eq!(town.areas.len(), 1, "the residential area, not the farmland");
        assert_eq!(town.places.len(), 1, "the village on the tile, not the dwelling or one in the margin");
        assert_eq!(town.places[0].name, "Zwieselstein");
        assert_eq!(town.places[0].class, PlaceClass::Village);
    }

    #[test]
    fn a_village_is_its_built_up_cells_and_a_lone_barn_is_left_out() {
        // A village of 24 buildings over two cells (west of x 0 and east of it), and a barn up the slope.
        let mut outlines: Vec<Outline> =
            (0..24).map(|k| building(-60.0 + f64::from(k % 6) * 20.0, 10.0 + f64::from(k / 6) * 15.0)).collect();
        outlines.push(building(600.0, -500.0));
        let v = villages(&outlines, &[], &EQUATOR);
        assert_eq!(v.cells.len(), 2, "{:?}", v.cells);
        assert_eq!(v.houses.len(), 6, "a third of each cell's twelve, three at most a cell");
        assert!(v.houses.iter().all(|h| h.x < 100.0));
        assert!(v.near([0.0, 50.0]) && v.near([150.0, 50.0]), "a cell beside the village is near it");
        assert!(!v.near([606.0, -495.0]));
        // A few houses alone are no village, unless in a residential area with others round it.
        let few: Vec<Outline> = (0..3).map(|k| building(f64::from(k) * 20.0, 10.0)).collect();
        assert!(villages(&few, &[], &EQUATOR).cells.is_empty());
        let mut spread: Vec<Outline> = (0..12).map(|k| building(f64::from(k) * 79.0 - 400.0, 10.0)).collect();
        spread.extend(few);
        let m = 1.0 / MERCATOR_M;
        let area =
            vec![[0.5 - 500.0 * m, 0.5], [0.5 + 500.0 * m, 0.5], [0.5 + 500.0 * m, 0.5 + 80.0 * m], [0.5 - 500.0 * m, 0.5 + 80.0 * m]];
        assert!(villages(&spread, &[], &EQUATOR).cells.len() <= 1);
        assert!(villages(&spread, &[area], &EQUATOR).cells.len() >= 10);
    }

    #[test]
    fn a_village_is_outlined_round_its_cells_smoothly() {
        let v = |cells: &[(i64, i64)]| Villages { set: cells.iter().copied().collect(), ..Villages::default() };
        // An L of three cells: one ring of its 8 cell corners, cut three times (8 times as many points).
        let ring = &v(&[(0, 0), (1, 0), (0, 1)]).outlines();
        assert_eq!(ring.len(), 1);
        assert_eq!(ring[0].len(), 8 * 8);
        let (area, _) = area_and_middle(&ring[0]);
        assert!(area > 2.0 * CELL_M * CELL_M && area < 3.0 * CELL_M * CELL_M, "{area}");
        // Two cells touching at a corner are two; a ring of cells round a hole is one, painted whole.
        assert_eq!(v(&[(0, 0), (1, 1)]).outlines().len(), 2);
        let round: Vec<(i64, i64)> = (0..3).flat_map(|i| (0..3).map(move |j| (i, j))).filter(|&c| c != (1, 1)).collect();
        assert_eq!(v(&round).outlines().len(), 1);
    }

    #[test]
    fn places_are_named_once_and_hamlets_only_in_a_village() {
        let m = 1.0 / MERCATOR_M;
        let at = |x: f64, z: f64| [0.5 + x * m, 0.5 + z * m];
        let outlines: Vec<Outline> = (0..12).map(|k| building(f64::from(k % 4) * 15.0, f64::from(k / 4) * 15.0)).collect();
        let v = villages(&outlines, &[], &EQUATOR);
        let place = |name: &str, class, x, z| Place { name: name.into(), class, at: at(x, z) };
        let places = [
            place("Sölden", PlaceClass::Village, 20.0, 20.0),
            place("Sölden", PlaceClass::Village, 22.0, 20.0),
            place("Innerwald", PlaceClass::Hamlet, 30.0, 30.0),
            place("Außerwald", PlaceClass::Hamlet, 800.0, 800.0),
            place("Far", PlaceClass::Town, 5000.0, 0.0),
        ];
        let names: Vec<String> = labels(&places, &EQUATOR, &v).into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["Sölden", "Innerwald"]);
    }

    #[test]
    fn roads_are_kept_where_asked() {
        let road = Road { class: RoadClass::Minor, line: (0..6).map(|x| [f64::from(x), 0.0]).collect() };
        let kept = kept(&[road], |_, [x, _]| x != 2.0);
        assert_eq!(kept.iter().map(|r| r.line.len()).collect::<Vec<_>>(), [2, 3]);
    }

    // Clockwise on the tile (y down): an outer ring.
    const SQUARE: [[i64; 2]; 4] = [[100, 100], [300, 100], [300, 200], [100, 200]];

    #[test]
    fn buildings_are_read_and_holes_left_out() {
        let hole: [[i64; 2]; 4] = [[150, 120], [150, 180], [250, 180], [250, 120]];
        let pbf = tile("building", &[&SQUARE, &hole]);
        let outlines = decode(&pbf, [14, 8732, 5751]).expect("a tile").buildings;
        assert_eq!(outlines.len(), 1);
        let n = f64::from(1u32 << 14);
        let [mx, my] = outlines[0][0];
        assert!((mx - (8732.0 + 100.0 / 4096.0) / n).abs() < 1e-12);
        assert!((my - (5751.0 + 100.0 / 4096.0) / n).abs() < 1e-12);
    }

    #[test]
    fn other_layers_and_the_margin_are_left_out() {
        assert_eq!(decode(&tile("landuse", &[&SQUARE]), [14, 0, 0]).unwrap(), Town::default());
        let outside: [[i64; 2]; 4] = [[-60, 10], [-10, 10], [-10, 40], [-60, 40]];
        assert!(decode(&tile("building", &[&outside]), [14, 0, 0]).unwrap().buildings.is_empty());
    }

    #[test]
    fn a_broken_tile_is_none() {
        let mut pbf = tile("building", &[&SQUARE]);
        pbf.truncate(pbf.len() - 3);
        assert!(decode(&pbf, [14, 0, 0]).is_none());
    }

    #[test]
    fn roads_are_read_out_of_their_tunnels() {
        let keys = ["class", "brunnel"];
        let values = ["primary", "tunnel", "track"];
        let features = [
            road(&[0, 0], &[[0, 0], [100, 0], [100, 50]]),
            road(&[0, 0, 1, 1], &[[0, 100], [200, 100]]),
            road(&[0, 2], &[[0, 200], [200, 200]]),
        ];
        let town = decode(&layer_tile("transportation", &features, &keys, &values), [14, 0, 0]).expect("a tile");
        assert!(town.buildings.is_empty());
        assert_eq!(town.roads.len(), 1, "the primary road, not the tunnel or the track");
        assert_eq!(town.roads[0].class, RoadClass::Primary);
        assert_eq!(town.roads[0].line.len(), 3);
        let n = f64::from(1u32 << 14);
        assert!((town.roads[0].line[1][0] - 100.0 / 4096.0 / n).abs() < 1e-15);
    }

    #[test]
    fn roads_are_kept_in_the_valleys() {
        // Up a hillside from x 0 to 5, its height 500 m a step: kept up to 1900 m, so to x 3.
        let road = Road { class: RoadClass::Minor, line: (0..6).map(|x| [f64::from(x), 0.0]).collect() };
        let kept = below(&[road], |[x, _]| x * 500.0, 1900.0);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].line.len(), 4);
        // Over a pass and down again: two stretches.
        let pass = Road { class: RoadClass::Primary, line: (0..7).map(|x| [f64::from(x), 0.0]).collect() };
        let kept = below(&[pass], |[x, _]| 3000.0 - (x - 3.0).abs() * 600.0, 1900.0);
        assert_eq!(kept.iter().map(|r| r.line.len()).collect::<Vec<_>>(), [2, 2]);
    }

    #[test]
    fn a_house_stands_in_the_middle_along_its_long_wall() {
        // 20 m by 10 m, its long side east-west, 100 m east of the middle at the equator.
        let m = 1.0 / MERCATOR_M;
        let (x0, y0) = (0.5 + 90.0 * m, 0.5 - 5.0 * m);
        let outline = vec![[x0, y0], [x0 + 20.0 * m, y0], [x0 + 20.0 * m, y0 + 10.0 * m], [x0, y0 + 10.0 * m]];
        let houses = houses(&[outline], &EQUATOR);
        assert_eq!(houses.len(), 1);
        let h = houses[0];
        assert!((h.x - 100.0).abs() < 1e-6 && h.z.abs() < 1e-6, "{h:?}");
        assert!((h.area_m2 - 200.0).abs() < 1e-6);
        assert!(h.yaw.sin().abs() < 1e-9, "along x: {}", h.yaw);
    }

    #[test]
    fn tiles_cover_the_land_middle_first() {
        let (origin, unit) = ([0.5, 0.5], MERCATOR_M);
        let tiles = tiles_over(origin, unit, [0.0, 0.0], 3000.0);
        let n = f64::from(1u32 << ZOOM);
        let side = MERCATOR_M / n;
        let across = (6000.0 / side).ceil() as usize + 1;
        assert!(tiles.len() <= across * across && tiles.len() >= (across - 1) * (across - 1));
        assert_eq!(tiles[0][0], ZOOM);
        assert!(tiles.iter().all(|t| (f64::from(t[1]) / n - 0.5).abs() * MERCATOR_M < 3000.0 + side));
    }

    #[test]
    fn the_template_comes_from_the_tilejson() {
        let json = r#"{"tiles":["https://tiles.openfreemap.org/planet/2026/{z}/{x}/{y}.pbf"]}"#;
        let template = tile_template(json).unwrap();
        assert_eq!(tile_url(&template, [14, 1, 2]), "https://tiles.openfreemap.org/planet/2026/14/1/2.pbf");
        assert!(tile_template("{}").is_none());
    }
}
