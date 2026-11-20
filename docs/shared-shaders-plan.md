# Plan: jedno źródło shaderów dla webu, iOS i Androida

**Cel:** shadery terenu i świateł są napisane raz, w WGSL (`shared/shaders/`), a Metal (iOS) i
GLSL ES 3.00 (Android) powstają z nich automatycznie. Dziś każdy shader istnieje trzy razy: TypeGPU
w `web/src/animation/*.ts`, MSL w stringach `engine/apple/Sources/Shaders.swift` i GLSL ES w stringach
`engine/android/.../Shaders.kt`. Wspólne są tylko liczby (`shared/look.json`, `tools/look.mjs`), a
wzory przepisuje się ręcznie i według `docs/look-spec.md`. Poprawka jak ta od fal w cieniach musi
dziś trafić w trzy miejsca, a każde przepisanie może się rozjechać.

Start: 20 listopada 2026, od fal w cieniach na Obergurglu (sekcja niżej).

## Stan (20 listopada 2026)

Kroki 1–3 zrobione dla wszystkiego, co telefony rysują. Programy w `shared/shaders/`: `shadow`
(mapa cieni, z poprawką fal), `terrain` (ląd we wszystkich stylach i niebo Realistycznej), `groove`
(rowki), `lines` (ślady i liny), `models` (bryły i figury), `finish` (wykończenie Fantasy i
winieta Realistycznej). Pomocnicze: `look.wgsl` (z `look.json`), `heights`, `runs`, `tone`,
`full_screen`. Ręcznie pisanych shaderów na telefonach już nie ma (`Shaders.swift` i `Shaders.kt`
usunięte), a w webie zostały w TypeGPU tylko przejścia bez odpowiednika na telefonach (sekcja 9
`look-spec.md`: sprite'y, `toonFigures.ts`, `pointer.ts`, `lab.ts`, `sheet.ts`).

Sprawdzone:
- Web: złote klatki 0 różnych pikseli po każdym przeniesionym przejściu (przeniesienie przy starym
  ray-marchu, więc dokładnie te same klatki), potem nowy ray-march i klatki zapisane od nowa
  (`ski-realistic` pokazuje poprawkę: drabinkowy brzeg cienia u góry kadru znika).
- iOS (symulator, LiftRadar, Obergurgl w 3D, Realistyczna): przy starym ray-marchu ten sam obraz
  co `main`, różnice tylko na linach, gdzie jeżdżą krzesełka. Wszystkie biblioteki Metal (każdy
  styl) kompilują się przy starcie widoku. Kreskówkowa i Fantasy na iPhonie nie oglądane (to
  aplikacja TrailRider), sprawdzone na webie z tego samego WGSL.
- Android (emulator, LiftRadar, Obergurgl w 3D, Realistyczna): rysuje się poprawnie, w dobrej
  orientacji, tak samo jak na iOS, bez błędów GL; miękkie brzegi cieni bez prążków. Pierwsze
  uruchomienie złapało błąd generatora (pusta linia przed `#version`), poprawiony. Nie oglądane:
  dzień w TrailRider (rowki, ślad, figury) i style poza Realistyczną; ich GLSL kompiluje się tylko
  wtedy, gdy styl jest wybrany.
- Czas klatki na Galaxy A16 (Mali-G57, 1080×2340, 4× MSAA, LiftRadar, Obergurgl w 3D, debug,
  `Perf.kt` z `finish`, mediana `draw`). Przed przeniesieniem 64,8 ms; po nim 75,5 ms: ląd +11,5 ms,
  bryły +8 ms. Przyczyny i poprawki (20 listopada):
  - `toneMapped` i `modelFragment` liczyły `select` z obu gałęzi (ACES i AgX, kreskówka i
    Realistyczna), a stary Android wybierał przy kompilacji: teraz `if` po uniformie → 68,9 ms;
  - ręczne skróty starego Androida w lądzie Realistycznej (drobna rzeźba tylko blisko, warstwy
    skały tylko na skale, iskry tylko blisko i w wylosowanych komórkach, rowek tylko pod obrysem
    śladu, maski tras na poziomie 0) przeniesione do `terrain.wgsl`, więc są teraz na trzech
    platformach → **64,8 ms, jak przed**. Złote klatki: `ski-realistic` 156 pikseli (0,02%) inaczej
    przez skrót rowka, jak dotąd na Androidzie.
- Cała mapa cieni naraz (`allstrips` w `Perf.kt`): przed 9,2 ms, ze 128 krótszymi krokami 38,5 ms,
  z dokładnymi wczesnymi wyjściami (pełny cień; promień nad najwyższym szczytem, `top`) 27,8 ms, z
  rozmiarem siatki z uniformu zamiast `textureSize` 26,8 ms. Przy odtwarzaniu dnia słońce się rusza
  i co klatkę rysuje się 1/8 mapy: ~3,4 ms zamiast ~1,2. W LiftRadar słońce stoi; krok suwaka
  godziny przelicza całą mapę raz (~27 ms zamiast ~9).
- Nie zmierzone: prawdziwy iPhone (iOS nie ma odpowiednika `Perf.kt`).

Inaczej niż w planie:
- Styl to osobny punkt wejścia (`toonFragment`, `realSnowFragment`, …), jak w webie, a nie stała
  `override`: bez odmian, generator ma je w zapasie (`Variant`).
- Oś y w GLSL zależy od programu (`Target`): przejścia do tekstury (`shadow`, `groove`) w układzie
  WebGPU (`ADJUST_COORDINATE_SPACE`), żeby tekstura była ułożona jak w webie; przejścia na ekran we
  własnym układzie GL, jak dotąd rysował Android, bez odwracania klatki.
- Bryły i figury czytają wierzchołki i instancje jako atrybuty (jak dotąd Android), nie z buforów
  storage; obrys i halo to uniformy przejścia (`grow`, `flat`), nie numery instancji, bo GLES 3.0
  nie ma `baseInstance`.
- Dane przebiegów i liny to tekstury rgba32float o szerokości 1024 (`runs.wgsl`), też na iOS i w
  webie.
- Wygenerowane pliki: `engine/apple/Sources/Generated/GeneratedShaders.swift`,
  `engine/android/.../engine/GeneratedShaders.kt`, `web/src/animation/generated/shaders.ts`. Web
  bierze z nich WGSL, układ bind grupy (`*_LAYOUT`) i klasy uniformów.

## Skąd ten plan: fale w cieniach

Na mapie Realistycznej, przy niskim słońcu, miękkie brzegi cieni gór rozpadają się na drabinkowe
prążki (zrzut z Obergurgla o 13:00, nad górną stacją Plattachbahn). Winny jest ray-march mapy cieni
(`shadowFragment`, ten sam w trzech silnikach):

```
for (int i = 0; i < 48; i++) {
  light = min(light, 10.0 * (p.y - heightAt(p.x, p.z)) / t);
  t = t * 1.1 + spacing * 0.5;
}
```

- Krok rośnie o 10%, więc ~2 km od punktu ma już ~200 m, a ostatnie ~600 m. Granie Obergurgla są
  dużo węższe.
- Miękki brzeg bierze się z próbki, która najciaśniej mija grań. Przy długich krokach ta próbka raz
  trafia tuż nad grzbiet, raz daleko za niego.
- Każdy teksel mapy cieni idzie tymi samymi odległościami, więc z teksela na teksel najbliższa próbka
  zjeżdża z grani, potem następna na nią wjeżdża i tak w kółko. Miękkość cienia faluje razem z tym,
  stąd prążki.

Sprawdzone w Pythonie (port 1:1 shadera) na prawdziwych kaflach Terrarium wokół Obergurgla, ze
słońcem z 20 listopada o 13:00 (22° nad horyzontem, azymut 195°), względem wzorca z równymi krokami
co 5 m:

| Wariant | Kroki | Średni błąd | 99. percentyl | Prążki |
|---|---|---|---|---|
| Dzisiejszy (×1,1) | 48 | 0,0061 | 0,166 | wyraźne |
| Wzrost ×1,05 | 64 | 0,0033 | 0,088 | słabsze, są |
| Krok najwyżej 2 oczka | 192 | 0,0034 | 0,086 | słabsze |
| **Krok najwyżej 1,5 oczka + losowy start na teksel** | 128 | **0,0027** | **0,067** | **brak widocznych** |

Na gładkiej syntetycznej górze dzisiejszy shader nie daje fal, więc problem pojawia się dopiero przy
ostrych graniach. Losowy start (inny pierwszy krok w każdym tekselu, szum gradientowy) zamienia to,
co kroki gubią, w drobny szum, który wygładza filtrowanie mapy cieni.

Nie jest winą shadera:
- Jasne smugi wzdłuż kierunku słońca wewnątrz cieni są też we wzorcu. Robią je drobne wcięcia w
  danych wysokości na graniach.
- Pod Obergurglem kafle Terrarium mają długie, idealnie proste załamanie, najpewniej granicę między
  źródłami danych.

## Jak to ma działać

```
shared/look.json ──tools/look.mjs──▶ shared/shaders/look.wgsl (stałe)
shared/shaders/*.wgsl ─────────────┬──▶ web: import ?raw, device.createShaderModule
                                   └─▶ core/trailrider-shaders (naga) ──▶ Metal (iOS), GLSL ES 3.00 (Android)
```

- **Źródło:** `shared/shaders/*.wgsl`, jeden plik na przejście (np. `shadow.wgsl`) i pliki z
  funkcjami wspólnymi (`heights.wgsl`, `tone.wgsl`, `real_land.wgsl`). WGSL, bo web rysuje WebGPU, a
  naga tłumaczy z niego najpewniej.
- **Stałe:** `tools/look.mjs` wypisuje dodatkowo `shared/shaders/look.wgsl` (`const R_SNOW = vec3f(...)`
  itd.), tak jak dziś `Look.swift` i `Look.kt`. Interpolacja `\(...)` w Swifcie i `$` w Kotlinie
  znika z przeniesionych shaderów.
- **Odmiany stylu:** dziś stałe funkcji Metalu (`SNOW`, `FANTASY`, `REALISTIC`) i `#define` w GLSL.
  W WGSL to stałe `override`, a generator wypisuje osobny shader dla każdej użytej kombinacji (naga
  wylicza `override` przy tłumaczeniu).
- **Generator:** `core/trailrider-shaders`, mały binarny crate z naga jako biblioteką (nie naga-cli:
  dopiero biblioteka pozwala ustawić numery slotów). Wypisuje:
  - `engine/apple/Sources/Generated/GeneratedShaders.swift`: źródła MSL jako stałe Swifta, bo
    `DayRenderer.swift` kompiluje bibliotekę ze stringa (`makeLibrary(source:)`);
  - `engine/android/.../engine/GeneratedShaders.kt`: źródła GLSL ES jako `const val`;
  - nagłówek „Generated by core/trailrider-shaders from shared/shaders. Do not edit.”.
  Pliki są w repo, jak `Look.swift`, żeby budowa telefonów nie potrzebowała Rusta.
- **Uruchamianie:** `cd core && cargo run -p trailrider-shaders`. Hook / CI sprawdza, że
  wygenerowane pliki są aktualne (ponowne uruchomienie daje 0 zmian), tak jak przy `look.mjs`.
- **Web:** WGSL (z rozwiniętymi `#include`) przychodzi w `generated/shaders.ts`, a przejście tworzy
  moduł przez `device.createShaderModule` i bind grupę z wygenerowanego układu
  (`shaderBindings.ts`).

Sprawdzone 20 listopada: naga (z crates.io) tłumaczy `shadow.wgsl` z poprawką na MSL i na
`#version 300 es` (fragment i wierzchołki) bez błędów, a wynik jest czytelny.

## Ustalenia, których wymaga jedno źródło

1. **Wysokości w teksturze r32float wszędzie**, czytane `textureLoad` (bez filtrowania). Android już
   tak robi (`HEIGHTS` w `Shaders.kt`, `texelFetch`). iOS czyta dziś bufor `device const float *`,
   web bufor storage. GLES 3.0 nie ma buforów storage, więc tekstura to jedyny wspólny wybór. Do
   zmiany wiązania w `DayRenderer.swift` i `terrainLayer.ts`, a wierzchołki terenu też czytają
   wysokości z tekstury.
2. **Uniformy jako jedna struktura na przejście** (`struct Shadow { sunDir, spacing, n, lightSize }`).
   WGSL wymaga wyrównania vec3 do 16 bajtów i ten sam układ (std140) obowiązuje w GLSL. Strukturę po
   stronie Swifta i Kotlina generator też może wypisać, żeby nie dało się ich rozjechać.
3. **Sloty:** generator ustawia `[[buffer(n)]]` / `[[texture(n)]]` dla Metalu według kolejności
   `@binding` (opcje `msl::Options.per_entry_point_map`). GLES 3.0 nie ma `layout(binding=)` dla
   sampli, więc Kotlin wiąże po nazwach. Generator nadaje im stałe, czytelne nazwy (np. `u_heights`
   zamiast `_group_0_binding_1_fs`) i wypisuje je jako stałe Kotlina.
4. **Oś y na Androidzie:** naga domyślnie odwraca y i przelicza z dla GL
   (`WriterFlags::ADJUST_COORDINATE_SPACE`). Mapa cieni i to, jak teren ją czyta (`uv` ze świata),
   muszą zostać zgodne z dzisiejszymi, inaczej cienie wylądują w lustrzanym odbiciu. Sprawdzić
   zrzutem na emulatorze przed i po.
5. **Precyzja:** wynik naga ma `precision highp`, jak dziś `HEADER` w `Shaders.kt`. Na Mali
   (Galaxy A16, `docs/handoff-wydajnosc.md`) mierzyć czas klatki przed i po każdym przeniesionym
   przejściu.
6. **Nazwy wejść (`main`):** GLSL ma jeden `main` na shader, więc generator tłumaczy każde wejście
   osobno (`--entry-point` / `glsl::PipelineOptions`).

## Kroki

### 1. Mapa cieni (z poprawką fal)

- `shared/shaders/heights.wgsl`: `cell`, `halfSize`, `heightAt` (dwuliniowo, jak dziś).
- `shared/shaders/shadow.wgsl`: `fullScreen`, `shadowFragment` z poprawką: losowy pierwszy krok
  `spacing * (0.5 + jitter)`, krok `min(t * 1.1 + spacing * 0.5, t + spacing * 1.5)`, 128 kroków.
  Liczba kroków i współczynniki to liczby algorytmu, więc zostają w shaderze (`look-spec.md`, zasady).
- `core/trailrider-shaders` z generatorem, CI sprawdzające aktualność.
- iOS: wysokości jako tekstura r32float, `shadowPipeline` z wygenerowanego MSL. Android:
  `SHADOW_FRAGMENT` i `FULL_SCREEN_VERTEX` z `GeneratedShaders.kt`. Web: `shadowFragment` z
  `shadow.wgsl`.
- Usunąć trzy ręczne kopie `shadowFragment`. Zaktualizować `look-spec.md` (ray-march cieni: nowe
  kroki i odesłanie do `shared/shaders/shadow.wgsl` zamiast do `terrainLayer.ts`).
- Koszt: przejście cieni robi ~2,7 razy więcej kroków, ale mapa jest przeliczana pasami (1/8 na
  klatkę, `drawShadows`) tylko wtedy, gdy słońce się rusza. Zmierzyć na Galaxy A16 i na iPhonie.
- Sprawdzenie: Obergurgl, 13:00, ten sam kadr co na zrzucie, bez prążków na trzech platformach;
  `npm run golden` (klatki się zmienią, bo zmienia się cień: przejrzeć i przyjąć nowe).

### 2. Funkcje świateł i ląd Realistycznej

- `shared/shaders/tone.wgsl`: `aces`, `agx`, `toScreen`, `skyColor`, `realModel`.
- `shared/shaders/real_land.wgsl`: `realLand`, `pisteMaskAt`, `pisteEdgeAt`, `detailAt`, `whiteAt`.
  To ~150 linii, które dziś są trzy razy.
- Ponieważ te funkcje żyją w dużych shaderach terenu każdej platformy, przenosi się całe przejście
  lądu Realistycznej (`terrainVertex` + `terrainFragment` z `REALISTIC`), a nie same funkcje. Modele
  (`modelFragment`) korzystają z `realModel` i `toScreen`, więc też przechodzą albo dostają je w
  wygenerowanym prefiksie.
- Sprawdzenie: `ski-realistic.png` w `npm run golden` bez różnic w pikselach (to przeniesienie, nie
  zmiana wyglądu; drobne różnice w zaokrągleniach przejrzeć ręcznie), zrzuty z telefonów przed i po.

### 3. Pozostałe przejścia, po jednym

Kreskówkowa i Fantasy (`toonFragment`, `fantasySnowFragment`, `bands`, `inked`, `parchment`),
rowki (`groove`), ślad (`trail`), liny (`cable`), niebo (`sky`), przejścia wykańczające
(`FINISH_WGSL`, `REAL_FINISH_WGSL`), na końcu figury i sprite'y (`meshes.ts`, `rig.ts`,
`sprites.ts`, `toonFigures.ts`). Każde osobnym PR-em, każde ze złotymi klatkami bez różnic. Po
ostatnim `Shaders.swift` i `Shaders.kt` zawierają tylko wygenerowane pliki, a shadery TypeGPU w
webie zostają tylko tam, gdzie nie mają odpowiednika na telefonach.

## Czego nie robimy

- **Mapy cieni na CPU w Ruście.** To ~50 mln odczytów wysokości na mapę (638² teksli × 128 kroków).
  Za wolno, gdy przy szybkim odtwarzaniu słońce rusza się co klatkę, a w WebAssembly jeszcze wolniej.
- **Własnego języka czy makr** wspólnych dla MSL, GLSL i WGSL. Byłby kruchy, a naga to prawdziwy
  kompilator z walidacją.
- **Przepisania wszystkiego naraz.** Każdy krok osobno, ze sprawdzeniem złotymi klatkami.

## Otwarte pytania

- Czy web ma docelowo porzucić shadery TypeGPU dla przejść, które są w `shared/shaders/`, czy
  trzymać TypeGPU tylko jako warstwę wiązań (bufory, tekstury) wokół surowego WGSL.
- Złote klatki na telefonach (`core-plan.md`, krok 5) bardzo by tu pomogły: dziś zgodność telefonów
  sprawdza się zrzutami ręcznie.
- Jak wypisywać stałe `override`: osobny shader na kombinację (prościej, więcej tekstu) czy jeden
  z `#define` / stałymi funkcji (wymaga obróbki wyniku naga).
