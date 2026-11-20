# Specyfikacja wyglądu renderu

Jak silnik ma narysować dzień, żeby web (WGSL), iOS (Metal) i Android (GLSL ES) wyglądały tak samo.
Liczby są w `shared/look.json`, a tu są wzory, które ich używają. Shadery są napisane raz, w WGSL
(`shared/shaders/`, `docs/shared-shaders-plan.md`), a Metal i GLSL ES powstają z nich
(`core/trailrider-shaders`). Kod nie jest tu powtarzany, ale każda sekcja wskazuje plik, w którym
wzór siedzi. Zmiana wyglądu to zmiana `look.json`, nie
literału w shaderze. W shaderach zostają tylko liczby algorytmu (hash szumu, kroki ray-marchu,
szerokość `isoLine`), opisane niżej.

Skróty: `S` to `look.json` → `shading`, `F` to `fantasyMap`. `smoothstep(a, b, x)` działa też dla
`a > b` (wtedy rośnie, gdy `x` maleje), jak w WGSL, MSL i GLSL.

## 1. Zasady wspólne

- **Przestrzeń barw.** Wszystkie kolory to `[r, g, b]` w 0–1 dokładnie tak, jak są zapisane: listy z
  `shading` wprost, a `#rrggbb` podzielone przez 255. To wartości zakodowane w sRGB, ale shadery
  mieszają je bez zamiany na liniowe. Bufor obrazu jest zwykłym `unorm` (`bgra8unorm` w webie i na
  iOS), bez konwersji sRGB przy zapisie. Silnik, który włączy format `*_srgb` albo linearyzuje
  tekstury, będzie wyglądał inaczej.
- **Tekstury z obrazkami** (mapa ulic, obrazek tras) to `rgba8unorm` próbkowane liniowo, bez mipmap.
  Kanał alfa mapy ulic nie jest przezroczystością, tylko odległością od brzegu (sekcja 4).
- **Wygładzanie krawędzi:** 4 próbki na piksel (MSAA), rozwiązane do obrazu na końcu.
- **Tło** (kolor czyszczenia): `S.sky`, a na mapie fantasy `F.sky`.
- **Słońce** liczy rdzeń: `trailrider-core::sun::sun_position` (gdzie stoi) i `sun_light` (kierunek i
  kolor, z `S.sun`). Kierunek nigdy nie schodzi niżej niż `minElevationDeg`. Poniżej `warmBelowDeg`
  światło robi się cieplejsze: `warm = clamp((warmBelowDeg − elewacja) / warmOverDeg, 0, 1)`, a kolor
  to `(1, 1 − warmGreen·warm, 1 − warmBlue·warm)`. Silnik dostaje gotowe `sunDir` i `sunColor`.
- **Mgła:** `D` to odległość kamery w szerokim widoku. Kolor ziemi przechodzi w niebo:
  `mix(rgb, sky, smoothstep(S.fogNear·D, S.fogFar·D, |world − eye|))`.

## 2. Teren

Siatka wysokości `n × n` z odstępem `spacing`, wyśrodkowana w zerze (x na wschód, y w górę, z na
południe). Normalna w wierzchołku z różnic centralnych:
`n = normalize(−(h[c+1] − h[c−1]), 2·spacing, −(h[r+1] − h[r−1]))`, z wysokościami przyciętymi do
siatki. Shader: `shared/shaders/terrain.wgsl`, wysokości z tekstury r32float (`heights.wgsl`).

### 2.1 Cienie gór (mapa światła)

Tekstura `2(n − 1) × 2(n − 1)` nad kwadratem terenu, przeliczana w każdej klatce. Dla każdego
tekselu promień idzie ku słońcu od punktu `(x, h(x, z) + spacing/2, z)`:

- `t` zaczyna od `spacing · (0.5 + j)`, gdzie `j` to szum gradientowy teksela (0 do 1), a po
  każdym kroku `t = min(1.1·t + spacing/2, t + 1.5·spacing)`, najwyżej 128 kroków,
- stop, gdy promień wyjdzie poza kwadrat terenu,
- `light = min(light, 10·(p.y − h(p.x, p.z)) / t)`, gdzie `h` to wysokość interpolowana dwuliniowo,
- wynik to `smoothstep(0, 1, clamp(light, 0, 1))`.

Wartości 128, 1.1, 1.5 i 10 należą do algorytmu i nie są w `look.json`. Krok nie rośnie ponad
półtora oczka siatki, a losowy start rozbija to, co kroki gubią, na drobny szum: przy długich
krokach, takich samych dla każdego teksela, miękkie brzegi cieni za ostrymi graniami rozpadały się
na prążki (`docs/shared-shaders-plan.md`). Shader: `shared/shaders/shadow.wgsl`.

### 2.2 Pasma światła

`light = max(n · sunDir, 0) · cień`, a pasma:

`bands(light) = Σᵢ S.bandsWeight[i] · smoothstep(S.bandsFrom[i], S.bandsTo[i], light)` dla i = 0..2.

Wynik `L` to 0 w pełnym cieniu, 1 w pełnym świetle, z trzema wąskimi przejściami.

### 2.3 Śnieg i skały (dzień narciarski, mapa kreskówkowa)

- `piste` to kolor obrazka tras w tym punkcie (biały tam, gdzie tras nie ma, sekcja 6).
- `snow = mix(S.snowShade, (1, 1, 1)·sunColor, L) · piste`
- `rock = mix(S.rock.shade, S.rock.lit·sunColor, L)`
- `bare = smoothstep(S.rock.steepFrom, S.rock.steepTo, n.y)`: skała tam, gdzie zbocze jest za strome
  na śnieg.

### 2.4 Rowki śladów na śniegu

Tekstura śladów `2048 × 2048` nad kwadratem terenu: `r` to rowek, `g` jego obrys, a `a` to obrys
razy prędkość. Każdy kawałek przejazdu to prostokąt wokół odcinka, poszerzony o
`halfM · S.groove.outline`, a dla odległości `dist` od odcinka:

- `r = smoothstep(halfM, 0.7·halfM, dist)`
- `g = smoothstep(halfM·outline, halfM·(outline − 0.25), dist)`
- `a = g · clamp(km/h / S.groove.fastKmh, 0, 1)`

`halfM = toon.trackHalfPx · cartoonUnit · sqrt(odległość kamery / D)`, gdzie `cartoonUnit` to metry na
piksel szerokiego widoku (rdzeń). Na jeździe rowków nie ma.

W shaderze terenu rowek przechyla normalną. Gradient `r` liczony jest różnicą próbek w odstępie
`1.5 / 2048` w uv:

- `pressed = normalize(n + (∂r/∂u, 0, ∂r/∂v) · S.groove.steep)`
- `wall = (pressed · sunDir − n · sunDir) · mix(S.groove.wallInShadow, 1, cień)`
- `floor = mix(snow, snow · mix(S.groove.packed, S.groove.packedFast, a), smoothstep(S.groove.floorFrom, S.groove.floorTo, r))`
- `shaded = mix(floor, floor · S.groove.wallShade, clamp(−wall · S.groove.wallStrength, 0, 1))`

### 2.5 Tusz na graniach

`facing = n · normalize(eye − world)` i `ink = 1 − smoothstep(S.ridgeInk.facingFrom, S.ridgeInk.facingTo, facing)`.

Kolor śniegu: `mix(mix(shaded, rock, bare), S.ridgeInk.color, ink · S.ridgeInk.strength)`, a na
końcu mgła (sekcja 1). Śnieg na mapie kreskówkowej nie ma poświaty krawędzi.

## 3. Poświata krawędzi

Na mapie ulic i na mapie fantasy ziemia rozpływa się w niebie przy brzegu kwadratu terenu, po mgle:

`edge = max(|u − 0.5|, |v − 0.5|)`, a kolor to `mix(rgb, sky, smoothstep(0.5 − S.edgeHaze, 0.49, edge))`.

## 4. Mapa ulic (jazda i bieg, mapa kreskówkowa)

Obraz składa platforma z kafli OSM, które wskazuje rdzeń (`map_tiles`), i rysuje je **w kolejności
rdzenia**, bo kafle zachodzą na siebie o piksel. Potem rdzeń maluje go na nowo (`paint_street_map`:
kolory z `rides.land`, woda w alfie). Shader (`streetFragment`):

- `land = mapa.rgb · mix(S.street.shade, S.street.lit, bands(light))`, bez tuszu na graniach,
- `shore = mapa.a · 255`, czyli odległość od lądu w pikselach mapy, a `isLake = smoothstep(0.3, 1.3, shore)`,
- woda od brzegu:
  `blue = mix(mix(S.water.shallows, S.water.water, smoothstep(shallowsPx − 1, shallowsPx + 1, shore)), S.water.deep, smoothstep(deepPx − 1, deepPx + 1, shore))`,
- błyski: `p = world.xz / (4·spacing)`, `t` w sekundach,
  `glint = sin(p.x + 0.8t + 2 sin(0.7 p.y)) · sin(1.7 p.y − 0.5t + sin(0.5 p.x))`, a woda to
  `mix(blue, S.water.glint, smoothstep(0.93, 0.98, glint) · S.water.glintStrength)`,
- kolor: `mix(land, woda, isLake)`, potem mgła i poświata krawędzi.

Drzewa i domy stawia rdzeń (`scatter_props`) z tej samej, przemalowanej mapy, więc ich położenie
zależy od kafli.

## 5. Modele i figury

Siatki i pozy liczy rdzeń (`Scene::mesh`, `models`). Wierzchołek ma pozycję z rozciągnięciem,
normalną z numerem kości, kolor palety z flagą kurtki i kierunek obrysu. Shader:
`shared/shaders/models.wgsl` (wierzchołki i instancje jako atrybuty, kości w teksturze, wiersz na
instancję); w webie warstwy w `meshes.ts` (wyciągi, drzewa, domy) i `rig.ts` (figury).

**Światło:** `s = normalize(n) · sunDir` (bez przycinania), a dalej
`lit = S.models.shade + sunColor · S.models.sunTint`,
`band = smoothstep(S.models.bandFrom, S.models.bandTo, s)`,
`bright = 1 + S.models.highlight · smoothstep(S.models.highlightFrom, S.models.highlightTo, s)` i
`kolor · mix(S.models.shade, lit, band) · bright`. Bez mgły.

**Obrys i obwódka:** tylne ściany (odrzucane przednie) wypchnięte wzdłuż kierunku obrysu
wierzchołka. Kolejność rysowania:

1. obwódka, biała (na mapie fantasy też): wypchnięcie `lift3d.inkWidth + lift3d.haloWidth`
   jednostek modelu, bez zapisu głębi,
2. bryła: przednie ściany, z zapisem głębi,
3. tusz `toon.ink`: wypchnięcie `lift3d.inkWidth`.

Głębia: `less-equal`.

**Figury** dodatkowo trzymają minimum na ekranie. Gdy figura byłaby niższa niż
`skierMesh.minHeightPx` pikseli, rośnie do tej wysokości. Wypchnięcie obrysu to
`max(inkWidth, inkMinPx · jednostki na piksel)`, a obwódki
`max(inkWidth + haloWidth, (inkMinPx + haloMinPx) · jednostki na piksel)`, więc tusz ma zawsze co
najmniej `inkMinPx`, a obwódka `haloMinPx`.

### 5.1 Wyciągi

Gdzie co stoi i jak się rusza, liczy rdzeń (`lift_scene.rs`); silnik dostaje gotowe instancje
(`x, y, z, yaw, pitch, stretch, size`) dla podpór, stacji i pojazdów oraz odcinki lin, i dobiera
modele z zestawów (`kits.rs`, w webie `LIFT_KITS` i `REAL_VARIANTS` w `meshes.ts`) po rodzaju
i wariancie. Nie trzeba więc pisać ruchu wyciągów w Metalu ani w GLSL. Trzeba za to umieć to, co
opisane niżej.

- **Obrót instancji:** najpierw `pitch` wokół osi x modelu (`y' = y·cos p + z·sin p`,
  `z' = z·cos p − y·sin p`, więc dodatni podnosi przód, +z), potem `yaw` wokół pionu. Pochylone są
  kawałki taśmy i toru (ze stokiem), wagony kolejek i żeberka taśmy (jak tor) i kołyszące się
  krzesełka i kabiny.
- **Rozciągnięcie:** wierzchołki z flagą rozciągnięcia schodzą o `stretch` jednostek modelu. Dla
  podpory to `(top.y − foot.y) / jednostka − lift3d.cableHeight`, więc stopa trafia w ziemię przy każdej
  wysokości, także kratowej podpory kolei wahadłowej. Kawałki taśmy i toru nie mają takich wierzchołków.
- **Liny** to odcinki rysowane jako linie o stałej grubości na ekranie, z prawdziwą głębią (sekcja
  „Tylko w webie” nie dotyczy). Z nich są też: zwis liny kolei wahadłowej (rdzeń dzieli przęsło na
  `LIFT_PIECES` kawałków), linia wzdłuż toru kolejki i przerywana linia nad tunelem (`DASHES_M`).
- **Ruch:** krzesełka, gondole i orczyki jadą w pętli, kabiny kolei wahadłowej i wagony kolejek
  wahadłowo (dwa naprzeciw siebie, czekają na stacjach), żeberka taśmy jadą po pasie w górę (wracają
  pod nim, niewidoczne). Wszystko to są pojazdy z `placeChairs`, z rdzenia co klatkę.
- **Jeździec niewidoczny:** w kabinie kolei wahadłowej, w wagonie kolejki i w tunelu. Zestaw podaje
  wtedy pusty pojazd jako `riddenChair`.

Modele świata realistycznego (`realistic_lift.rs`): krzesełka 2, 3, 4, 6, 8 miejsc, z osłoną i bez,
gondole w czterech wielkościach, orczyk, talerzyk, kotwica, wyciąg linowy, taśma (`realCarpet`, pod
galerią `realCarpetGallery`, żeberko `realCarpetRib`), kolej wahadłowa (`realTramCabin`,
`realTramTower`, `realTramStation`), kolejka (`realFunicularCar`, pociąg `realTrain`, tor
`realTrack`, stacja `realRailStation`).

## 6. Obrazek tras (dzień narciarski)

Liczony raz, na płótnie: obraz `pistes.mapPx × pistes.mapPx` nad kwadratem terenu, z północą u góry
i białym tłem. Web: `pistes.ts`, telefony: `PisteShape` z `trailrider-ffi`.

- Szerokość trasy `w` to `pistes.widthM` metrów w pikselach obrazu.
- Kolejność od łatwych do trudnych: zielona, niebieska, czerwona, pomarańczowa, czarna. Tam, gdzie
  trasy się nakładają, widać trudniejszą.
- Brzeg to kolor trasy razy `pistes.edge`, a na odcinku wspólnym z trudniejszą trasą (`also`) to
  kolor tamtej razy `pistes.sharedEdge`. Każdy kanał jest zaokrąglany do całości.
- Trasa jako linia: najpierw brzeg o szerokości `max(2, w · (also ? 1.3 : 1))`, potem wypełnienie
  `max(1, 0.84 w · (also ? 0.85 : 1))`, z zaokrąglonymi końcami i łączeniami.
- Trasa jako obszar: wypełnienie, a potem brzeg o szerokości `max(1, w · (also ? 0.25 : 0.08))`.

## 7. Ślad przejazdu (jazda i bieg)

Wstęga w pikselach ekranu wzdłuż próbek, od najnowszej do najstarszej (`shared/shaders/lines.wgsl`). Kolor zależy od
prędkości: `trail.speedColors` w progach `trail.speedStops` km/h, a na mapie fantasy `F.trail`.
`age` to część długości śladu, 0 przy jeźdźcu. Krycie
`max((1 − age)^trail.fadePower, trail.minAlpha) · 0.9`. Pod spodem obrys szerszy o 2.2 px (biały, na
mapie fantasy `F.trailOutline`), a wstęga zwęża się z wiekiem.

## 8. Mapa fantasy

Ta sama scena narysowana jak mapa w starej książce. Kolory są w `F`, a liczby kreskowania w kodzie
(opcjonalnie do przeniesienia).

- **Papier:** `p = world.xz / (9·spacing)`, `blot = 0.65·noise(p) + 0.35·noise(2.7p)`, a kolor to
  `mix(F.paper, F.paperStain, 0.55 · smoothstep(0.35, 0.9, blot))`. `noise` to wygładzony szum
  wartości z hashem `fract(sin(dot(p, (127.1, 311.7))) · 43758.5453)`.
- **Tusz:** cień jako odcień `F.shade / F.paper`, tak że `mix(rgb · odcień, rgb, 0.3 + 0.7 L)`.
  Kreskowanie w głębszym cieniu: `isoLine((x − z) / (1.4·spacing), 1.1) · (1 − smoothstep(0.3, 0.6, L)) · 0.25`.
  Poziomice co `F.contourM` metrów (0.3) i co piątą grubsze (0.5). Wszystko mieszane z `F.ink`.
- `isoLine(v, szerokość)` to pokrycie piksela linią tam, gdzie `v` przechodzi przez liczbę całkowitą,
  szeroką na `szerokość` pikseli (przez `fwidth`). Gaśnie, gdy linie zbliżają się na kilka pikseli:
  `1 − smoothstep(0.12, 0.3, fwidth(v))`.
- **Śnieg:** papier, oliwkowy `F.lowland` (60%) poniżej granicy lasu (`pines.treelineM`, przejście
  od −700 do −100 m), trasy jako blada plama (60% koloru trasy), skała `F.rock` (85%) tam, gdzie
  `bare`. Ślad: obrys `F.ink`, a w środku `F.trail[2]`, mocniej przy większej prędkości. Tusz na
  graniach: `F.ink` · 0.85.
- **Ulice:** mapa w sepii (jasność → od `F.rock` do papieru), lasy w `F.forest`, woda od `F.water`
  do `F.waterDeep` z liniami przy brzegu.
- **Wykończenie całej klatki** (po rozwiązaniu MSAA): ton sepii 22%, ziarno papieru i przypalone,
  nierówne brzegi. Stałe są w `shared/shaders/finish.wgsl`.

## 9. Tylko w webie

- Płaskie drzewa i domy jako sprite'y SDF (`sprites.ts`, `toonFigures.ts`) na dniu narciarskim. Na
  telefonach drzewa i domy to bryły z sekcji 5.
- Znacznik nad jeźdźcem (`pointer.ts`, `look.json` → `pointer`).

Gdy telefony dostaną te elementy, ich opis trafi tutaj.

## Jak sprawdzać zgodność

- Web: `dev/frame.html` rysuje jedną zamrożoną klatkę (`?a=`, `?f=`, `?map=`, `?t=`), a ta sama
  klatka daje bajt w bajt ten sam PNG. Zmiana, która nie ma zmieniać wyglądu, ma dać 0 różnych
  pikseli. Uwaga: jazda pobiera kafle OSM z sieci, a te zmieniają się z czasem (domy i drzewa na
  graniach przesuwają się między dniami), więc porównuj zrzuty zrobione blisko siebie albo przez
  `npm run golden`, które bierze kafle z fixtur (`shared/golden/README.md`).
- Telefony: Metal i GLSL ES są tłumaczone z tego samego WGSL co web (`cd core && cargo run -p
  trailrider-shaders`), a liczby z `look.json` przychodzą jako stałe `shared/shaders/look.wgsl`
  (`tools/look.mjs`). Wygenerowane pliki muszą być aktualne: `-- --check`, w pre-push.
