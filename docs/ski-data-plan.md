# Plan: ośrodki i wyciągi z OpenSkiData w liftradar i TrailRiderze

Ten sam plik leży w obu repozytoriach: `liftradar/docs/ski-data-plan.md` i
`trailrider/docs/ski-data-plan.md`.

**Cel:** TrailRider rozpoznaje w GPX, którymi wyciągami jechał użytkownik (i jakiego typu były),
oraz nazwę ośrodka, a jeśli ośrodek jest w liftradar, to nazwę i link z liftradar.eu. Dane
pochodzą z OpenSkiData, a liftradar.eu tnie je raz dziennie na statyczne kafelki.

## Dane wejściowe (stan z 6 listopada 2026)

- Pliki: `https://tiles.openskimap.org/geojson/lifts.geojson` (119 MB) i `ski_areas.geojson`
  (21 MB). Strona projektu to <https://openskidata.org>, a typy pól są w paczce npm
  `openskidata-format`.
- Zasady: automatyczne pobieranie najwyżej raz dziennie. Kafelków wektorowych z
  `tiles.openskimap.org` nie wolno używać bezpośrednio. Format nie jest stabilny, więc pola mogą
  się zmieniać.
- Licencja: ODbL. Atrybucja: *„Data from OpenSkiData / OpenSkiMap.org, © OpenStreetMap
  contributors (ODbL), Skimap.org, Who's On First, © Mapterhorn”*.
- Identyfikatory obiektów OpenSkiData zmieniają się przy każdej codziennej przebudowie. Do
  łączenia używamy identyfikatorów OSM (`sources[].id`, np. `way/123`) albo Wikidata.
- **33 379 wyciągów** i **12 404 ośrodki**. 9 238 ośrodków to tylko punkty bez obrysu, a 6 129
  wyciągów nie ma przypisanego ośrodka (pole `skiAreas` jest puste).
- `liftType` (po polsku w nawiasach):
  - `chair_lift` 9564 (krzesełka)
  - `platter` 4696 (talerzyki)
  - `drag_lift` 4322 (orczyki)
  - `magic_carpet` 3403 (taśmy)
  - `t-bar` 3026 (orczyki dwuosobowe)
  - `funicular` 2553 (koleje linowo-terenowe)
  - `gondola` 2185
  - `rope_tow` 1911 (wyciągi linowe)
  - `cable_car` 1168 (kolejki wahadłowe)
  - `railway` 222, `j-bar` 220, `mixed_lift` 109
- Statusy wyciągów: `operating` 31 015, `abandoned` 1 044, `disused` 923, `proposed` 345,
  `construction` 40, `planned` 12.
- Kafelki z10 (około 25–40 km): **4 665 kafelków z wyciągami**, mediana 2 wyciągi na kafelek,
  95% kafelków ma do 29, najwięcej 252. Dla porównania z9 daje 3 079 kafelków, a z11 6 615.
- Łączenie z liftradar: z 553 obrysów w `liftradar/assets/areas.geojson` 376 łączy się z
  ośrodkiem OpenSkiData po samym identyfikatorze OSM (52 z nich z więcej niż jednym). 647 z 731
  ośrodków liftradar ma ośrodek OpenSkiData w promieniu 3 km.

---

## Plan A: liftradar, czyli kafelki z danymi narciarskimi

**Gdzie:** repozytorium `liftradar` (strona, gałąź `main`), bo tam są już `assets/areas.geojson`
i skrypty OSM. `liftradar-fetcher` zostaje bez zmian.

### A1. Skrypt `scripts/ski_tiles.py`

Wejście: `ski_areas.geojson`, `lifts.geojson`, `../liftradar-data/json/index.json` i
`assets/areas.geojson`. Wyjście: katalog `ski/`.

1. **Filtr wyciągów:** odrzucamy statusy `proposed`, `planned` i `construction`. Zostawiamy
   `disused` i `abandoned`, bo stary GPX mógł jechać wyciągiem, którego już nie ma.
2. **Uproszczenie linii** algorytmem Douglasa–Peuckera z tolerancją około 5 m. Współrzędne
   zaokrąglamy do 5 miejsc po przecinku (około 1 m), wysokość do pełnego metra. Zostawiamy tylko
   pola: typ, nazwa, `ref`, status, identyfikator OSM i ośrodek.
3. **Przypisanie wyciągu do ośrodka liftradar (`lr`)**, w tej kolejności:
   1. środek wyciągu leży w obrysie z `areas.geojson`, który już rozdziela obszary dzielone przez
      kilka ośrodków,
   2. ośrodek wyciągu w OpenSkiData ma identyfikator OSM z listy `osm` któregoś ośrodka
      liftradar,
   3. dla ośrodków liftradar bez obrysu: ich `location` leży najwyżej około 2 km od wyciągu.
4. **Ośrodki w kafelku:** każdy ośrodek OpenSkiData, którego wyciągi lub obrys dotykają kafelka,
   także ośrodki będące tylko punktem (na potrzeby nazwy awaryjnej). Dla każdego zapisujemy nazwę
   z OpenSkiData oraz, jeśli jest połączenie, `lr` i **nazwę z liftradar** (z `json/index.json`).
5. **Kafelkowanie z10** w schemacie XYZ (tym samym co kafelki terenu). Wyciąg trafia do każdego
   kafelka, którego dotyka, a puste kafelki pomijamy.
6. **Kontrola jakości:** jeśli liczba wyciągów lub ośrodków spadnie o ponad 15% względem
   poprzedniej wersji, albo zabraknie oczekiwanych pól, skrypt kończy się błędem i zostaje
   poprzednia wersja.

### A2. Format: `ski/v1/10/{x}/{y}.json`

```json
{
  "v": 1,
  "areas": [
    { "name": "Hintertuxer Gletscher",
      "lr": { "id": "at/hintertux", "name": "Hintertux" },
      "osm": "way/123", "wd": "Q…" }
  ],
  "lifts": [
    { "type": "gondola", "name": "Gletscherbus 1", "ref": "1",
      "status": "operating", "osm": "way/456",
      "area": 0, "lr": "at/hintertux",
      "c": [[11.6812, 47.0901, 1495], [11.6655, 47.0790, 2100]] }
  ]
}
```

(Wartości w przykładzie są poglądowe.)

- `lifts[].area` to indeks w `areas` tego samego kafelka.
- `lifts[].lr` to identyfikator ośrodka liftradar w postaci `<country>/<id>`, a nie `areas[].lr`,
  bo obszar dzielony przez kilka ośrodków liftradar rozdziela się na poziomie wyciągów.
- `ski/v1/meta.json` zawiera czas budowy, znacznik czasu danych OSM, zoom, liczby obiektów i
  atrybucję. Aplikacja dokleja z niego `?b=<build>`, żeby nie dostawać starych plików z cache.
- `schema/ski-tile.schema.json` dochodzi tak jak przy pozostałych plikach JSON.

### A3. Codzienna aktualizacja

- Nowy workflow `.github/workflows/ski.yml` z cronem raz dziennie, np. o 03:00 UTC (OpenSkiData
  buduje się około 01:00 UTC). Pobiera dane, uruchamia skrypt, pakuje `ski/` do jednego archiwum
  `tar.gz` i publikuje je jako zasób stałego wydania GitHub `ski-latest`. Na koniec uruchamia
  `pages.yml`.
- `pages.yml` przy każdym wdrożeniu rozpakowuje ostatnie archiwum do `_site/ski/`. Dzięki temu:
  - zasada „najwyżej jedno pobranie dziennie” jest zachowana, choć strona wdraża się dwa razy
    dziennie,
  - w git nie przybywa codziennie około 4,7 tys. zmienionych plików,
  - zostaje jeden Worker bez R2.
- Trzeba sprawdzić limit liczby plików statycznych w Workerze dla naszego planu. Strona plus dane
  plus około 4,7 tys. kafelków to rząd kilku tysięcy plików. Jeśli limit okaże się za ciasny,
  przechodzimy na z9 (około 3,1 tys. kafelków) albo na R2.

### A4. Nagłówki, dokumentacja i licencja

- W `_headers` dla `/ski/*` ustawiamy `Access-Control-Allow-Origin: *`, bo TrailRider działa na
  `rider.liftradar.eu`, czyli innym originie, oraz `Cache-Control: public, max-age=86400`.
- `about.html`: w części „For developers” opis `ski/` i licencja **ODbL**. Kafelki są publiczne,
  więc warunek share-alike jest spełniony.
- `sources.html`: atrybucja OpenSkiData (jak wyżej).
- Tłumaczenia de/fr/it/pl w tej samej zmianie, zgodnie z `CLAUDE.md` (`npm run check`), oraz
  README z sekcją „Ski tiles”.

---

## Plan B: TrailRider, czyli korzystanie z kafelków

### B1. Pobieranie: `web/src/core/ski/`

- Z obszaru trasy plus 1 km marginesu liczymy kafelki z10. Zwykle to 1–2 pliki.
- Pobieramy `meta.json` i kafelki z `https://tiles.liftradar.eu/ski/v1/…`. Odpowiedź 404 oznacza brak
  danych dla kafelka, a błąd sieci oznacza zachowanie takie jak dziś.
- Linie przeliczamy do lokalnych metrów merkatora, tak jak robi to `prepare.ts`.

### B2. Dopasowanie wyciągów

Na każdym odcinku `LIFT` z `prepare.ts`:

- **Kandydaci:** wyciągi, których obszar leży w promieniu 200 m od odcinka.
- **Ocena:**
  - średnia odległość punktów odcinka od linii wyciągu, około 40 m lub mniej,
  - początek blisko dolnej stacji, a koniec blisko górnej, czyli zgodny kierunek pod górę,
  - pokryta część długości wyciągu, co najmniej około 60%.
- **Przejazdy, których zegarek nie nagrał** (Auto Run): mamy tylko końce, więc dopasowujemy dolną
  i górną stację w promieniu około 100 m.
- Wynik na każdy odcinek to `{ lift, score }` albo brak dopasowania.
- Później można też dociągnąć trasę wyciągu do prawdziwej linii liny.

### B3. Typy wyciągów w silniku

Dziś `web/src/animation/player.ts` (około linii 333) buduje jeden `createLiftStage` dla
wszystkich wyciągów jednym zestawem modeli. Do zmiany:

- `web/src/animation-api.d.ts`: do `DayMeta` dochodzi
  `lifts?: { from: number; to: number; type: LiftType }[]` (zakresy próbek),
- w `player.ts` osobny `createLiftStage` dla każdego typu, z `LIFT_KITS[map][type]`
  (`web/src/animation/meshes.ts`).
- **Mapowanie:**
  - `chair_lift` → `chair`
  - `gondola`, `cable_car`, `mixed_lift` → `gondola`
  - `t-bar`, `j-bar`, `platter`, `drag_lift`, `rope_tow` → `tbar`
  - `magic_carpet`, `funicular`, `railway` i wyciągi bez dopasowania → `chair`, jak dziś,
    dopóki nie powstaną dla nich modele.

### B4. Nazwa ośrodka

1. Większość głosów wśród dopasowanych wyciągów po polu `lr`, a wtedy **nazwa i link z
   liftradar**: `https://liftradar.eu/resort.html?r=<country>/<id>`.
2. Jeśli nic nie ma `lr`: nazwa ośrodka z OpenSkiData, według większości głosów.
3. Jeśli nie ma żadnego dopasowania: ośrodek, w którego obrysie leży trasa, a potem najbliższy
   punkt ośrodka w promieniu 3 km.
4. W przeciwnym razie nazwy nie pokazujemy.

Jeśli ośrodek jest w liftradar, można później dociągnąć `json/<country>/<id>.json`, np. żeby
pokazać warunki śniegowe.

### B5. Interfejs i zapis

- **Nazwa ośrodka:** pokazujemy ją na podglądzie, w bibliotece i ewentualnie w tytule pliku
  wideo. Teksty dodajemy w `shared/i18n/en.json` i `pl.json`.
- **Biblioteka:** w `web/src/storage/library.ts` przy zapisanym pliku przechowujemy nazwę ośrodka, `lr` i
  typy wyciągów, żeby nie pobierać ich ponownie.
- **Linki do przejazdu** (`web/src/core/share.ts`): niczego nie dodajemy. Po otwarciu linku
  dopasowanie liczy się od nowa.
- **Atrybucja:** dopisek OpenSkiData i OSM, gdy pokazujemy nazwę lub dopasowane wyciągi.
- **README, sekcja „Internet”:** zapytania o kafelki do liftradar.eu zdradzają obszar około
  30 km, tak jak kafelki terenu. Sam GPX nadal nie opuszcza przeglądarki.

### B6. Testy

- Dopasowanie na danych syntetycznych: krzesełko, orczyk, przejazd z Auto Run, dwa równoległe
  wyciągi.
- Zapisany kafelek z Kasprowego jako dane testowe i `shared/samples/kasprowy-zjazd.gpx`:
  oczekiwane wyciągi i nazwa ośrodka.
- Brak sieci lub 404, i aplikacja działa jak dziś.

Android i iOS mogą później korzystać z tych samych kafelków. W pierwszym etapie zmiany obejmują
tylko web.

---

## Kolejność

1. Plan A, kroki A1–A2 lokalnie: skrypt i sprawdzenie rozmiarów kafelków, w tym tego z 252
   wyciągami.
2. Plan B, kroki B1–B2 na lokalnych kafelkach: czy dopasowanie działa na prawdziwych
   przejazdach.
3. Plan A, kroki A3–A4: workflow, nagłówki i dokumentacja, wdrożenie.
4. Plan B, kroki B3–B6.
