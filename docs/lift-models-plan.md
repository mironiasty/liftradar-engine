# Plan: więcej rodzajów wyciągów

**Cel:** każdy wyciąg z kafli liftradar.eu wygląda i jeździ jak to, czym jest: taśma po ziemi, talerzyk,
krzesełko dwu-, cztero- czy sześcioosobowe, gondola, kolej wahadłowa z dwiema kabinami, kolejka szynowa na torze
i w tunelu. Dziś silnik zna trzy rodzaje (`LiftKind`: `Chair`, `Gondola`, `Tbar`), a resztę rysuje jako
krzesełko (`lift_kind` w `core/trailrider-core/src/ski/lift_match.rs`). Najpierw dla widoku ośrodka w świecie
realistycznym (`web/dev/resort.html`, plan liftradar `docs/3d-engine-plan.md`), potem dla dni TrailRidera.

## Co jest w danych

Wyciągi przypisane do ośrodków liftradar w kaflach `ski/v1` (OpenSkiData), listopad 2026, policzone raz na
wyciąg (z grubsza: OpenSkiData dzieli część dróg na kawałki):

| `type` w kaflu | wyciągów | w tunelu | dziś rysowany jako | co z tym zrobić |
|---|---|---|---|---|
| `chair_lift` | 2514 | 1 | krzesełko 4-os. z osłoną | krzesełko z liczbą miejsc z `occupancy` (2: 311, 3: 137, 4: 1082, 6: 786, 8: 103), osłona z `bubble` |
| `platter` | 1550 | 0 | orczyk | talerzyk: jeden drążek z talerzem |
| `magic_carpet` | 1155 | 4 | **krzesełko na podporach** | taśma na ziemi, często pod zadaszeniem |
| `t-bar` | 1033 | 0 | orczyk | bez zmian |
| `drag_lift` | 884 | 5 | orczyk | orczyk, albo talerzyk przy `occupancy` 1 |
| `gondola` | 883 | 0 | gondola | wielkość kabiny z `occupancy` (4–15) |
| `rope_tow` | 287 | 0 | orczyk | lina nisko nad ziemią na słupkach, bez wieszaków |
| `cable_car` | 207 | 2 | gondola (gęsto kabin) | kolej wahadłowa: dwie duże kabiny jeżdżące tam i z powrotem, wysokie podpory, długie przęsła |
| `funicular` | 187 | 32 | krzesełko | kolejka na torze po ziemi, wagon(y) tam i z powrotem; w tunelu tylko stacje |
| `railway` | 90 | 12 | krzesełko | jak kolejka szynowa, po krzywej linii |
| `mixed_lift` | 47 | 0 | gondola | na zmianę krzesełka i kabiny na jednej linie |
| `j-bar` | 28 | 0 | orczyk | orczyk jednostronny (kotwica) |

Kafle mają też `capacity`, `duration` (prędkość: długość przez czas jazdy, zamiast stałych 5 m/s), `heating`,
`tunnel`, a linia `c` to cała droga z wysokościami `[lon, lat, ele]`, nie tylko dwie stacje.

Najwięcej daje taśma (1155 wyciągów rysowanych dziś jako krzesełko na podporach), potem talerzyki i liczba miejsc
w krzesełkach. Najwięcej pracy wymagają kolej wahadłowa i kolejki szynowe, bo inaczej się ruszają i mają inną
geometrię.

## Co trzeba zmienić poza modelami

Dziś wyciąg to prosta między dwiema stacjami (`Line`, `Lift` w `lift_scene.rs`), z liną w pętli i krzesłami
rozstawionymi równo dookoła (`ChairSlot`, `move_cable`). Nowe rodzaje potrzebują trzech rzeczy, których nie ma:

1. **Rodzaj ruchu.** Pętla (krzesełka, gondole, orczyki, talerzyki: jak dziś), wahadło (kolej wahadłowa i
   szynowa: jeden lub dwa pojazdy jadą z jednej stacji do drugiej, stoją i wracają; na kolejce szynowej z mijanką
   w połowie), taśma (bez pojazdów, przesuwa się tekstura) i lina bez wieszaków (wyciąg linowy).
2. **Położenie.** W powietrzu na linie (jak dziś), na ziemi (taśma, wyciąg linowy, tor kolejki), pod ziemią
   (tunel: tylko stacje, opcjonalnie przerywana linia na śniegu). Tor kolejki szynowej idzie po linii `c`,
   często łukiem, więc `Line` musi umieć łamaną, nie tylko odcinek.
3. **Warianty jednego rodzaju.** Liczba miejsc w krzesełku i gondoli, osłona, na zmianę krzesełka i kabiny.

To wszystko liczy rdzeń (`lift_scene.rs`, `trailrider-core/src/ski/`), więc działa od razu w webie
(WebAssembly) i na telefonach (`trailrider-ffi`), które rysują to, co rdzeń im poda. Do sprawdzenia, czy telefony
zakładają gdzieś trzy rodzaje: `placeChairs` przekazuje rodzaj jako liczbę 0–2 (web `lifts.ts` `KINDS`,
`trailrider-ffi` `scene.rs`).

## Decyzje (16 listopada 2026)

1. **Tylko świat realistyczny.** Nowe modele powstają tylko dla Realistycznej. Kreskówka i fantasy dostają
   najbliższy istniejący model swojego świata (taśma i wyciąg linowy: orczyk, talerzyk i kotwica: orczyk,
   kolej wahadłowa i szynowa: gondola), jak dziś krzesełko za wszystko. Własne modele dla nich nie są planowane.
2. **Dni TrailRidera od razu.** Każdy etap działa od razu i w widoku ośrodka, i w dniu TrailRidera w
   Realistycznej: z pozami jeźdźca na nowych wyciągach (na talerzyku jak na orczyku, ale sam; na taśmie stoi; w
   kabinie kolei wahadłowej i w wagonie kolejki go nie widać), z nowymi fixturami i złotymi klatkami tam, gdzie
   się zmieniają (np. próbka `kasprowy-zjazd.gpx`: kolej na Kasprowy to `cable_car`; `shared/fixtures`,
   `shared/golden`, `npm run fixtures`, `npm run golden`). Zmiany w wyglądzie istniejących dni są w porządku.
3. **Tunel: stacje i przerywana linia.** Odcinek w tunelu nie jest rysowany jako wyciąg; zostają stacje (portale)
   i przerywana linia na śniegu wzdłuż tunelu, jak na mapach tras.

## Etapy

Każdy etap kończy się działającym stanem i osobnym PR, z zrzutami z `dev/resort.html` (Pitztal, Zermatt, Kasprowy,
Val Thorens, Hintertux, jakiś mały ośrodek z taśmami i talerzykami, np. `cz/spindleruv-mlyn`) i z dnia w
Realistycznej, który jeździł takim wyciągiem (decyzja 2), na webie i na telefonach.

### Etap 1: rodzaje i dane

- `LiftKind` w `ski/types.rs` rozszerzone: `Platter`, `RopeTow`, `MagicCarpet`, `CableCar`, `Funicular` (też
  `railway`), `Mixed`, plus `JBar` jako wariant orczyka. `lift_kind` czyta `type` (i `occupancy` przy
  `drag_lift`).
- Do `ResortLift` (i do wyciągu rozpoznanego w dniu) dochodzi to, co kafel o nim wie: `seats` (`occupancy`),
  `bubble`, `tunnel`, `duration`, cała linia `c` z wysokościami. W widoku ośrodka czyta to `resort.ts`.
- Prędkość z `duration` tam, gdzie jest; inaczej typowa dla rodzaju (taśma ~0,5 m/s, talerzyk ~3, krzesełko
  odczepiane ~5, kolej wahadłowa ~10, kolejka szynowa ~10).
- Na razie bez nowych modeli: nowe rodzaje rysują się jak dziś, ale już z dobrymi danymi. Testy rdzenia z
  wyciągami każdego rodzaju (fixtury z prawdziwego kafla).
- **Stan (16 listopada 2026): zrobione, inaczej niż wyżej co do `LiftKind`.** `LiftKind` zostaje tym, jak wyciąg
  jest rysowany (trzy rodzaje); to, czym jest, niesie nowe `LiftFacts` (`ski/types.rs`, w `ResortLift` i
  `RecognisedLift`, w JSON-ie płasko): `type` z OpenSkiData, `seats`, `bubble`, `tunnel`, `speed` (długość z
  podjazdem przez `duration`, wierzona między 0,2 a 15 m/s). Nowe rodzaje rysunku dochodzą do `LiftKind` razem z
  modelami, w etapach 2–5. Kafle czytają też `occupancy`, `capacity`, `duration`, `bubble`, `tunnel`, a trasy
  `lr`. Prędkość wyciągu bez przejazdów: z mapy, inaczej typowa dla rodzaju (`usual_speed` w `lift_scene.rs`),
  więc stojące wyciągi w dniach jeżdżą teraz każdy swoim tempem (fixtury `ski/` i złote klatki `ski-*` zapisane
  na nowo). Widok ośrodka bierze wyciągi z rdzenia (`lifts_of_resort`, w WebAssembly `SkiTiles.resortLifts`),
  tak jak dzień wyciągi swojego ośrodka: każdy raz, bez nieczynnych i bez tych, których nie ma jak narysować
  (`NOT_DRAWN`: taśmy, kolejki szynowe, do etapów 2 i 5). Cała linia `c` dojdzie z etapem 5, kiedy będzie
  potrzebna.

### Etap 2: wyciągi po ziemi (taśma, talerzyk, wyciąg linowy, kotwica)

- `realistic_lift.rs`: talerzyk (drążek ze sprężyną i talerzem, jak `draw_t_bar` z jednym miejscem), kotwica,
  wyciąg linowy (słupki ~1,5 m, lina na wysokości dłoni, bez wieszaków), taśma (płaski pas z bokami i
  opcjonalnym półokrągłym zadaszeniem z `tunnel`, stacje: krótkie rampy).
- Taśma w rdzeniu: położenie „na ziemi” wzdłuż terenu, bez podpór i liny, ruch jako przesunięcie wzoru pasa w
  shaderze (web `meshes.ts`, Metal i GLSL później), albo w pierwszej wersji nieruchoma.
- Zestawy `realistic` w `LIFT_KITS` (web) i `lift_kit` (`trailrider-ffi/src/kits.rs`); kreskówka i fantasy biorą
  najbliższy istniejący (decyzja 1).
- W dniu: jeździec na talerzyku i kotwicy (jak na orczyku, sam), na taśmie stoi, na wyciągu linowym trzyma linę.
- **Stan (16 listopada 2026): zrobione, bez ruchu taśmy i bez galerii.** `LiftKind` ma `Platter`, `Jbar`,
  `Ropetow`, `Carpet` (numery 3–6); `lift_kind` daje je z `platter`, `j-bar`, `rope_tow`, `magic_carpet` (taśmy nie są
  już w `NOT_DRAWN`). Każdy rodzaj ma swoją wysokość i rozstaw linii (`LiftSizes::height`, `gap`, `spacing`):
  lina wyciągu linowego `ROPE_TOW_HEIGHT` nad śniegiem, zawsze wzdłuż terenu, słupki co pół rozstawu podpór; taśma
  to odcinki `CARPET_PIECE` leżące na śniegu (podpory z nowym `pitch`, pochylone ze stokiem), bez liny i bez
  krzesełek. Modele w `realistic_lift.rs` (`realPlatter`, `realJBar`, `realRopePost`, `realRopeStation`,
  `realCarpet`, `realCarpetStation`, ich `ridden…` i stacje pośrednie), carrier w `draw_drag` (`DragEnd`), jeździec
  stojący w `draw_standing_as` (`Hold`: drążek, tyczka talerzyka, lina, same kijki). Tylko świat realistyczny:
  `LiftStyle::all_kinds` (web `buildLifts(…, { allKinds })` z mapy, FFI ze świata); bez niego `in_three_kinds` robi
  z nowych orczyki, a nieujeżdżone taśmy pomija, jak dotąd. `?world=realistic&lift=platter` w
  `dev/figures-cartoon.html` pokazuje modele. Złote klatki bez zmian (Hintertux takich wyciągów nie ma). Zostaje:
  pas taśmy stoi (przesuwanie wzoru w shaderze), galeria nad taśmą z `tunnel`, telefony sprawdzone tylko
  kompilacją rdzenia.

### Etap 3: krzesełka i gondole według danych

- Krzesełko z 2, 3, 4, 6 i 8 miejscami (szerokość siedziska z liczby miejsc, wieszak i rama jak dziś), z osłoną
  albo bez (`bubble`), krzesełka stałe (2–3 os., bez osłony) odróżnione od odczepianych po prędkości. Dziś jest
  jedno, czteroosobowe z osłoną (`CHAIR_HALF`).
- Gondola 4–15 os.: większa kabina; odstęp kabin z `capacity` i prędkości zamiast stałego `chairSpacing`.
- `mixed_lift`: co któraś pozycja na pętli to kabina (`ChairSlot` z rodzajem pojazdu).
- Rozstaw podpór według rodzaju (krzesełko ~150 m, gondola ~250 m, orczyk ~80 m) w `LiftStyle`.
- **Stan (16 listopada 2026): zrobione.** Wyciąg ma wariant (`variant_of` w `lift_scene.rs`, z `seats`, `bubble`,
  `type`; tylko z `LiftStyle::all_kinds`, inaczej 0): krzesełka 0 cztery z osłoną (jak dotąd, i bez danych),
  1 dwa, 2 trzy, 3 cztery bez osłony, 4/5 sześć bez/z, 6/7 osiem bez/z; gondole 0 osiem (jak dotąd), 1 cztery do
  sześciu, 2 dziesięć do dwunastu, 3 piętnaście i więcej, 4 mieszany. Wariant niosą `Pylon`, `Station`, `Chair` (jego
  9. liczba w `packed`, fixtury `lifts/*/chairs.f64` też) i `KindChairs`; web dzieli części po `partKey`, a modele
  wybiera `liftKit(world, kind, variant)` (`REAL_VARIANTS` w `meshes.ts`), FFI `lift_look` (`kits.rs`). Sześć i
  osiem miejsc oraz mieszany mają linie `WIDE_GAP` (1,95×) dalej od siebie, z szerszymi podporami i stacjami
  (`realPylonWide`, `realStationWide`, `realMiddleStationWide`). Mieszany: co czwarta pozycja kabina, reszta
  krzesełka sześcioosobowe. Odstęp pojazdów z przepustowości (`capacity` w `LiftFacts`) tylko w rozmiarach
  prawdziwych (`LiftStyle::pylon_m`, widok ośrodka): w dniu jednostka jest kreskówkowa i pojazdy by na siebie
  nachodziły. Rozstaw podpór według rodzaju też tylko tam (gondola 1,6×, orczyki 0,55× krzesełka). Na złotej klatce
  `ski-realistic` gondole Hintertuxu (24 miejsca) mają teraz największą kabinę. `dev/figures-cartoon.html` ma
  `?variant=`.

### Etap 4: kolej wahadłowa

- Ruch wahadłowy w `lift_scene.rs`: dwie kabiny na dwóch linach, jedna jedzie w górę, druga w dół, mijają się w
  połowie, stoją na stacjach (czas z `duration`), bez pętli i bez kół zwrotnych.
- Modele: duża kabina (60–125 os., z `occupancy`), wysokie kratowe podpory, rzadkie (często 1–3 na całej
  linii, bez danych: co ~800 m na najwyższych miejscach terenu), masywne stacje. Lina zwisa między podporami
  łukiem (nie jak dziś prosto), bo przęsła mają setki metrów.
- W dniu: jazda koleją wahadłową to przejazd kabiny, w której jeździec jest (niewidoczny); kabina rusza, kiedy
  ruszył on, druga jedzie naprzeciw.
- To naprawia Kasprowy (dziś gondola z kabinami jedna przy drugiej) i Pic du Midi, Zugspitze, Aiguille du Midi.
- **Stan (16 listopada 2026): zrobione, razem z etapem 5.** `LiftKind::Tram` (7, z `cable_car`); kreskówka i
  fantasy rysują go jak gondolę (`in_three_kinds`). Ruch wahadłowy (`LiftKind::shuttles`, `Lift::shuttle_f`): lina
  „biegnie” jak dotąd (`Cable::run`), a jej przebieg to czekanie na dole, jazda w górę, czekanie na górze, zjazd;
  czekanie `SHUTTLE_WAIT_S` (40 s przy prawdziwej prędkości, krócej, kiedy wyciąg chodzi szybciej). Pierwsza kabina na
  linie po prawej, druga naprzeciw (1 − f) po lewej, `TRAM_GAP` (1,8×) dalej od środka niż zwykle, liny
  `TRAM_HEIGHT` (1,5×) wyżej nad stacjami, bo kabina wisi nisko. Podpory (`tram_knots`): tam, gdzie lina zeszłaby
  bliżej niż `TRAM_CLEAR` nad ziemię, w najgorszym miejscu, `TRAM_TOWER` wysokie, najwyżej `TRAM_TOWERS`; między nimi
  lina zwisa łukiem (`sagging`, `TRAM_SAG` przęsła). Jeździec jedzie w pierwszej kabinie, niewidoczny (zestaw ma
  kabinę jako `riddenChair`); jego przejazd przesuwa linę, więc druga kabina jedzie naprzeciw. Modele: `realTramCabin`,
  `realTramTower` (kratowa głowica, nogi rozciągane do ziemi), `realTramStation`. Bez wariantów wielkości kabiny i
  bez danych o prawdziwych podporach (OpenSkiData ich nie ma). Bez złotej klatki: próbka `kasprowy-zjazd.gpx` nie
  jedzie koleją (zjazd), a złote klatki narciarskie to Hintertux.

### Etap 5: kolejki szynowe i tunele

- `Line` jako łamana z `c` (wysokości z kafla albo z terenu), tor na ziemi: dwie szyny, podkłady, nasyp lub
  most tam, gdzie teren opada pod linię.
- Jeden albo dwa wagony wahadłowo (kolejka szynowa z mijanką w połowie), `railway` (np. Tramway du Mont-Blanc,
  Gornergrat) jako pociąg po tej samej łamanej.
- `tunnel`: odcinki pod ziemią nie są rysowane; zostają stacje (portale) i przerywana linia na śniegu wzdłuż
  tunelu (decyzja 3), malowana jak trasy (`pistes.ts` po stronie webu, obraz tras podawany telefonom z rdzenia).
  Dotyczy każdego rodzaju, poza taśmą: taśma oznaczona `tunnel` ma zadaszenie (galerię) zamiast ukrycia.
- W dniu: przejazd w tunelu, często bez GPS (luka w nagraniu między stacjami), rozpoznany jako jazda tą kolejką.
- To naprawia Pitztal (Gletscherexpress), Zermatt (Sunnegga), Saas-Fee (Metro Alpin), Val d'Isère (Funival).
- **Stan (16 listopada 2026): zrobione, bez nasypów i mostów.** `LiftKind::Funicular` (8, z `funicular` i
  `railway`; wariant 1 to kolej: jeden pociąg bez mijanki). Cała linia z kafla idzie jako `path` w `ResortLift` i
  `RecognisedLift` (tylko kolejki, przy co najmniej trzech punktach), a kawałki jednej kolejki na mapie, każdy
  zaczynający się tam, gdzie poprzedni kończy (`PIECE_M`), są sklejane w jeden tor (`whole_track`). `Lift::point`,
  `normal_at`, `yaw_at` i `f_of` idą po łamanej (`Path`). Tor leży na ziemi (`RAIL_HEIGHT`), w kawałkach `TRACK_PIECE`
  pochylonych ze stokiem (`realTrack`, jako podpory, jak taśma), z linią wzdłuż środka, żeby kolejkę było widać z
  daleka. Dwa wagony (`realFunicularCar`) mijają się w połowie (`passing`: tor rozchodzi się na dwa przez
  `PASSING_HALF` linii), pochylone jak tor; pociąg to `realTrain`. Stacje `realRailStation`. Tunel (`LiftFacts::tunnel`,
  tylko z `all_kinds`, każdy rodzaj poza taśmą): bez liny, podpór i pojazdów, ze stacjami (portalami) i przerywaną
  linią nad ziemią z odcinków liny (`DASHES_M`), więc telefony rysują ją tak jak liny, bez nowego kodu. Wysokości
  z kafla nie mówią, które odcinki są pod ziemią (OpenSkiData bierze je z modelu terenu), więc tunel to cały
  wyciąg. Zostaje: nasyp i most tam, gdzie teren opada pod tor (tor idzie po terenie), galeria nad taśmą,
  rozpoznawanie przejazdu w tunelu bez GPS.

### Etap 6: telefony i porządki

- Telefony: modele przychodzą z rdzenia, ale ruch taśmy (shader), łuki lin, tor i przerywana linia tunelu muszą
  działać w `DayRenderer.swift` i `DayRenderer.kt`, jeśli nie zostały zrobione w swoich etapach; złote klatki
  telefonów, gdy powstaną.
- `docs/look-spec.md`: nowe modele i ruchy opisane tak, żeby Metal i GLSL dało się napisać z samego specu.
- **Stan (16 listopada 2026): zrobione bez nowego kodu na telefonach.** Wszystko, co doszło, rdzeń podaje jako to,
  co telefony już rysują: łuki lin, linia toru i przerywana linia tunelu to odcinki lin, tor i taśma to podpory z
  `pitch`, a ruch taśmy to żeberka (`realCarpetRib`, co `CARPET_RIB`) jadące jak pojazdy po pasie, zamiast
  przesuwania wzoru w shaderze. Obrót o `pitch` mają już shadery Metal i GLSL (`turnModel`, `turn`). Taśma oznaczona
  `tunnel` ma galerię (wariant 1, `realCarpetGallery`). `docs/look-spec.md` 5.1 opisuje wyciągi. Telefony
  sprawdzone kompilacją FFI; złotych klatek telefonów jeszcze nie ma.

## Poza zakresem

Wyciągi letnie i towarowe, gondole z OpenSkiData oznaczone jako planowane lub w budowie (kafle ich nie mają),
napisy z nazwami wyciągów, stan otwarty/zamknięty (to etap 4 planu liftradar).
