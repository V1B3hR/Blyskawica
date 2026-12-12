# Siłownia Błyskawicy — porównanie odczytu sygnałów

**Wynik z 11 grudnia 2026.** Dla wszystkich trzech ziaren i obu wariantów treningu odczyt średniego stanu ukrytego z zachowaniem znaku poprawił rozpoznanie szybciej narastającego sygnału. Przewaga utrzymała się po ponownym wczytaniu wag na drugim zestawie testowym. Eksperyment dotyczy modelu AdaptiveModel w Pythonie i syntetycznych sygnałów liniowych z szumem.

## Warunki porównania

Każdy przebieg na CPU używał 512 zrównoważonych par treningowych po 32 próbki na sygnał. Oba sygnały miały niezależne przesunięcia początkowe i szum Gaussa o odchyleniu 0,25. W wariancie `repeat` druga prezentacja powtarzała parę. W `swap` odwracała kolejność sygnałów i etykietę. Oba warianty dały 1024 prezentacje na epokę, 5 epok, partie po 32 i dokładnie 160 kroków Adam przy współczynniku uczenia 0,003. Model miał 16 węzłów i wymiar ukryty 32.

Punkt oznacza poprawną odpowiedź na tę samą parę **w obu kolejnościach**, począwszy od identycznego stanu modelu. Każda kolumna dotyczy 512 par. Pierwszy test miał ziarno treningowe powiększone o 10 000, drugi o 50 000. Drugi test wykonano po wczytaniu checkpointu. Osobne wyniki dla pojedynczych prezentacji zawiera [zapis pomiarów JSON](2026-12-12-silownia-sygnaly.json).

| Ziarno | Trening | Aktywność, przed → po | Aktywność, drugi test | Stan ze znakiem, przed → po | Stan ze znakiem, drugi test |
|---:|---|---:|---:|---:|---:|
| 42 | repeat | 0 → 0 | 0 | 1 → 206 | 215 |
| 42 | swap | 0 → 0 | 0 | 1 → 106 | 118 |
| 142 | repeat | 0 → 0 | 0 | 23 → 290 | 320 |
| 142 | swap | 0 → 29 | 36 | 23 → 199 | 211 |
| 242 | repeat | 0 → 0 | 0 | 13 → 217 | 208 |
| 242 | swap | 0 → 0 | 0 | 13 → 220 | 215 |

## Interpretacja i ograniczenia

Najwyższy wynik drugiego testu wyniósł 320/512 (62,5%) przy ziarnie 142 i powtarzaniu. Wcześniejsza próba diagnostyczna na zamrożonych modelach wskazała, że informację o kierunku można odczytać liniowo ze stanu ukrytego. W obecnym eksperymencie decyzję podejmował sam trenowany model. Nowa warstwa otrzymywała 32 średnie składowe stanu ukrytego, poprzednia 16 skalarnych aktywności. Osobne porównanie przy tej samej liczbie cech jest potrzebne do rozdzielenia wpływu znaku i wymiaru. Zakres walidacji obejmuje trzy ziarna i jeden generator danych.

W lokalnym drzewie eksperymentalnym odtworzenie pojedynczego treningu umożliwia `python -m scripts.compare_signal_orders repeat 42 --readout signed_hidden_mean`. Pozostałe przebiegi używają wariantu `swap`, ziaren 142 i 242 oraz odczytu kontrolnego `activity`. Po przygotowaniu obu kompletów checkpointów `python -m scripts.compare_signal_readouts` powtarza porównanie na drugim zestawie. Ten zapis dokumentacji utrwala wyniki niezależnie od lokalnego katalogu `target/`; kod treningowy jest odrębną zmianą.
