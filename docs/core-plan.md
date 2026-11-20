# Plan: wspólny rdzeń, modele 3D i natywne silniki

**Cel:** trzy aplikacje (web, iOS, Android), każda z własnym silnikiem animacji (WebGPU, Metal,
OpenGL ES), które pokazują ten sam dzień tak samo. Logika jest jedna, w Ruście (`core/`), a
wygląd ma jedno źródło prawdy. Na telefonach nie ma JavaScriptu.

## Stan na 11 listopada 2026

Rdzeń (`core/trailrider-core`) liczy wszystko, co nie jest rysowaniem. Web uruchamia go jako
WebAssembly (`core/trailrider-wasm`), a telefony przez UniFFI (`core/trailrider-ffi`, #19): składają
z niego scenę i odtwarzają dzień na żywo, a ekran wyboru czyta GPX rdzeniem. Krok 4 jest zamknięty.
Krok 3 jest zamknięty: spec (`docs/look-spec.md`), liczby cieniowania w `look.json`, mapa ulic w
rdzeniu i na telefonach, złote klatki webu w CI (#24). Zostało: reszta kroku 5 (gesty, złote
klatki na telefonach). Najpierw jednak **wydajność na prawdziwym telefonie**: pierwsze uruchomienie
na Galaxy A16 działa, ale za wolno (sekcja „Pierwszy prawdziwy telefon” i `docs/handoff-wydajnosc.md`).
Szczegóły w sekcji niżej i przy krokach.

| Moduł | Co liczy | PR |
|---|---|---|
| `gpx`, `prepare` | czytanie GPX, próbki dnia | #12 |
| `ski` | wyciągi, ośrodek, trasy i zjazdy z kafli liftradar | #13 |
| `plan` | zjazdy, przerwy, teren wokół trasy, ślad, słońce | #13 |
| `heights` | siatka wysokości z kafli Terrarium | #13 |
| `lifts` | wyciągi, stacje, podpory, liny, krzesełka w ruchu | #13 |
| `motion` | gdzie jest jeździec, pozy figur, części dnia, tempo, zaplanowana kamera | #14 |
| `camera` | dopasowanie widoku do okna, kamera klatka po klatce | #14 |
| `props` | sosny, drzewa i domy | #14 |
| `look` | wygląd z `shared/look.json` w czasie kompilacji, paleta modeli | `look-json` |
| `models` | modele 3D: wyciągi, drzewa, domy, świat fantasy, figury ze szkieletem i pozami | `look-json` |
| `street_map` | kolory mapy ulic z kafli OSM, woda, co stoi na pikselu, które kafle | krok 3.2 |

Każdy krok szedł tak samo: najpierw refaktor w TS do czystego modułu, potem fixtury w
`shared/fixtures/` (kontrakt), port do Rusta z testem natywnym, a na końcu przełączenie webu na
WASM. Każdy test fixtur sprawdzono celową zmianą stałych w kodzie, która ma go wywrócić.

W silniku (`web/src/animation`) zostało rysowanie:

- **Modele:** tylko ich rysowanie. Siatki i pozy liczy rdzeń (`models.ts` je opakowuje), a
  płaskie drzewa, domy i znacznik nad tobą to shadery w `toonFigures.ts`.
- **Wygląd:** kolory i proporcje (`look.ts`), shadery (od 20 listopada wspólne z telefonami w
  `shared/shaders/`, `docs/shared-shaders-plan.md`; w TypeGPU zostały tylko webowe: `sprites.ts`,
  `toonFigures.ts`, `pointer.ts`).
- **Obrazy:** obrazek tras na śniegu (`pistes.ts`) i składanie kafli mapy ulic na płótnie
  (`terrain.ts`: `loadMapImage`). Kolory mapy liczy rdzeń.
- **Obsługa:** gesty orbity i macierze GPU (`orbit.ts`), odtwarzacz i nagrywanie MP4 (`player.ts`).

## Próba na telefonach (10 listopada 2026)

Zanim powstały kroki 3 i 4 w całości, zrobiona jest próba w pionie na obu telefonach. Powstał crate
`core/trailrider-ffi` (UniFFI), który składa scenę w Ruście, tak jak `player.ts` w webie. Telefon tylko
pobiera kafle, które wskaże rdzeń, dekoduje PNG i rysuje. Android rysuje w OpenGL ES 3.0
(`android/.../engine/`), iOS w Metalu (`ios/TrailRider/Engine/`). Shadery to przepisany WGSL z webu.
Generuj naprawdę wczytuje dzień, a Gotowe pokazuje go na żywo: teren z cieniami, trasy, wyciągi z
krzesełkami, figurę, kamerę z rdzenia, przewijanie i pauzę, w obu światach. Test
`trailrider-ffi/tests/scene.rs` przepuszcza `hintertux.gpx` przez cały przebieg bez sieci.

Decyzje, które ta próba podjęła:

- **Bufory z rdzenia, nie glTF.** Siatki idą z rdzenia w czasie działania (bajty f32), a kolor palety
  jest już zamieniony na RGB. glTF z kroku 2c zostaje narzędziem do podglądu.
- **Scena w rdzeniu.** API telefonów jest wyższego poziomu niż `trailrider-wasm`: `DayLoader` i
  `Scene::frame`. Logika klatki (tempo, kamera, krzesełka, pozy, słońce) jest w Ruście raz dla obu
  platform.
- **OpenGL ES 3.0 zamiast Filamentu.** Toon-shading wymaga własnych shaderów, a Filament potrzebowałby
  do nich kompilatora materiałów (`matc`). GLSL to prawie 1:1 z WGSL.

Czego jeszcze nie ma: gestów orbity i złotych klatek (MP4 doszło w `docs/phone-video-plan.md`). Mapa ulic doszła z krokiem 3.2. Budowa w CI doszła przy domknięciu
kroku 4. Na emulatorze Pixela
klatka trwa około 21 ms (mediana).

### Pierwszy prawdziwy telefon (11 listopada 2026)

Android po raz pierwszy na prawdziwym telefonie (Samsung Galaxy A16, SM-A165F) oraz na emulatorze
Medium Phone API 37, iOS na symulatorze iPhone 18 Pro. Na obu platformach dzień się wczytuje i gra,
w obu światach, także na własnych GPX-ach (Serfaus-Fiss-Ladis, 78 km).

- **Czarny podgląd na Androidzie (naprawione):** świat kreskówkowy kopiował obraz z bufora MSAA
  (RGBA8) prosto na ekran przez `glBlitFramebuffer`. GLES 3 pozwala na to tylko przy tym samym
  formacie, a domyślna konfiguracja `GLSurfaceView` nie ma kanału alfa (RGB888), więc kopia
  zawodziła bez błędu w logu. Teraz obraz zawsze idzie najpierw do tekstury RGBA8, jak w świecie
  fantasy, i dopiero z niej na ekran (`DayRenderer.kt`).
- **Wydajność (otwarte):** na telefonie działa, ale za wolno. Na emulatorze wątek główny gubi po
  30–65 klatek naraz (`Choreographer`), a klatki interfejsu trwają 0,9–1,9 s (`HWUI Davey`).
  Pomiaru na telefonie jeszcze nie ma. Plan w `docs/handoff-wydajnosc.md`.

## Krok 1: wygląd jako dane (`shared/look.json`)

Dziś liczby wyglądu siedzą w `look.ts` (około 100 kolorów, rozmiary, liczba sosen, granica
lasu), a rdzeń dostaje część z nich jako parametry: kolory śladu, `PineLook`, `PropLook`,
szerokość tras, wysokość liny modelu.

1. Przenieść `LOOK` do `shared/look.json`, obok `shared/i18n/`. Web importuje JSON, a `look.ts`
   zostaje cienką, typowaną nakładką.
2. Rdzeń czyta `look.json` w czasie kompilacji (`include_str!` i `serde`). Parametry wyglądu
   znikają z API, chyba że mają być ustawiane z zewnątrz, jak `?scale=`.
3. Liczby strojenia, które zostały w `web/src/animation/tuning.ts` (ślady, `PITCH`,
   `FOLLOW_PITCH`, `WIDE_VIEW_PX`, `CYCLE_RATE` i podobne), też do `look.json` albo do
   stałych rdzenia, zależnie od tego, czy to wygląd, czy logika.
4. Generator stałych dla Swifta i Kotlina (`tools/`) z tego samego pliku, na potrzeby tego, co
   rysuje sam silnik (kolory UI, mgła, tło).

**Gotowe, gdy:** żadna liczba wyglądu nie jest zapisana w dwóch miejscach, a zmiana koloru w
`look.json` zmienia web po `npm run dev` i rdzeń po przebudowie.

## Krok 2: modele 3D w rdzeniu i ich konwersja

**Stan:** 2a i 2b zrobione, 2c zrobione jako narzędzie offline (web dalej bierze bufory z WASM). Fixtury są w `shared/fixtures/models` (44 siatki, 10 figur,
6 póz). WASM buduje je bajt w bajt tak jak TS, a natywnie różni się mniej niż 1% floatów, i to
tylko w ostatnim bicie (`sin` i `cos` z libm), podczas gdy pozy wychodzą bit w bit. Web bierze
siatki i pozy z rdzenia, a `liftModel.ts`, `fantasyModel.ts`, `parts.ts` i pliki `*Mesh.ts`
zniknęły. Kolor wierzchołka to indeks w palecie z `look.json` (`look::model_palette`), a web
zamienia go na RGB przy wysyłaniu do GPU (`painted()`). WASM urósł o 43 KB po gzipie (365 → 408
KB). Modele fantasy, których scena dziś nie używa (wieża, zamek, wiatrak, studnia, kapliczka, dąb,
brzoza, martwe drzewo, menhiry), też są w rdzeniu i w fixturach.

Modele są proceduralne. `shapes()` w `liftModel.ts` składa je z prymitywów (`rod`, `ball`,
`box`…) w trójkąty po 16 floatów na wierzchołek: pozycja z rozciągnięciem, normalna, kolor i
kierunek obrysu. Figury to sztywne części na szkielecie (`rig.ts`, `parts.ts`), a w świecie
fantasy podmienia się materiały (`DRESS`) i całe modele (`fantasyModel.ts`, `horseMesh.ts`).

### 2a. Fixtury geometrii z TS

- Dla każdego modelu (krzesło, gondola, orczyk, stacje, podpory, sosna, dom, każda figura w
  modern i fantasy) zapisać bufor wierzchołków (`.f32`) i liczbę trójkątów w
  `shared/fixtures/models/`.
- Dla figur dodatkowo kości i macierze części w kilku pozach (`FigurePose`: `crouch`, `lean`,
  `turn`, `slope`, `phase`), bo poza to logika, a nie tylko geometria.

### 2b. Port budowniczych do Rusta (`trailrider-core::models`)

- `shapes()` i prymitywy, potem `liftModel`, `parts`, `rig` (szkielet i pozy) i figury, na
  końcu `fantasyModel`.
- Kolor zapisywać jako indeks palety, nie gotowe RGB. Wtedy `DRESS`, kurtki dni (`dayColors`)
  i ciemny motyw działają bez przebudowy siatek.
- Test zgodności jak dotąd: te same bufory w granicach tolerancji, a pozy figur w kilku
  ustawieniach.

### 2c. Eksport do glTF dla natywnych silników

**Stan:** jest `core/trailrider-export`. `cargo run -p trailrider-export [-- <katalog>]` zapisuje
52 pliki `.glb` (42 modele i 10 figur, około 7,5 MB) do `shared/models/`, które nie trafia do
gita. Pliki przechodzą walidator Khronosa bez błędów i ostrzeżeń. Test zgodności czyta każdy plik
z powrotem i porównuje go z siatką rdzenia float w float. Figury stoją w pozie `crouch: 0.5` i
mają dwie animacje: `cycle` (pełny obrót `phase`) i `carve` (przechył na boki). Web z plików nie
korzysta, bo dzięki WASM jest mniejszy i ma liny oraz pozy w czasie działania. Wybór między glTF a
buforami z rdzenia na telefonach nadal czeka na pierwszy natywny silnik.

- Narzędzie `cargo run -p trailrider-export` zapisuje `shared/models/*.glb`.
- Każda część figury to osobny węzeł na kości, bez skinningu, bo części są sztywne. Dzięki temu
  wprost czytają to SceneKit/RealityKit i Filament.
- Atrybuty własne: `_PALETTE` (indeks koloru) i `_OUTLINE` (kierunek obrysu), a gdzie trzeba,
  też `_STRETCH` (rozciąganie podpór) i `_TINT` (kolor kurtki dnia). `COLOR_0` to kolor palety
  w przestrzeni liniowej, na potrzeby podglądu. Paleta jest w `extras` pliku. Materiał toon
  czyta paletę z `look.json`.
- Alternatywa bez glTF: rdzeń oddaje bufory wierzchołków w czasie działania (tak jak web dziś
  sam je liczy). Wtedy glTF służy tylko do podglądu w narzędziach. Decyzja przy pierwszym
  natywnym silniku. Bufory z rdzenia są prostsze, a glTF daje gotowe narzędzia i podgląd.

**Gotowe, gdy:** web buduje siatki z rdzenia (WASM) zamiast z TS, a `.glb` z eksportu wygląda
w podglądzie glTF tak jak modele w `/figures-cartoon.html` i `/figures-fantasy.html`.

## Krok 3: wygląd renderu jako specyfikacja i złote klatki

Shaderów nie da się przenieść 1:1 między WGSL, Metalem i GLSL/Filamentem, więc:

1. **Spec toon-shadingu** (`docs/look-spec.md`): progi pasm światła, obrys (tylne ściany
   wypchnięte wzdłuż normalnych) i biała obwódka, grubości w pikselach i ich minima
   (`inkMinPx`, `haloMinPx`, `minHeightPx`), mgła, słońce (`sunLight`), rowki śladów na
   śniegu, mapa fantasy.
2. **Obrazek tras i kolory mapy ulic.** Klasyfikację kolorów OSM (`paintLand`, `markWater`)
   przenieść do rdzenia. To czysta logika na pikselach: platforma składa kafle w jeden obraz,
   rdzeń mówi, co jest wodą, lasem, miastem i jakim kolorem to pomalować. Obrazek tras opisać w
   specyfikacji (kolejność kolorów, szerokości, krawędzie), bo maluje go każdy silnik sam.
3. **Złote klatki:** kilka zamrożonych ujęć z `shared/samples/` (szeroki widok i podążanie,
   narty i rower, modern i fantasy). Web robi zrzuty referencyjne (`npm run shot`), a iOS i
   Android robią te same ujęcia w testach snapshotowych i porównują je z progiem. Ujęcia
   wybiera rdzeń (czas, kamera), więc są te same na każdej platformie.

**Gotowe, gdy:** jest spec i zestaw złotych klatek z webu, uruchamiany w CI.

**Stan 3.1 (11 listopada):** spec jest w `docs/look-spec.md`: każdy wzór z kluczem `look.json`, bez
kodu konkretnej platformy. Liczby cieniowania (pasma, śnieg, skały, woda, niebo, tusz, rowki, modele,
mgła, słońce) są w `look.json` → `shading`, a shadery webu, iOS i Androidu je czytają (`LOOK.shading`,
`Look.Shading`). Słońce (`sun_light`) i mnożniki mgły liczy rdzeń raz dla wszystkich. Wygląd się nie
zmienił: cztery zamrożone klatki z `web/dev/frame.html` przed zmianą i po niej mają 0 różnych pikseli,
a tekst MSL i GLSL na telefonach jest taki sam jak przedtem. Przy okazji wyszło, że kolory nie są
liniowe: shadery mieszają wartości sRGB tak, jak są zapisane, do bufora `unorm`, i tak to opisuje spec.
Zostały liczby kreskowania mapy fantasy (opcjonalnie).

**Stan 3.3 (11 listopada):** złote klatki są w `shared/golden/` (opis w jej README): narty i rower,
szeroki widok (`t=0`) i zaplanowane ujęcie z bliska (`t=4`), mapa kreskówkowa i fantasy, sześć klatek
z `web/dev/frame.html`. `npm run golden` rysuje je w Chrome na programowym GPU (SwiftShader), a
każdy kafel bierze z fixtur (`shared/fixtures/inputs/net/`, OSM i wysokości), bo kafle OSM zmieniają
się z czasem. Workflow Web porównuje je przy każdym PR na runnerze `macos-latest` (Apple Silicon):
0 różnych pikseli wobec klatek z M-series Maca. Na x86 SwiftShader rysuje inaczej (`sin` w hashu
szumu mapy fantasy, skalowanie kafli mapy w Chrome przesuwa drzewa i domy jazdy), stąd runner ARM.
Celowa zmiana `snowShade` o 0.01 w jednym kanale wywraca klatki narciarskie.

Przy okazji: `?t=` strony klatki pokazywało zawsze otwarcie (rekorder posuwa się o krok klatki, nie
skacze do czasu), teraz to klatka wideo w chwili `t`. `Recorder.advance` przesuwa animację bez
rysowania (ta sama klatka, 10–20 razy szybciej), a `Recorder.pixels` czyta klatkę z GPU, bo headless
Chrome bez powierzchni GPU nie pokazuje płótna WebGPU.

Na później: hash szumu na liczbach całkowitych i składanie mapy ulic w rdzeniu zamiast na płótnie
dałyby te same piksele na każdym procesorze, a złotym klatkom telefonów (krok 5) mniej różnic.

**Stan 3.2 (10 listopada):** kolory mapy ulic są w rdzeniu (`street_map`): `paint_street_map`
(dawne `markWater` i `paintLand`: woda w alfie, kolory z `rides.land` w `look.json`, co może stać na
pikselu) oraz `map_tiles`, czyli które kafle OSM składają obraz i gdzie każdy narysować. Web składa
kafle na płótnie i woła rdzeń przez WASM (`streetMap.ts`). Fixtury w `shared/fixtures/street-map`
to zmyślona mapa z każdym przypadkiem. WASM maluje ją bajt w bajt jak TS, natywnie też, bo cała
logika to liczby całkowite i float32 jak w `Float32Array`. Test sprawdzono celową zmianą
`SPECK_RADIUS`, `LABEL_LAND_SHARE`, `WATER_GAP_PX`, `AREA_MATCH` i `WATER_MATCH`. Obrazek tras
liczył rdzeń już wcześniej (`PisteShape` w `trailrider-ffi`).

Telefony (10 listopada): mapa ulic jest też pod rowerem i biegiem na iOS i Androidzie.
`DayLoader::street_map` mówi, które kafle OSM pobrać i gdzie je narysować, telefon składa je w jeden
obraz (CoreGraphics, Canvas), a `provide_street_map` przemalowuje go w rdzeniu i stawia na nim
drzewa i domy. Polityka kafli OSM: po dwa kafle naraz, User-Agent `TrailRider/<wersja>`, nic na
zapas, a Gotowe pokazuje „© współtwórcy OpenStreetMap” (na dniu narciarskim kredyt OpenSkiData,
którego wcześniej na telefonach brakowało). Bez sieci jazda leci na gładkim gruncie.

Uwaga: szare skały w górach klasyfikują się jako miasto (`town`), więc na graniach stoją domki. Tak było też przed portem.

## Krok 4: rdzeń na telefonach (UniFFI)

1. Crate `core/trailrider-ffi` z UniFFI: te same funkcje co `trailrider-wasm` (GPX, prepare,
   ski, plan, heights, lifts, motion, camera, props), z typami zamiast JSON-a tam, gdzie to
   wygodne.
2. **iOS:** build XCFramework (`aarch64-apple-ios`, `aarch64-apple-ios-sim`) i pakiet Swift
   z wygenerowanymi bindingami. Pierwsze użycie: zamienić `ios/TrailRider/Gpx.swift` na rdzeń.
3. **Android:** doinstalować NDK, zbudować `.so` przez `cargo-ndk` (`aarch64-linux-android`,
   `x86_64-linux-android`) i dołączyć wygenerowane bindingi Kotlina. Pierwsze użycie: zamienić
   `Gpx.kt` na rdzeń.
4. **Platforma robi I/O:** pobiera kafle (liftradar, Terrarium, OSM) i dekoduje PNG, a rdzeń
   mówi, co pobrać. Strefę czasową bierze z systemu i podaje rdzeniowi.
5. **CI:** budowa XCFramework i `.so` w workflow Core oraz test, że bindingi się kompilują.

**Gotowe, gdy:** obie aplikacje czytają GPX rdzeniem, a testy jednostkowe na telefonach
przechodzą fixtury z `shared/fixtures/core`.

**Stan (10 listopada, #19):** zrobione 1–4, inaczej niż w planie:

- API jest wyższego poziomu niż `trailrider-wasm`: `DayLoader` (GPX, ski, kafle wysokości) i `Scene`
  (scena i `frame()`), a nie osobne funkcje modułów.
- iOS: zamiast pakietu Swift bindingi kompilują się w moduł aplikacji, a rdzeń buduje `ios/core.sh`
  przed każdym buildem Xcode (XCFramework odpadł przy domknięciu, niżej). Android: Gradle sam woła `cargo ndk` i generator bindingów.
- Kafle OSM telefony pobierają od kroku 3.2, razem z mapą ulic.

**Domknięcie (10 listopada):** krok 4 zrobiony.

- Podsumowanie na ekranie „Nowa animacja” (km, czas, spadek, typ jazdy) liczy rdzeń: `read_gpx` w
  `trailrider-ffi`, osobna funkcja, a nie `DayLoader`, bo sport jest wtedy jeszcze niewybrany.
  `Gpx.swift` i `Gpx.kt` zniknęły, a `GpxTrack` na telefonach to już tylko model ekranu.
- Testy telefonów czytają `shared/fixtures/core/*/gpx.json` przez wygenerowane bindingi:
  `CoreTests.swift` (symulator czyta pliki repozytorium w miejscu) i `CoreTest.kt` (rdzeń zbudowany na
  komputer, zadanie Gradle `coreHostLibrary`). Przypadki, które sprawdzały tylko telefony (nazwy
  sportów, ułamki sekund, punkty trasy), są w `trailrider-ffi/tests/gpx.rs`. Każdy test wywraca
  celowa zmiana dystansu w rdzeniu.
- CI: workflow Phones (`.github/workflows/phones.yml`) buduje obie aplikacje z rdzeniem i uruchamia
  ich testy jednostkowe.
- iOS bez XCFramework: aplikacja linkuje bibliotekę statyczną wprost z `core/target/<cel>/release`, a
  `core.sh` jest osobnym celem `Core` i podmienia tylko pliki, które się zmieniły. Wcześniej świeży
  klon się nie budował (Xcode szukał XCFramework przed skryptem), a pierwszy build po zmianie API
  rdzenia brał stary nagłówek.

## Krok 5: natywne silniki

Silnik dostaje od rdzenia wszystko poza samym rysowaniem: plan dnia, teren, wyciągi z
krzesełkami na klatkę, figury z pozami, drzewa i domy oraz widok kamery. Sam robi tylko:

- siatkę terenu z wysokości i jej shader (śnieg i trasy albo mapa ulic, mgła, słońce),
- modele z kroku 2 z materiałem toon z kroku 3,
- ślady i rowki z próbek (`motion.points`),
- gesty orbity i macierze, nagrywanie wideo (AVFoundation, MediaCodec).

~~Proponowana kolejność: iOS (Metal albo RealityKit), potem Android (Filament).~~ Oba silniki
powstały naraz: iOS w Metalu, Android w OpenGL ES 3.0 (dlaczego nie Filament, opisuje sekcja
„Próba na telefonach”). Kamień milowy „pełny przejazd z figurą i kamerą” jest osiągnięty bez złotej
klatki, a zgodność z webem sprawdzono tylko na oko, porównując zrzuty Hintertux i Kasprowego.

Wideo na telefonach ma format 9:16 (1080×1920, jak Instagram Reels i YouTube Shorts): podgląd na
Gotowe już ma ten kształt (`Finished.videoAspect` na iOS, `Finished.VIDEO_ASPECT` na Androidzie), a
nagrywanie ma go użyć. Web zostawia wybór formatu.

Brakuje: gestów orbity, nagrywania wideo (AVFoundation, MediaCodec)
i porównania ze złotymi klatkami z `shared/golden/` (krok 3.3). Te same ujęcia na telefonach: rdzeń
musi dać to samo krokowanie co `Recorder.advance` (klatki po 1/30 s od zera, kamera z ustawieniem
`camera`), a test snapshotowy (XCTest z Metalem offscreen, instrumentacja na emulatorze) porównuje
z progiem, bo GPU telefonów rysują inaczej niż SwiftShader. Siatki idą z rdzenia jako bufory, więc modele „z kroku 2”
to `Scene::mesh`, nie pliki glTF.

## Porządki po drodze

- **Rozmiar WASM** (408 KB po gzipie, z modelami): `wasm-opt` w buildzie oraz decyzja, czy baza stref
  czasowych (około 90 KB) zostaje w module, czy przesunięcia czasu podaje platforma.
- **Regeneracja fixtur:** gdy zmiana jest celowa, `npm run fixtures` pisze je z WASM, a test
  natywny pilnuje tolerancji. Zasada: fixtury zawsze pisze najnowsza implementacja rdzenia.
- **Stabilność API rdzenia:** po podpięciu telefonów zmiany w API wymagają zmian w trzech
  miejscach, więc warto wersjonować `trailrider-ffi` i trzymać changelog.
- **Progi niepokryte fixturami:** łączenie postojów (`STOP_JOIN_S`), tolerancja łączenia
  zjazdów (`JOIN_TOLERANCE_M`) i odległość łączenia przejazdów (`JOIN_M`) nie zmieniają niczego
  na obecnych danych. Dołożyć przypadki, które je przechodzą.
- **Nazwa ośrodka pod podpisem map:** na Gotowe na obu telefonach podpis „Wyciągi: OpenSkiData ·
  © OpenStreetMap” zasłania koniec nazwy ośrodka („Hintertuxer Gletscher”, „Serfaus-Fiss-Ladis”).
- **Nieaktualne UI-testy iOS:** 2 z 7 testów `FlowUITests` od #5 oczekują tempa 120×, a domyślne to
  45 s.
