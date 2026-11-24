# Plan: trzeci styl mapy, „Realistyczna” (zimowy teren)

**Cel:** trzeci Styl mapy obok Kreskówkowej i Fantasy. Dzień wygląda jak prawdziwe góry zimą, ale
bez zdjęć satelitarnych: cały wygląd terenu powstaje u nas, z tej samej siatki wysokości co dziś
(kafle Terrarium) i z tego, co rdzeń już wie (granica lasu, trasy, wyciągi, drzewa). Działa w trzech
silnikach (WebGPU, Metal, GLES 3.0) i wygląda w nich tak samo, jak dwa pozostałe style.

Robocza nazwa w kodzie: `realistic` (`MapStyle`, `World::Realistic`), w interfejsie „Realistyczna”,
podpis np. „zimowe góry”.

## Co mamy i co z tego wynika

- Teren to siatka `n × n` (320–640 punktów, co ~20 m, `core/.../heights.rs`) rysowana jednym
  shaderem (`terrainLayer.ts` → `toonFragment` / `fantasySnowFragment`), z mapą cieni gór liczoną
  co klatkę i teksturą rowków. Styl wybiera tylko shader fragmentów i kolor tła.
- Fantasy ma już **przejście wykańczające** po całej klatce (`createTargets`, `FINISH_WGSL`) na
  wszystkich trzech platformach. Realistyczna użyje tego samego miejsca na mapowanie tonów.
- Modele (wyciągi, drzewa, domy, figury) liczy rdzeń; silnik rysuje je w pasmach światła z
  obrysem tuszem (`meshes.ts`, `rig.ts`). Świat fantasy podmienia modele przez zestawy
  (`LIFT_KITS`, `FANTASY_PROPS`, `FANTASY_FIGURE`, w rdzeniu `trailrider-ffi/src/kits.rs`).
- Spec wyglądu (`docs/look-spec.md`) mówi, że kolory miesza się w sRGB bez linearyzacji. Realizm
  tego potrzebuje: światło w przestrzeni liniowej i mapowanie tonów na końcu. To zmiana tylko dla
  nowego stylu, dwa obecne zostają bez zmian.
- Wąskie gardło to Galaxy A16 (Mali-G57 MC2, `docs/handoff-wydajnosc.md`). Wszystko, co da się
  policzyć raz, liczy rdzeń przy wczytaniu dnia, a shader tylko czyta tekstury.

## Z czego bierze się realizm

Kolejność według tego, ile daje za swoją cenę:

1. **Światło jak w naturze.** Lambert w przestrzeni liniowej, słońce ciepłe, a cień oświetla niebo,
   więc śnieg w cieniu jest niebieski (to robi połowę „zimowego” wrażenia). Lekkie „owinięcie”
   światła na śniegu (rozpraszanie pod powierzchnią) zamiast twardych pasm. Mapowanie tonów
   (AgX albo ACES, do wyboru na próbie) i lekka winieta.
2. **Zacienienie otoczenia (AO)** z siatki wysokości, policzone raz w rdzeniu (horyzont w 8–16
   kierunkach). Żleby, doliny i podnóża ścian ciemnieją: teren nabiera bryły nawet w cieniu.
3. **Gdzie leży śnieg, a gdzie nie** (maska materiału, rdzeń, raz na dzień): skała tam, gdzie
   stromo, ale śnieg zostaje na półkach i w żlebach (krzywizna wklęsła), grzbiety wywiane
   (krzywizna wypukła), stoki północne bielsze od południowych, poniżej granicy lasu las. Krawędzie
   maski poszarpane szumem, nie gładkie jak w kreskówce.
4. **Szczegół mniejszy niż siatka.** 20 m na punkt to za mało dla skały. Kafelkowa tekstura szumu
   (normalne + jasność, 256², generowana przez rdzeń, ta sama na każdej platformie) w 2–3 skalach:
   warstwice skał i żebra na stromiznach, drobne zafalowania (sastrugi) na śniegu. Tekstura zamiast
   haszy w shaderze, bo na Mali to tańsze.
5. **Powietrze i niebo.** Niebo z gradientem i tarczą słońca w osobnym przejściu (zamiast koloru
   czyszczenia), perspektywa powietrzna: dalekie grzbiety bledną i niebieszczeją, nie w szarą mgłę.
   Zastępuje też obecne „rozpływanie” krawędzi terenu w niebo.
6. **Las.** Z bliska realistyczne świerki ze śniegiem na gałęziach (nowe modele w rdzeniu, bez
   obrysu). Z daleka gęstość lasu z maski barwi ziemię ciemną, plamistą zielenią, żeby las był
   widać w szerokim widoku bez tysięcy modeli.
7. **Śnieg w szczegółach.** Iskrzenie (drobne odbłyski zależne od kąta kamery i słońca, z tekstury
   szumu, nie migoczące między klatkami MP4), na trasach ratrakowany „sztruks” wzdłuż spadku i
   nieco gładszy, jaśniejszy śnieg. Rowki śladów zostają, w realistycznym cieniowaniu.

Poza zakresem pierwszej wersji: chmury, padający śnieg, odbicia w wodzie, cienie modeli na terenie.

## Decyzje

1. **Jazdy na rowerze i biegi: na razie nie.** Realistyczna tylko dla dni narciarskich. Dla jazdy i
   biegu karta jest wyszarzona z „wkrótce” (jak `soon` w `MAP_STYLES`). Realistyczne lato to
   osobny, późniejszy etap.
2. **Trasy narciarskie: ratrak, a kolor trudności jako akcent.** Trasa to sztruks i gładszy, jaśniejszy
   śnieg, a kolor trudności zostaje, ale dyskretnie (np. cienki pas przy krawędzi trasy albo
   tyczki). Konkretną formę akcentu wybieramy na próbie w etapie 0.
3. **Ślad prędkości: znika.** W Realistycznej nie ma kolorowej linii za jeźdźcem, ślad to tylko
   rowek w śniegu.
4. **Figury i wyciągi: na start te same, docelowo własne.** Pierwsza wersja używa modeli z kreskówki
   w realistycznym cieniowaniu (bez obrysu i pasm, matowe kolory z nowej palety). Własne
   realistyczne figury i wyciągi to zaplanowany etap 6, nie opcja „jeśli będą odstawać”.

## Etapy

Każdy etap kończy się działającym stanem i osobnym PR, jak przy rdzeniu.

### Etap 0: próba wyglądu w webie (decyzja tak/nie)

- Nowy shader terenu w `terrainLayer.ts` (`realisticFragment`) i przejście wykańczające z
  mapowaniem tonów, całość w shaderze (AO i maska liczone na szybko w JS albo w shaderze).
- Za flagą `?map=realistic`, bez zmian w interfejsie i rdzeniu.
- Kilka ujęć z `shared/samples/` (Hintertux, Kasprowy) i z prawdziwych dni: szeroki widok, kamera
  za jeźdźcem, nisko stojące słońce. Strona deweloperska z suwakami parametrów (jak `dev/sheet.html`),
  żeby dobrać liczby razem.
- **Bramka:** akceptacja wyglądu na zrzutach, zanim cokolwiek trafi do rdzenia i na telefony.
- **Stan (13 listopada 2026): zaliczony.** Próba jest w webie (`?map=realistic`,
  `web/dev/realistic.html` z suwakami, w tym godzina słońca). Wygląd przyjęty, a liczby dostroimy
  później na innych ośrodkach. Wnioski dla etapu 1: las z daleka bierze gęstość z rozstawienia
  drzew (w próbie liczony w JS z modeli, `paintForest`), a nie z szumu, bo łaty z szumu nie
  pokrywają się z drzewami. Akcent tras to cienka linia wzdłuż krawędzi (pierwotnie tyczki z bliska;
  zamienione 13 listopada, bo przy przybliżeniu linia rozpadała się na kropki). Hasz w shaderze
  bez `sin` (na dużych współrzędnych `sin` daje bloki).

### Etap 1: rdzeń, czyli to, co liczy się raz

- `core/trailrider-core/src/terrain_look.rs`: z siatki wysokości tekstura materiału `n × n` (RGBA8):
  AO, śnieg/skała, gęstość lasu, krzywizna. Do tego kafelkowa tekstura szczegółu (szum i jego
  normalne). Deterministycznie, z fixturami w `shared/fixtures/` (web WASM bit w bit, natywnie do
  ostatniego bitu floata, jak reszta).
- Liczby w `shared/look.json` → nowa sekcja `realistic` (kolory śniegu, skały, lasu, nieba, siła AO,
  progi stromizny, ekspozycja). `look.rs`, `look.ts`, `npm run look` dla telefonów.
- `MapStyle`/`World::Realistic` w `trailrider-wasm` i `trailrider-ffi` (`kits.rs`: zestawy modeli),
  nowe modele świerków ze śniegiem w `models/` (bliski i daleki LOD).
- Test `trailrider-ffi/tests/scene.rs` przechodzi też w nowym świecie.
- **Stan (13 listopada 2026): część pierwsza zrobiona.** `terrain_look.rs` liczy teksturę n×n:
  r otwartość na niebo (AO, 8 kierunków, 7 podwojeń kroku), g i b wgłębienie blisko i szerzej,
  a gęstość lasu z rozstawienia drzew (`realistic.forest` w `look.json`). Śnieg i skałę decyduje
  shader z tych kanałów, bo progi wciąż się stroi. Web czyta ją przez WASM (`terrainLook`), zamiast
  liczyć na GPU i w JS. Fixtury w `shared/fixtures/terrain-look/`. Liczby do strojenia i kolory
  (liniowe) są w `look.json` → `realistic`. 640×640 zajmuje ~110 ms w WASM przy wczytaniu dnia.
- **Część druga zrobiona.** Kafelkowa tekstura szczegółu z rdzenia (`detail_texture`, 256²,
  powtarzalna: szum w trzech oktawach, jego nachylenie, biały szum), z której web bierze cały
  szczegół, iskry i miejsca tyczek zamiast haszy w shaderze; mipmapy generuje silnik. Świerki
  (`spruce`, `snowySpruce`; daleki LOD jak każdy model, przez `far`), kolory w `look.json` →
  `realistic` jako ostatnie w palecie, więc indeksy reszty modeli się nie przesunęły.
  `World::Realistic` w `trailrider-ffi`: świerki zamiast sosen, wyciągi, domy i figury z
  kreskówki, jazda w tym świecie rysuje się jako kreskówka; scena daje telefonom `terrain_look`,
  a `detail_tile()` kafel szczegółu (na etap 5). Test sceny przechodzi w nowym świecie.

### Etap 2: silnik webowy

- Shader terenu czyta teksturę materiału i szczegółu zamiast liczyć je sam.
- Przejście nieba (gradient, słońce, perspektywa powietrzna) przed terenem.
- Modele i figury: tryb cieniowania „realistyczny” w `meshes.ts` i `rig.ts` (bez obrysu i pasm).
- Wykończenie w `createTargets` dla trzeciego stylu: mapowanie tonów, winieta.
- Bez linii prędkości w tym stylu; trasy jako ratrak z akcentem koloru trudności.
- Nagrywanie MP4 bez zmian (te same klatki), sprawdzić, że iskrzenie nie migocze i nie zjada
  bitrate'u H.264.

### Etap 3: interfejs webu

- Trzecia pozycja w `MAP_STYLES` (`web/src/core/model.ts`), na końcu listy: linki kodują styl jako
  indeks, więc stare linki zostają ważne. Nowe linki z indeksem 2 w starszej wersji strony nie
  zadziałają; trzeba to sprawdzić w `share.ts` (czytanie poza listą ma dać kreskówkę, nie błąd).
- Teksty w `shared/i18n/pl.json` i `en.json` (`map_realistic`, `map_realistic_sub`,
  `generating_drawn_realistic`), `npm run i18n`.
- Miniatury `shared/svg/map_thumb_realistic.svg` i `result_map_realistic.svg`, `npm run assets`.
- Dla jazdy i biegu karta wyszarzona z „wkrótce”; dzień inny niż narciarski nigdy nie dostaje
  Realistycznej (też z linku czy biblioteki, wtedy kreskówka).
- Biblioteka zapamiętuje nowy styl (testy `library.test.ts`, `share.test.ts`, `model.test.ts`).
- **Stan (13 listopada 2026): zrobione.** Realistyczna jest trzecią kartą w „Styl mapy” (podpis
  „zimowe góry”); dla roweru i biegu karta jest wyszarzona z „tylko narty i deska”, a wybór wraca
  do kreskówki (`fittingStyle`: przy zmianie aktywności, w zapisanych ustawieniach, w nowym pliku
  i w linku). Link ze stylem spoza listy (z nowszej wersji) daje kreskówkę zamiast błędu. Flaga
  `?map=realistic` zniknęła. Złota klatka `ski-realistic` jest już w CI (z etapu 4). Telefony
  dostały teksty i obrazki, ale wybór stylu na nich to etap 5.

### Etap 4: spec i złote klatki

- Nowa sekcja w `docs/look-spec.md`: przestrzeń liniowa i mapowanie tonów, wzory światła, AO,
  maska, niebo, mgła, iskrzenie. Żeby Metal i GLSL dało się napisać z samego specu.
- Nowe złote klatki webu (`ski-realistic.png` w `shared/golden/`, `frames.json`), w CI jak obecne.

### Etap 5: telefony

- Metal (`Shaders.swift`, `DayRenderer.swift`) i GLSL ES (`Shaders.kt`, `DayRenderer.kt`): shader
  terenu, niebo, wykończenie, cieniowanie modeli; tekstury materiału i szczegółu z rdzenia.
- Wybór stylu w `Model.swift`/`Model.kt` i na ekranie opcji, flaga debug `-realistic` /
  `--ez realistic true` obok `-fantasy`.
- Pomiar na Galaxy A16 (`Perf.kt`, `debug.trailrider.perf`): budżet to najwyżej tyle, co kreskówka
  plus kilka ms. Jeśli za drogo: iskrzenie i szczegół jako opcje do wyłączenia na słabym GPU, mapa
  cieni rzadziej niż co klatkę.
- Złote klatki telefonów, gdy powstaną dla dwóch pozostałych stylów.
- **Stan (13 listopada 2026): zrobione na obu telefonach.** Shadery GLSL ES (`Shaders.kt`) i Metal
  (`Shaders.swift`) przepisane z webowych: teren (`REALISTIC` jako `#define` / stała funkcji 2),
  niebo na dalekiej płaszczyźnie, modele i figury w świetle liniowym bez obrysu, winieta. Liczby z
  `look.json` → `realistic.tuning` jako stałe (bez suwaków). Trzecia karta w wyborze stylu, wyszarzona
  dla roweru i biegu. Flagi debug: Android `--ez realistic true`, iOS `-realistic`. Sprawdzone na
  emulatorze Androida i symulatorze iPhone'a (Hintertux).
- **Pomiar na Galaxy A16** (`Perf.kt`, `finish`, 799×1420, 4× MSAA, mediana czasu klatki z GPU):

  | dzień | kreskówka | Realistyczna przed | Realistyczna po |
  |---|---|---|---|
  | Kasprowy | 21,9 ms | 34,5 ms | 29–30 ms |
  | Hintertux | ~26 ms | 39 ms | 31–32 ms |

  Koszt to niemal cały shader terenu (bez niego Realistyczna ma 21,7 ms), modele dokładają ~3 ms na
  Kasprowym (świerki), figury nic. Pierwsza runda (gałęzie wokół tyczek, linii tras, iskier i ścian
  rowków, liczonych tylko tam, gdzie mogą być niezerowe; obraz ten sam) dała −5…−8 ms; druga
  (relief i warstwy skały w gałęziach) już nic, więc reszta to samo światło, niebo i krzywa tonów na
  piksel. Wynik: ~30 kl./s na żywo na A16 (kreskówka 37–43). Film MP4 nie musi iść w czasie
  rzeczywistym. Dalsze kroki, jeśli trzeba: obliczenia w mediump (fp16 na Mali liczy dwa razy
  szybciej), tańsze niebo za mgłą, iskry i relief jako opcje wyłączane na słabym GPU.

### Etap 6: własne figury i wyciągi

- Realistyczne modele narciarza, snowboardzisty i wyciągów (krzesełka, gondole, orczyki) w rdzeniu
  (`models/`, `kits.rs`), jako zestaw świata `Realistic` zamiast kreskówkowych.
- Na wszystkich trzech platformach, z nowymi złotymi klatkami.
- **Stan (13 listopada 2026): wyciągi zrobione** (przed etapem 5, żeby web był pierwszy kompletny).
  `realistic_lift.rs`: czteroosobowe krzesło z podniesioną osłoną, nowoczesna gondola z wysokimi
  szybami (srebrna, czerwony pas), orczyk w kolorach stali, smukłe stalowe podpory z drabinką i
  pomostem, stacje z płaskim metalowym zadaszeniem i przeszkloną budką. Te same wymiary i punkty
  zaczepienia co kreskówka (lift.rs), więc liny, krzesła w ruchu i jeźdźcy pasują bez zmian.
  Zestaw `realistic` w `LIFT_KITS` (web) i `lift_kit(…, World::Realistic)` (FFI). Modele i figury
  są już cieniowane realistycznie (etap 2).
- **Figury zrobione** (`real_figures.rs`): narciarz i snowboardzista na tych samych szkieletach i
  pozach co kreskówkowi, z dorosłymi proporcjami (głowa o połowę mniejsza, smuklejszy tułów i
  kończyny), w białym kasku z lustrzanymi goglami i ciemnych spodniach; kurtka w kolorze dnia.
  Jeździec na realistycznych wyciągach ma to samo ciało (strój `REAL`). Do zrobienia z etapu 6
  zostają realistyczne domy i lato dla jazd (etap 7).

### Etap 7 (później)

Realistyczne lato dla jazd i biegów (maska z mapy OSM: las, łąka, woda, zabudowa), chmury i ich
cienie, padający śnieg.

**Do przemyślenia przy przerabianiu mapy: krótkie przejścia pod trasami.** Na razie
`tunnels.rs` pomija każdą drogę z `tunnel=yes`, która ma mniej niż 150 m, jeśli teren nad nią
nie wznosi się o 10 m. Trasa zostaje wtedy na śniegu, bez portali i kresek. Powód: w Kitzbühel
mapa ma 54-metrowy „tunel” na Streif Familienabfahrt / Walde (trasa 21) pod Waldehangiem
([way/371927264](https://www.openstreetmap.org/way/371927264),
[way/956695995](https://www.openstreetmap.org/way/956695995)). Na miejscu go nie ma, a teren jest
w tym miejscu płaski, więc portale stały na łące. Prawdziwe krótkie przejścia (pod drogą, pod
inną trasą) też przez to znikają: w Stubai Skiweg Mutterberg (63 m, jeden z tuneli z #85) i
Skiroute Fernau (81 m), w Kühtai bezimienny (70 m). Kafle wysokości z12–z13 pokazują nad nimi
najwyżej 4 m wzniesienia, więc ich portale też stały prawie tyłem do siebie na płaskim. Sölden
(192 m, ok. 90 m pod ziemią) i Kaunertal (tunel znany z nazwy) zostają. Próbowaliśmy stawiać
nad krótkimi przejściami mostek albo galerię, ale przy siatce terenu co 20 m nie ma wykopu, w
który dałoby się je wpasować: mostek stojący na śniegu wisiał, a płaski wyglądał sztucznie.
Wrócić do tego, gdy teren będzie dokładniejszy albo będziemy umieli lokalnie wcinać trasę w
teren. Osobno: błędne tagi poprawiać w danych (`ski_overrides.json` w liftradar albo w OSM).

## Ryzyka

- **Dolina niesamowitości.** Realistyczny teren z kreskówkowymi figurami może wyglądać gorzej niż
  obie skrajności. Dlatego etap 0 ocenia całą klatkę, nie sam teren.
- **Rozdzielczość danych.** Kafle Terrarium przy szerokich dniach dają kilkadziesiąt metrów na
  piksel: z bliska teren będzie gładki. Szczegół z tekstury to maskuje, ale nie doda prawdziwych
  form skalnych.
- **Wydajność na Mali.** Więcej tekstur i światło liniowe na pełnej rozdzielczości z 4× MSAA.
  Mierzyć od etapu 2, nie dopiero na telefonie.
- **Zgodność trzech silników.** Mapowanie tonów i iskrzenie są czułe na drobne różnice
  arytmetyki. Wszystko, co się da, liczone w rdzeniu, a złote klatki z tolerancją.
