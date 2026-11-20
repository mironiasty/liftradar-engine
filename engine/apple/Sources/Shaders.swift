import SwiftUI

// The engine's shaders in Metal Shading Language: the web engine's WGSL (web/src/animation/
// terrainLayer.ts, meshes.ts, rig.ts, scene.ts) written again for Metal, with the same bands,
// outlines and colors as Android's GLSL (android/.../engine/Shaders.kt). Built when the scene
// first draws, with the look's numbers written in, as the web's are.
//
// Metal's clip space and pictures are the web's: depth 0 to 1, a texture's first row at the top.

enum Shaders {
    private static func v(_ c: Color) -> String {
        let (r, g, b) = c.components
        return "float3(\(r), \(g), \(b))"
    }

    private typealias Shading = Look.Shading
    private typealias R = Look.Realistic
    private typealias T = Look.Realistic.Tuning
    private static func v3(_ c: [Double]) -> String { "float3(\(c.map { "\($0)" }.joined(separator: ", ")))" }
    /// The land's light in flat bands (look.json `shading.bandsFrom`, `bandsTo`, `bandsWeight`), of `light`.
    private static var bands: String {
        (0..<3).map { "\(Shading.bandsWeight[$0]) * smoothstep(\(Shading.bandsFrom[$0]), \(Shading.bandsTo[$0]), light)" }
            .joined(separator: " + ")
    }

    static var source: String {
        let f = Look.FantasyMap.self
        return """
        #include <metal_stdlib>
        using namespace metal;

        // ---------- What the passes are given ----------

        struct Land {
          float4x4 viewProj;
          float4 eye;
          float4 sunDir;
          float4 sunColor;
          float4 fog;   // near, far, time, trackStep
          float4 grid;  // n, spacing, lightSize
          float4 real;  // the realistic map's detail tile: cells across, slope gain, side
        };
        struct SkyU {
          float4x4 invViewProj;
          float4 sunDir;
          float4 sunColor;
        };
        struct Grooves {
          float4 a;     // time, sampleS, halfSize, halfM
          int4 b;       // maxCount
        };
        struct Lines {
          float4x4 viewProj;
          float4 viewPx;  // w, h
          float4 trail;   // time, sampleS, fadePower, minAlpha
          float4 width;   // trail width px, a cable's half width px
          int4 counts;    // trailCount, runCount
          float4 ramp[6]; // r, g, b, km/h
          float4 outline;
          float4 color;   // the cables', and their alpha
        };
        struct Model {
          float4x4 viewProj;
          float4 sunDir;
          float4 sunColor;
          float4 flatColor;
          float4 p;   // unit, grow, flat (1: outline or halo), 0
          float4 fig; // viewPx.y, height, ink, inkPx
        };

        // ---------- Shared ----------

        float2 corner(uint v) {
          return float2((v == 1 || v == 4 || v == 5) ? 1.0 : -1.0, (v == 2 || v == 3 || v == 5) ? 1.0 : -1.0);
        }

        float4 sampleAt(device const float4 *points, device const float4 *runs, int run, float f) {
          float4 r = runs[run];
          int i = int(floor(f));
          int count = int(r.y);
          float4 s0 = points[int(r.x) + i];
          float4 s1 = points[int(r.x) + min(i + 1, count - 1)];
          return mix(s0, s1, f - floor(f));
        }

        struct Heights {
          device const float *h;
          int n;
          float spacing;
          float cell(int c, int r) const { return h[clamp(r, 0, n - 1) * n + clamp(c, 0, n - 1)]; }
          float halfSize() const { return float(n - 1) * spacing * 0.5; }
          float at(float x, float z) const {
            float fx = (x + halfSize()) / spacing;
            float fz = (z + halfSize()) / spacing;
            int c = int(floor(fx));
            int r = int(floor(fz));
            float tx = fx - floor(fx);
            float tz = fz - floor(fz);
            return mix(mix(cell(c, r), cell(c + 1, r), tx), mix(cell(c, r + 1), cell(c + 1, r + 1), tx), tz);
          }
        };

        struct Plain { float4 pos [[position]]; };

        vertex Plain fullScreen(uint v [[vertex_id]]) {
          float2 p = v == 1 ? float2(3.0, -1.0) : v == 2 ? float2(-1.0, 3.0) : float2(-1.0, -1.0);
          return { float4(p, 0.0, 1.0) };
        }

        // ---------- The light map: each texel marches toward the sun over the heights ----------

        fragment float4 shadowFragment(Plain in [[stage_in]], constant Land &u [[buffer(0)]], device const float *heights [[buffer(1)]]) {
          Heights hs = { heights, int(u.grid.x), u.grid.y };
          float2 uv = in.pos.xy / u.grid.z;
          float hsz = hs.halfSize();
          float x = uv.x * 2.0 * hsz - hsz;
          float z = uv.y * 2.0 * hsz - hsz;
          float3 sun = u.sunDir.xyz;
          float3 start = float3(x, hs.at(x, z) + hs.spacing * 0.5, z);
          float light = 1.0;
          float t = hs.spacing;
          for (int i = 0; i < 48; i++) {
            float3 p = start + sun * t;
            if (abs(p.x) > hsz || abs(p.z) > hsz) break;
            light = min(light, (10.0 * (p.y - hs.at(p.x, p.z))) / t);
            t = t * 1.1 + hs.spacing * 0.5;
          }
          return float4(float3(smoothstep(0.0, 1.0, clamp(light, 0.0, 1.0))), 1.0);
        }

        // ---------- The land ----------

        struct LandOut { float4 pos [[position]]; float3 normal; float3 world; };

        vertex LandOut terrainVertex(uint v [[vertex_id]], constant Land &u [[buffer(0)]], device const float *heights [[buffer(1)]]) {
          Heights hs = { heights, int(u.grid.x), u.grid.y };
          // Drawn indexed, a grid point an index, so each point's heights are read once, not six times.
          int col = int(v) % hs.n;
          int row = int(v) / hs.n;
          float3 world = float3(float(col) * hs.spacing - hs.halfSize(), hs.cell(col, row), float(row) * hs.spacing - hs.halfSize());
          float dx = hs.cell(col + 1, row) - hs.cell(col - 1, row);
          float dz = hs.cell(col, row + 1) - hs.cell(col, row - 1);
          LandOut out;
          out.normal = normalize(float3(-dx, 2.0 * hs.spacing, -dz));
          out.world = world;
          out.pos = u.viewProj * float4(world, 1.0);
          return out;
        }

        constant bool SNOW [[function_constant(0)]];
        constant bool FANTASY [[function_constant(1)]];
        constant bool REALISTIC [[function_constant(2)]];

        constant float3 CARTOON_SKY = \(v3(Shading.sky));
        constant float3 FANTASY_SKY = \(v(f.sky));
        constant float3 PAPER = \(v(f.paper));
        constant float3 STAIN = \(v(f.paperStain));
        constant float3 LOWLAND = \(v(f.lowland));
        constant float3 ROCK = \(v(f.rock));
        constant float3 INK = \(v(f.ink));
        constant float3 FOREST = \(v(f.forest));
        constant float3 OLD_WATER = \(v(f.water));
        constant float3 OLD_DEEP = \(v(f.waterDeep));
        constant float3 TRACK_INK = \(v(f.trail[2]));
        constant float3 PAPER_SHADE = \(v(f.shade)) / \(v(f.paper));
        constant float CONTOUR_M = \(f.contourM);
        constant float TREELINE_M = \(Look.Pines.treelineM);
        constant float3 SHALLOWS = \(v3(Shading.Water.shallows));
        constant float3 WATER = \(v3(Shading.Water.water));
        constant float3 DEEP = \(v3(Shading.Water.deep));
        constant float SHALLOWS_PX = \(Shading.Water.shallowsPx);
        constant float DEEP_PX = \(Shading.Water.deepPx);
        constant float EDGE_HAZE = \(Shading.edgeHaze);
        constant float GROOVE_STEEP = \(Shading.Groove.steep);

        // ---------- The realistic map (terrainLayer.ts, realistic.ts): linear light, its tone curve, its sky ----------

        constant float3 R_SKY_AMBIENT = \(v3(R.skyAmbient));
        constant float3 R_ZENITH = \(v3(R.zenith));
        constant float3 R_HORIZON = \(v3(R.horizon));
        constant float3 R_DUSK = \(v3(R.dusk));
        constant float3 R_SNOW = \(v3(R.snow));
        constant float3 R_ROCK = \(v3(R.rock));
        constant float3 R_ROCK_PALE = \(v3(R.rockPale));
        constant float3 R_FOREST = \(v3(R.forestFloor));

        float3 aces(float3 x) {
          float3 a = x * (x * 2.51 + 0.03);
          float3 b = x * (x * 2.43 + 0.59) + 0.14;
          return pow(clamp(a / b, 0.0, 1.0), float3(1.0 / 2.2));
        }
        float3 agx(float3 x) {
          float3x3 inset = float3x3(float3(0.842479, 0.0423282, 0.0423757), float3(0.0784336, 0.878469, 0.0784336), float3(0.0792237, 0.0791661, 0.879143));
          float3x3 outset = float3x3(float3(1.196879, -0.0528969, -0.0529716), float3(-0.0980209, 1.151903, -0.0980435), float3(-0.0990297, -0.0989612, 1.151074));
          float3 t = (clamp(log2(max(inset * x, float3(1e-10))), -12.47393, 4.026069) + 12.47393) / 16.5;
          float3 t2 = t * t;
          float3 t4 = t2 * t2;
          float3 curve = 15.5 * t4 * t2 - 40.14 * t4 * t + 31.96 * t4 - 6.868 * t2 * t + 0.4298 * t2 + 0.1191 * t - 0.00232;
          return clamp(outset * curve, 0.0, 1.0);
        }
        float3 toScreen(float3 x) {
          float3 e = x * \(T.exposure);
          return \(T.tonemap > 0.5 ? "agx(e)" : "aces(e)");
        }
        float3 skyColor(float3 dir, float3 sun, float3 sunColor) {
          float up = max(dir.y, 0.0);
          float cosSun = max(dot(dir, sun), 0.0);
          float low = 1.0 - smoothstep(0.02, 0.35, sun.y);
          float3 horizon = mix(R_HORIZON, R_HORIZON * R_DUSK * 1.6, low * pow(cosSun, 3.0) * 0.8);
          float3 base = mix(horizon, R_ZENITH, pow(up, 0.45));
          float3 sunLin = pow(sunColor, float3(2.2));
          float3 glow = sunLin * (pow(cosSun, 8.0) * 0.25 + pow(cosSun, 90.0) * 0.8);
          float3 disc = sunLin * (smoothstep(0.99975, 0.9999, cosSun) * 30.0 * \(T.sunDisc));
          return base + (glow + disc) * smoothstep(-0.05, 0.02, dir.y);
        }
        /// A model's sRGB color lit on the realistic map, ready for the screen.
        float3 realModel(float3 color, float3 normal, float3 sunDir, float3 sunColor) {
          float3 n = normalize(normal);
          float3 sun = pow(sunColor, float3(2.2)) * (\(T.sunStrength) * max(dot(n, sunDir), 0.0));
          float daylight = 0.35 + 0.65 * smoothstep(-0.05, 0.4, sunDir.y);
          float3 sky = R_SKY_AMBIENT * (\(T.skyStrength) * daylight * (0.55 + 0.45 * n.y));
          return toScreen(pow(color, float3(2.2)) * (sun + sky));
        }
        float pisteMaskAt(texture2d<float> map, sampler s, float2 uv) {
          float3 c = map.sample(s, uv).xyz;
          return smoothstep(0.04, 0.15, 1.0 - min(min(c.x, c.y), c.z));
        }
        /// Inside a piste with land that isn't within `reach` (in uv) of it: its edge, as wide as the reach.
        float pisteEdgeAt(texture2d<float> map, sampler s, float2 uv, float reach) {
          float outside = min(min(pisteMaskAt(map, s, uv + float2(reach, 0.0)), pisteMaskAt(map, s, uv - float2(reach, 0.0))),
            min(pisteMaskAt(map, s, uv + float2(0.0, reach)), pisteMaskAt(map, s, uv - float2(0.0, reach))));
          return pisteMaskAt(map, s, uv) * (1.0 - outside);
        }

        /// The detail tile at a place in its coarsest cells: smooth noise, and its slope per cell.
        float3 detailAt(texture2d<float> detail, float2 c, float cells, float gain) {
          constexpr sampler repeat(filter::linear, mip_filter::linear, address::repeat);
          float4 t = detail.sample(repeat, c / cells);
          return float3(t.x, (t.yz - 0.5) / gain);
        }
        /// The tile's white noise for a whole-numbered cell.
        float whiteAt(texture2d<float> detail, float2 c, float side) {
          float2 w = c - floor(c / side) * side;
          return detail.read(uint2(w)).w;
        }

        /// The realistic map's land (terrainLayer.ts realSnowFragment, the same steps).
        float3 realLand(float3 n, float3 world, float2 uv, float sunlight, constant Land &u,
            texture2d<float> tracks, texture2d<float> map, texture2d<float> look, texture2d<float> detail, texture2d<float> picked) {
          constexpr sampler linear(filter::linear, address::clamp_to_edge);
          float cells = u.real.x, gain = u.real.y, side = u.real.z;
          float3 sunDir = u.sunDir.xyz;
          float4 lk = look.sample(linear, uv);
          float4 track = tracks.sample(linear, uv);
          float metresPerPx = fwidth(world.x) + fwidth(world.z);
          float fbm = detailAt(detail, world.xz / 7.0, cells, gain).x;
          float big = detailAt(detail, world.xz / 60.0 + float2(11.0, 5.0), cells, gain).x;
          float steep = 1.0 - n.y;
          float flatness = max(length(n.xz), 0.001);
          float north = (-n.z / flatness) * smoothstep(0.03, 0.15, steep);
          float hollow = (lk.y - 0.5) * 0.6 + (lk.z - 0.5) * 0.4;
          float shift = clamp(hollow * \(T.gullySnow) * 0.3 + north * \(T.northSnow) * 0.08 + (fbm - 0.5) * 0.16 * \(T.detail) + (big - 0.5) * 0.06, -0.14, 0.2);
          float rock = smoothstep(\(T.rockFrom) + shift, \(T.rockTo) + shift, steep);
          float3 pisteColor = map.sample(linear, uv).xyz;
          float piste = pisteMaskAt(map, linear, uv);
          // A thin line in the difficulty colour along each piste's edge, about two pixels wide however
          // near (terrainLayer.ts): the edge's reach measured on the ground, a pixel and a half.
          float line = pisteEdgeAt(map, linear, uv, (metresPerPx * 0.75) / ((u.grid.x - 1.0) * u.grid.y)) * \(T.pisteAccent) * 0.8;
          // Its colour: near the edge the picture's colour can be part white, so the hue is taken back
          // to the pistes' own paleness, then deepened.
          float3 away = 1.0 - pisteColor;
          float3 hue = 1.0 - away / max(max(max(away.x, away.y), away.z), 0.0001) * 0.3;
          float3 accent = pow(hue, float3(4.0 * 2.2));
          // The whole piste in a paler wash of it, lit as the snow is (u.real.w, pisteFill; none on a day): up
          // to 1 how much of it, above 1 the wash deeper too.
          float3 paler = mix(float3(1.0), pow(hue, float3(1.5 * 2.2 * max(u.real.w, 1.0))), piste * min(u.real.w, 1.0));
          // The picked piste in its colour in full, as its edge is (within the piste's own edges: the mask's are wider).
          float3 wash = mix(paler, accent, picked.sample(linear, uv).x * piste);
          float ragged = smoothstep(0.25, 0.6, lk.w + (fbm - 0.5) * 0.35);
          float afar = smoothstep(0.5, 3.0, metresPerPx);
          float forest = ragged * afar * (1.0 - smoothstep(0.35, 0.6, steep)) * (1.0 - piste) * \(T.forest);
          float2 q = mix(float2(world.x / 1.2, world.z / 6.0), world.xz / 3.0, rock);
          float2 slope = detailAt(detail, q, cells, gain).yz * 0.8;
          float near = 1.0 - smoothstep(1.5, 6.0, metresPerPx);
          float bump = \(T.detail) * near * mix(0.07 * (1.0 - piste * min(\(T.groomed), 1.0)), 0.9, rock);
          float trackStep = u.fog.w;
          float2 across = float2(
            tracks.sample(linear, uv + float2(trackStep, 0.0)).x - tracks.sample(linear, uv - float2(trackStep, 0.0)).x,
            tracks.sample(linear, uv + float2(0.0, trackStep)).x - tracks.sample(linear, uv - float2(0.0, trackStep)).x);
          float3 nn = normalize(n + float3(slope.x, 0.0, slope.y) * bump + float3(across.x, 0.0, across.y) * GROOVE_STEEP);
          float strata = detailAt(detail, float2(world.y / 2.5 + fbm * 3.0, world.x / 300.0), cells, gain).x;
          float3 rockAlbedo = mix(R_ROCK, R_ROCK_PALE, clamp(strata * fbm * 1.6 * \(T.detail), 0.0, 1.0));
          float3 snowAlbedo = R_SNOW * (1.0 + piste * 0.04 * \(T.groomed) - (1.0 - piste) * (fbm - 0.5) * 0.06);
          float3 pressed = snowAlbedo * mix(1.0, 0.86, smoothstep(\(Shading.Groove.floorFrom), \(Shading.Groove.floorTo), track.x));
          float3 snowy = mix(pressed * wash, accent, line);
          float3 ground = mix(mix(snowy, R_FOREST * (0.6 + fbm * 0.8), forest), rockAlbedo, rock);
          float3 sunLin = pow(u.sunColor.xyz, float3(2.2)) * \(T.sunStrength);
          float ndl = dot(nn, sunDir);
          float wrapped = clamp((ndl + \(T.wrap)) / (1.0 + \(T.wrap)), 0.0, 1.0);
          float diffuse = mix(wrapped, max(ndl, 0.0), max(rock, forest));
          float ao = clamp(1.0 - (1.0 - lk.x) * 1.8 * \(T.aoStrength), 0.1, 1.0);
          float daylight = 0.35 + 0.65 * smoothstep(-0.05, 0.4, sunDir.y);
          float3 skyLight = R_SKY_AMBIENT * (\(T.skyStrength) * daylight * (0.55 + 0.45 * nn.y) * ao);
          float3 rgb = ground * (sunLin * (diffuse * sunlight) + skyLight);
          float3 V = normalize(u.eye.xyz - world);
          float2 cell = floor(world.xz / 0.6);
          float lucky = step(0.97, whiteAt(detail, cell, side));
          float3 facet = normalize(n + float3(whiteAt(detail, cell + float2(101.0, 37.0), side) - 0.5, 0.3, whiteAt(detail, cell + float2(53.0, 179.0), side) - 0.5) * 0.7);
          float glint = pow(max(dot(reflect(-sunDir, facet), V), 0.0), 40.0);
          float sparkle = lucky * glint * sunlight * (1.0 - rock) * (1.0 - forest) * (1.0 - smoothstep(0.3, 1.2, metresPerPx)) * \(T.sparkle) * 4.0;
          rgb += sunLin * sparkle;
          float3 toLand = world - u.eye.xyz;
          float3 behind = skyColor(normalize(float3(toLand.x, max(toLand.y, 0.0), toLand.z)), sunDir, u.sunColor.xyz);
          float air = 1.0 - exp((-length(toLand) / u.fog.y) * 1.1 * \(T.haze));
          float edgeOf = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
          float fade = max(air * 0.9, smoothstep(0.5 - EDGE_HAZE, 0.5 - 0.01, edgeOf));
          return toScreen(mix(rgb, behind * 0.95, fade));
        }


        float hash2(float2 p) { return fract(sin(dot(p, float2(127.1, 311.7))) * 43758.5453); }
        float valueNoise(float2 p) {
          float2 i = floor(p);
          float2 f = fract(p);
          float2 u = f * f * (3.0 - 2.0 * f);
          return mix(mix(hash2(i), hash2(i + float2(1.0, 0.0)), u.x), mix(hash2(i + float2(0.0, 1.0)), hash2(i + float2(1.0, 1.0)), u.x), u.y);
        }
        float isoLine(float v, float width) {
          float f = fract(v);
          float dist = min(f, 1.0 - f);
          float w = fwidth(v);
          return (1.0 - smoothstep(w * width * 0.5, w * (width * 0.5 + 1.0), dist)) * (1.0 - smoothstep(0.12, 0.3, w));
        }
        float bands(float light) {
          return \(bands);
        }

        float3 parchment(float3 w, float spacing) {
          float2 p = w.xz / (spacing * 9.0);
          float blot = valueNoise(p) * 0.65 + valueNoise(p * 2.7) * 0.35;
          return mix(PAPER, STAIN, smoothstep(0.35, 0.9, blot) * 0.55);
        }
        float3 inked(float3 rgb, float3 w, float l, float strength, float spacing) {
          float3 shaded = mix(rgb * PAPER_SHADE, rgb, 0.3 + 0.7 * l);
          float hatch = isoLine((w.x - w.z) / (spacing * 1.4), 1.1) * (1.0 - smoothstep(0.3, 0.6, l)) * 0.25;
          float contour = max(isoLine(w.y / CONTOUR_M, 1.0) * 0.3, isoLine(w.y / (CONTOUR_M * 5.0), 1.8) * 0.5);
          return mix(shaded, INK, max(hatch, contour) * strength);
        }

        fragment float4 terrainFragment(LandOut in [[stage_in]], constant Land &u [[buffer(0)]],
            texture2d<float> light [[texture(0)]], texture2d<float> tracks [[texture(1)]], texture2d<float> map [[texture(2)]],
            texture2d<float> look [[texture(3)]], texture2d<float> detail [[texture(4)]], texture2d<float> picked [[texture(5)]]) {
          constexpr sampler linear(filter::linear, address::clamp_to_edge);
          float3 sky = FANTASY ? FANTASY_SKY : CARTOON_SKY;
          float spacing = u.grid.y;
          float3 n = normalize(in.normal);
          float3 world = in.world;
          float2 uv = world.xz / ((u.grid.x - 1.0) * spacing) + 0.5;
          float sunlight = light.sample(linear, uv).x;
          if (REALISTIC) return float4(realLand(n, world, uv, sunlight, u, tracks, map, look, detail, picked), 1.0);
          float3 sunDir = u.sunDir.xyz;
          float fog = smoothstep(u.fog.x, u.fog.y, length(world - u.eye.xyz));
          float edge = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
          float haze = smoothstep(0.5 - EDGE_HAZE, 0.5 - 0.01, edge);
          float facing = dot(n, normalize(u.eye.xyz - world));
          float ridge = 1.0 - smoothstep(\(Shading.RidgeInk.facingFrom), \(Shading.RidgeInk.facingTo), facing);
          if (SNOW && !FANTASY) {
            float step = u.fog.w;
            float4 track = tracks.sample(linear, uv);
            float2 across = float2(
              tracks.sample(linear, uv + float2(step, 0.0)).x - tracks.sample(linear, uv - float2(step, 0.0)).x,
              tracks.sample(linear, uv + float2(0.0, step)).x - tracks.sample(linear, uv - float2(0.0, step)).x);
            float3 pressed = normalize(n + float3(across.x, 0.0, across.y) * GROOVE_STEEP);
            float wall = (dot(pressed, sunDir) - dot(n, sunDir)) * mix(\(Shading.Groove.wallInShadow), 1.0, sunlight);
            float l = bands(max(dot(n, sunDir), 0.0) * sunlight);
            float3 piste = map.sample(linear, uv).xyz;
            float3 snow = mix(\(v3(Shading.snowShade)), float3(1.0) * u.sunColor.xyz, l) * piste;
            float3 rock = mix(\(v3(Shading.Rock.shade)), \(v3(Shading.Rock.lit)) * u.sunColor.xyz, l);
            float bare = smoothstep(\(Shading.Rock.steepFrom), \(Shading.Rock.steepTo), n.y);
            float3 floorColor = mix(snow, snow * mix(\(v3(Shading.Groove.packed)), \(v3(Shading.Groove.packedFast)), track.w), smoothstep(\(Shading.Groove.floorFrom), \(Shading.Groove.floorTo), track.x));
            float3 shaded = mix(floorColor, floorColor * \(v3(Shading.Groove.wallShade)), clamp(-wall * \(Shading.Groove.wallStrength), 0.0, 1.0));
            float3 rgb = mix(mix(shaded, rock, bare), \(v3(Shading.RidgeInk.color)), ridge * \(Shading.RidgeInk.strength));
            return float4(mix(rgb, sky, fog), 1.0);
          }
          if (SNOW) {
            float4 track = tracks.sample(linear, uv);
            float l = bands(max(dot(n, sunDir), 0.0) * sunlight);
            float3 paper = parchment(world, spacing);
            float below = 1.0 - smoothstep(TREELINE_M - 700.0, TREELINE_M - 100.0, world.y);
            float3 land = mix(paper, mix(paper, LOWLAND, 0.6), below);
            float bare = smoothstep(\(Shading.Rock.steepFrom), \(Shading.Rock.steepTo), n.y);
            float3 piste = map.sample(linear, uv).xyz;
            float3 drawn = inked(mix(land * mix(float3(1.0), piste, 0.6), ROCK, bare * 0.85), world, l, 1.0, spacing);
            float3 outlined = mix(drawn, INK, smoothstep(0.35, 0.55, track.y) * 0.9);
            float3 grooved = mix(outlined, mix(drawn, TRACK_INK, mix(0.55, 0.95, track.w)), smoothstep(0.4, 0.6, track.x));
            return float4(mix(mix(mix(grooved, INK, ridge * 0.85), sky, fog), sky, haze), 1.0);
          }
          float4 mapColor = map.sample(linear, uv);
          float shore = mapColor.w * 255.0;
          float isLake = smoothstep(0.3, 1.3, shore);
          if (FANTASY) {
            float3 street = mapColor.xyz;
            float l = bands(max(dot(n, sunDir), 0.0) * sunlight);
            float lum = dot(street, float3(0.3, 0.59, 0.11));
            float woods = smoothstep(0.02, 0.1, street.y - max(street.x, street.z));
            float3 paper = parchment(world, spacing);
            float3 toned = mix(ROCK, paper, smoothstep(0.1, 0.8, lum));
            float3 land = inked(mix(toned, FOREST * paper, woods * 0.5), world, mix(0.55, 1.0, l), 0.7, spacing);
            float3 water = mix(OLD_WATER, OLD_DEEP, smoothstep(SHALLOWS_PX, DEEP_PX, shore));
            float3 lake = mix(water, INK, isoLine(shore / 6.0, 1.0) * 0.35 * (1.0 - smoothstep(18.0, 30.0, shore)));
            return float4(mix(mix(mix(land, lake, isLake), sky, fog), sky, haze), 1.0);
          }
          float l = max(dot(n, sunDir), 0.0) * sunlight;
          float3 land = mapColor.xyz * mix(\(Shading.Street.shade), \(Shading.Street.lit), bands(l));
          float3 blue = mix(mix(SHALLOWS, WATER, smoothstep(SHALLOWS_PX - 1.0, SHALLOWS_PX + 1.0, shore)), DEEP,
            smoothstep(DEEP_PX - 1.0, DEEP_PX + 1.0, shore));
          float2 ripple = world.xz / (spacing * 4.0);
          float t = u.fog.z;
          float glint = sin(ripple.x + t * 0.8 + sin(ripple.y * 0.7) * 2.0) * sin(ripple.y * 1.7 - t * 0.5 + sin(ripple.x * 0.5));
          float3 lake = mix(blue, \(v3(Shading.Water.glint)), smoothstep(0.93, 0.98, glint) * \(Shading.Water.glintStrength));
          return float4(mix(mix(mix(land, lake, isLake), sky, fog), sky, haze), 1.0);
        }

        // ---------- Grooves: every piece of every run skied so far, as a capsule over the land ----------

        struct GrooveOut { float4 pos [[position]]; float2 local; float length; float speed; };
        constant float GROOVE_OUTLINE = \(Shading.Groove.outline);

        vertex GrooveOut grooveVertex(uint v [[vertex_id]], uint inst [[instance_id]], constant Grooves &u [[buffer(0)]],
            device const float4 *points [[buffer(1)]], device const float4 *runs [[buffer(2)]]) {
          int maxCount = u.b.x;
          int run = int(inst) / maxCount;
          int i = int(inst) % maxCount;
          float4 r = runs[run];
          float now = (u.a.x - r.z) / u.a.y;
          GrooveOut out = { float4(2.0, 2.0, 2.0, 1.0), float2(0.0), 0.0, 0.0 };
          if (i + 1 < int(r.y) && float(i) < now) {
            float4 a = sampleAt(points, runs, run, float(i));
            float4 b = sampleAt(points, runs, run, min(float(i + 1), now));
            float2 along = b.xz - a.xz;
            float len = length(along);
            if (len < 0.001) along = float2(1.0, 0.0);
            along = normalize(along);
            float2 across = float2(-along.y, along.x);
            float2 c = corner(v);
            float padM = u.a.w * GROOVE_OUTLINE;
            float alongM = c.x > 0.0 ? len + padM : -padM;
            float acrossM = c.y * padM;
            float2 world = a.xz + along * alongM + across * acrossM;
            float2 uv = world / (2.0 * u.a.z) + 0.5;
            out.pos = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
            out.local = float2(alongM, acrossM);
            out.length = len;
            out.speed = clamp(b.w / \(Shading.Groove.fastKmh), 0.0, 1.0);
          }
          return out;
        }

        fragment float4 grooveFragment(GrooveOut in [[stage_in]], constant Grooves &u [[buffer(0)]]) {
          float halfM = u.a.w;
          float dist = length(float2(in.local.x - clamp(in.local.x, 0.0, in.length), in.local.y));
          float groove = smoothstep(halfM, halfM * 0.7, dist);
          float outline = smoothstep(halfM * GROOVE_OUTLINE, halfM * (GROOVE_OUTLINE - 0.25), dist);
          return float4(groove, outline, 0.0, outline * in.speed);
        }

        // ---------- A ride's trail through its recorded points, outlined, faded with age ----------

        struct LineOut { float4 pos [[position]]; float4 color; float2 uv; };

        float3 speedColor(constant Lines &u, float kmh) {
          float3 c = u.ramp[0].xyz;
          for (int i = 1; i < 6; i++) {
            float4 lo = u.ramp[i - 1];
            float4 hi = u.ramp[i];
            if (kmh > lo.w) c = mix(lo.xyz, hi.xyz, clamp((kmh - lo.w) / (hi.w - lo.w), 0.0, 1.0));
          }
          return c;
        }

        vertex LineOut trailVertex(uint v [[vertex_id]], uint inst [[instance_id]], constant Lines &u [[buffer(0)]],
            device const float4 *points [[buffer(1)]], device const float4 *runs [[buffer(2)]]) {
          int trailCount = u.counts.x;
          int perRun = trailCount + 1;
          int allTrails = perRun * u.counts.y;
          bool outline = int(inst) < allTrails;
          int piece = int(inst) % allTrails;
          int run = piece / perRun;
          int seg = piece % perRun;
          float4 r = runs[run];
          float2 c = corner(v);
          LineOut out = { float4(2.0, 2.0, 2.0, 1.0), float4(0.0), c };
          float now = (u.trail.x - r.z) / u.trail.y;
          float last = r.y - 1.0;
          if (seg > 0 && now >= 0.0) {
            float fHead = min(now, last);
            int iHead = int(floor(fHead));
            float newerF = fHead;
            int olderIndex = iHead;
            if (seg > 1) {
              newerF = float(iHead - seg + 2);
              olderIndex = iHead - seg + 1;
            }
            if (olderIndex >= 0) {
              float4 s0 = sampleAt(points, runs, run, newerF);
              float4 s1 = sampleAt(points, runs, run, float(olderIndex));
              float4 c0 = u.viewProj * float4(s0.xyz, 1.0);
              float4 c1 = u.viewProj * float4(s1.xyz, 1.0);
              c0.z -= 0.0015 * c0.w;
              c1.z -= 0.0015 * c1.w;
              float2 px = u.viewPx.xy;
              float2 dir = (c1.xy / c1.w - c0.xy / c0.w) * px;
              if (length(dir) < 0.0001) dir = float2(1.0, 0.0);
              dir = normalize(dir);
              float age = clamp((now - newerF) / float(trailCount), 0.0, 1.0);
              float halfWidth = u.width.x * 0.5 * (1.0 - age * 0.3) + (outline ? 2.2 : 0.5);
              float4 at = c.y > 0.0 ? c1 : c0;
              float2 offset = float2(-dir.y, dir.x) * (halfWidth * c.x * 2.0) / px;
              out.pos = float4(at.xy + offset * at.w, at.z, at.w);
              float fade = max(pow(1.0 - age, u.trail.z), u.trail.w) * 0.9;
              out.color = float4(outline ? u.outline.xyz : speedColor(u, s0.w), fade);
            }
          }
          return out;
        }

        fragment float4 trailFragment(LineOut in [[stage_in]]) {
          float alpha = in.color.w * smoothstep(1.0, 0.15, abs(in.uv.x));
          return float4(in.color.xyz * alpha, alpha);
        }

        // ---------- Cables: thin lines with true depth ----------

        vertex LineOut cableVertex(uint v [[vertex_id]], uint inst [[instance_id]], constant Lines &u [[buffer(0)]],
            device const float4 *ends [[buffer(1)]]) {
          float2 c = corner(v);
          float4 c0 = u.viewProj * float4(ends[inst * 2].xyz, 1.0);
          float4 c1 = u.viewProj * float4(ends[inst * 2 + 1].xyz, 1.0);
          float2 px = u.viewPx.xy;
          float2 dir = (c1.xy / c1.w - c0.xy / c0.w) * px;
          if (length(dir) < 0.0001) dir = float2(1.0, 0.0);
          dir = normalize(dir);
          float4 at = c.y > 0.0 ? c1 : c0;
          float2 offset = float2(-dir.y, dir.x) * (2.0 * u.width.y * c.x) / px;
          return { float4(at.xy + offset * at.w, at.z, at.w), u.color, c };
        }

        fragment float4 cableFragment(LineOut in [[stage_in]]) {
          return float4(in.color.xyz, in.color.w * smoothstep(1.0, 0.3, abs(in.uv.x)));
        }

        // ---------- Solid models: toon bands, an ink outline and a white halo (meshes.ts) ----------

        struct ModelOut { float4 pos [[position]]; float3 normal; float3 color; };
        constant float3 SHADE = \(v3(Shading.Models.shade));

        float3 turnModel(float3 v, float yaw, float pitch) {
          float y = v.y * cos(pitch) + v.z * sin(pitch);
          float z = v.z * cos(pitch) - v.y * sin(pitch);
          return float3(v.x * cos(yaw) + z * sin(yaw), y, z * cos(yaw) - v.x * sin(yaw));
        }

        // A vertex: position + stretch, normal + bone, r g b + tint, outline direction.
        vertex ModelOut meshVertex(uint v [[vertex_id]], uint inst [[instance_id]], constant Model &u [[buffer(0)]],
            device const float4 *vertices [[buffer(1)]], device const float4 *instances [[buffer(2)]]) {
          float4 one = instances[inst * 2];
          float4 two = instances[inst * 2 + 1];
          float4 position = vertices[v * 4];
          float3 outward = vertices[v * 4 + 3].xyz;
          float3 local = (float3(position.x, position.y - position.w * two.y, position.z) + outward * u.p.y) * two.z;
          float3 world = one.xyz + turnModel(local, one.w, two.x) * u.p.x;
          return { u.viewProj * float4(world, 1.0), turnModel(vertices[v * 4 + 1].xyz, one.w, two.x), vertices[v * 4 + 2].xyz };
        }

        fragment float4 modelFragment(ModelOut in [[stage_in]], constant Model &u [[buffer(0)]]) {
          if (u.p.z > 0.5) return float4(u.flatColor.xyz, 1.0);
          if (u.p.w > 0.5) return float4(realModel(in.color, in.normal, u.sunDir.xyz, u.sunColor.xyz), 1.0); // the realistic map
          float sun = dot(normalize(in.normal), u.sunDir.xyz);
          float3 lit = SHADE + u.sunColor.xyz * \(Shading.Models.sunTint);
          float band = smoothstep(\(Shading.Models.bandFrom), \(Shading.Models.bandTo), sun);
          float bright = 1.0 + \(Shading.Models.highlight) * smoothstep(\(Shading.Models.highlightFrom), \(Shading.Models.highlightTo), sun);
          return float4(in.color * mix(SHADE, lit, band) * bright, 1.0);
        }

        // ---------- Figures: rigid parts on bones, never smaller than a few pixels (rig.ts) ----------

        constant float SCALE = \(Look.SkierMesh.scale);
        constant float MIN_HEIGHT_PX = \(Look.SkierMesh.minHeightPx);
        constant float PX_PER_UNIT_DEPTH = \(0.5 / tan(Double.pi / 8));

        float3 turnYaw(float3 v, float yaw) { return float3(v.x * cos(yaw) + v.z * sin(yaw), v.y, v.z * cos(yaw) - v.x * sin(yaw)); }

        // An instance: at + yaw, jacket.
        vertex ModelOut figureVertex(uint v [[vertex_id]], uint inst [[instance_id]], constant Model &u [[buffer(0)]],
            device const float4 *vertices [[buffer(1)]], device const float4 *instances [[buffer(2)]],
            device const float4x4 *bones [[buffer(3)]], constant int &boneCount [[buffer(4)]]) {
          float4 one = instances[inst * 2];
          float4 tint = instances[inst * 2 + 1];
          float4 normal = vertices[v * 4 + 1];
          float4 paint = vertices[v * 4 + 2];
          float4x4 m = bones[int(inst) * boneCount + int(normal.w + 0.5)];
          float4 c = u.viewProj * float4(one.xyz, 1.0);
          float unit = u.p.x;
          float pxPerUnit = (unit * u.fig.x * PX_PER_UNIT_DEPTH) / max(c.w, 0.0001);
          float grow = max(1.0, MIN_HEIGHT_PX / (u.fig.y * pxPerUnit));
          float unitsPerPx = 1.0 / (pxPerUnit * grow);
          float3 posed = (m * float4(vertices[v * 4].xyz, 1.0)).xyz * SCALE;
          float3 outward = (m * float4(vertices[v * 4 + 3].xyz, 0.0)).xyz;
          float3 local = posed + outward * max(u.fig.z, u.fig.w * unitsPerPx);
          float3 world = one.xyz + turnYaw(local, one.w) * (unit * grow);
          return { u.viewProj * float4(world, 1.0), turnYaw((m * float4(normal.xyz, 0.0)).xyz, one.w), paint.w > 0.5 ? tint.xyz : paint.xyz };
        }

        // ---------- The realistic map's sky, where the land left the depth clear, and its finish ----------

        struct SkyOut { float4 pos [[position]]; float2 ndc; };

        vertex SkyOut skyVertex(uint v [[vertex_id]]) {
          float2 p = v == 1 ? float2(3.0, -1.0) : v == 2 ? float2(-1.0, 3.0) : float2(-1.0, -1.0);
          return { float4(p, 1.0, 1.0), p };
        }

        fragment float4 skyFragment(SkyOut in [[stage_in]], constant SkyU &u [[buffer(0)]]) {
          float4 a = u.invViewProj * float4(in.ndc, 0.0, 1.0);
          float4 b = u.invViewProj * float4(in.ndc, 1.0, 1.0);
          float3 dir = normalize(b.xyz / b.w - a.xyz / a.w);
          return float4(toScreen(skyColor(dir, u.sunDir.xyz, u.sunColor.xyz)), 1.0);
        }

        /// Only a soft vignette, as a lens gives: the tone curve is already in the land, sky and models.
        fragment float4 realFinishFragment(Plain in [[stage_in]], texture2d<float> frame [[texture(0)]]) {
          float2 size = float2(frame.get_width(), frame.get_height());
          float3 c = frame.read(uint2(in.pos.xy)).rgb;
          float2 round = (in.pos.xy / size - 0.5) * 2.0 * size / max(size.x, size.y);
          return float4(c * (1.0 - \(T.vignette) * smoothstep(0.5, 1.5, dot(round, round))), 1.0);
        }

        // ---------- The fantasy map's finish over the whole frame (createTargets) ----------

        float noise(float2 p) {
          float2 i = floor(p);
          float2 f = fract(p);
          float2 u = f * f * (3.0 - 2.0 * f);
          return mix(mix(hash2(i), hash2(i + float2(1.0, 0.0)), u.x), mix(hash2(i + float2(0.0, 1.0)), hash2(i + float2(1.0, 1.0)), u.x), u.y);
        }

        fragment float4 finishFragment(Plain in [[stage_in]], texture2d<float> frame [[texture(0)]]) {
          float2 size = float2(frame.get_width(), frame.get_height());
          float2 pos = in.pos.xy;
          float3 c = frame.read(uint2(pos)).rgb;
          float lum = dot(c, float3(0.299, 0.587, 0.114));
          float3 sepia = mix(float3(0.24, 0.15, 0.08), float3(1.0, 0.94, 0.8), lum);
          float3 rgb = mix(c, sepia, 0.22) * float3(1.03, 0.98, 0.9);
          float grain = hash2(floor(pos)) * 0.4 + noise(pos / 6.0) * 0.6;
          rgb = rgb * (0.95 + 0.08 * grain);
          float2 uv = pos / size;
          float2 round = (uv - 0.5) * 2.0 * size / max(size.x, size.y);
          float burn = smoothstep(0.85, 1.45, length(round) + (noise(uv * 9.0) - 0.5) * 0.18);
          return float4(mix(rgb, rgb * float3(0.58, 0.42, 0.27), burn), 1.0);
        }
        """
    }
}

extension Color {
    /// Its red, green and blue, 0 to 1, as sRGB.
    var components: (Float, Float, Float) {
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        UIColor(self).getRed(&r, green: &g, blue: &b, alpha: &a)
        return (Float(r), Float(g), Float(b))
    }

    var simd: SIMD4<Float> {
        let (r, g, b) = components
        return SIMD4(r, g, b, 1)
    }
}
