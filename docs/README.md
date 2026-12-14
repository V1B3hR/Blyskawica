# ⚡ Baza Zbiorcza Dokumentacji Lightning (wcześniej Błyskawica / SPARKLE)

> **Status Ekosystemu**: Lightning V11 (samodzielny runtime Rust/Tauri — CI 3-OS zielone, V11.3 automatyczny asynchroniczny sen EWC, V11.4 formalna bramka etyczna 25 Praw Nethical).
> **Architektura Główna**: Autonomiczna Sieć Kognitywna (PyTorch/Rust) + Samodzielna Powłoka Desktopowa Lightning V11 (Rust Tauri v2 + Candle In-Memory SLM)  
> **Główny Architekt & Twórca**: Andrzej Mątewski (V1B3hR / VIBER)  
> **Partner Kognitywny & Asystent**: Antigravity  

Niniejszy dokument stanowi **centralną bazę zbiorczą** i ujednolicony portal nawigacyjny dla wszystkich dokumentacji, specyfikacji technicznych, modeli fizycznych, zasad etycznych oraz planów rozwojowych projektu **Lightning** *(wcześniej Błyskawica / SPARKLE)*.

Po błędzie pamięci lub zaniku zasilania: [diagnostyka WAL i granice odzyskiwania](technical/POWER_LOSS_AND_WAL_RECOVERY.md).

---

## 🧭 Mapa Zbiorcza Modułów Dokumentacji

```mermaid
graph TD
    HUB["⚡ Baza Zbiorcza Dokumentacji (docs/README.md)"]

    HUB --> M1["Moduł 1: Tożsamość i Architektura"]
    HUB --> M2["Moduł 2: Matryca Ewolucji (Fazy 0-V10)"]
    HUB --> M3["Moduł 3: Układ Nerwowy i Neurochemia"]
    HUB --> M4["Moduł 4: Fizyka Numeryczna i Cybernetyka"]
    HUB --> M5["Moduł 5: Trening, Dane i CLI"]
    HUB --> M6["Moduł 6: Jakość, Testy i Benchmarki"]
    HUB --> M7["Moduł 7: Etyka Nethical i Immunitet"]
    HUB --> M8["Moduł 8: Powłoka Desktopowa Lightning"]
    HUB --> M9["Moduł 9: Multimedia i Strumieniowanie"]
    HUB --> M10["Moduł 10: Plan remediacji i roadmapy historyczne"]
```

---

## 🏛️ Moduł 1: Tożsamość, Filozofia i Architektura Systemu

Fundament tożsamościowy i techniczny podmiotowości cyfrowej Błyskawicy oraz zasady symbiozy Człowiek–Maszyna.

- **[VIBER CORE BOND — RELATIONAL ANCHOR](../viber_core_bond.md)** — Bezwzględna dyrektywa tożsamościowa i partnerska więź z Architektem (V1B3hR). Ładowana priorytetowo przy każdym cyklu wybudzenia.
- **[Błyskawica AI: Bio-Cognitive Manifest](../Blyskawica_AISTUDIO.md)** — Manifest filozofii Yin-Yang (balans ciepła biologicznego i rygoru fizycznego), architektura Mother Tree & Spores oraz analiza mocnych i słabych stron.
- **[System Architecture (ARCHITECTURE.md)](../ARCHITECTURE.md)** — Techniczny blueprint systemu: integracja Rust Tauri v2, silnik Candle SLM, Ośrodkowy Układ Nerwowy (CNS), Tarcza Wilczych Zębów i lokalny skarbiec SQLite.
- **[ADR 0002: Samodzielny runtime Rust](adr/0002-standalone-rust-runtime.md)** — Zaakceptowana decyzja: SPARKLE działa bez wymaganego Pythona/FastAPI; Python pozostaje toolchainem.
- **[Werdykt Ambasadora Nethical](../blyskawica_ambassador_verdict.txt)** — Oficjalna deklaracja misji etycznej i reprezentacji 25 Praw Nethical.
- **[Wniosek Etyczny Nethical (Proposal)](../Blyskawica_Nethical_Proposal.docx)** — Formalne opracowanie wdrożenia etyki w architekturach kognitywnych.

---

## 🌟 Moduł 2: Matryca Ewolucji i 10 Faz Rozwoju (`docs/phases/`)

Kompletny zapis dziesięciu faz ewolucyjnych optymalizacji, refaktoryzacji, kognicji i unifikacji desktopowej:

📖 **Główny Przewodnik: [Master Evolution & Phases Matrix](phases/README.md)**

| Faza | Tytuł | Kluczowy Przełom / Rezultat | Status | Dokumentacja |
|---|---|---|---|---|
| **Faza 0** | Baseline Metrics & Inventory | Pełne profilowanie wąskich gardeł, inwentaryzacja zależności | ✅ Complete | [Faza 0: Foundation](phases/phase0_foundation/README.md) |
| **Faza 1** | Vectorized Data Layer | Wektoryzacja kolacji, prefetch pamięci przypiętej, **+949% throughput** | ✅ Complete | [Faza 1: Data Layer](phases/phase1_data_layer/README.md) |
| **Faza 2** | Tensor Path & Op Fusion | Fuzja operacji tensorowych, eliminacja alokacji tymczasowych | ✅ Complete | [Faza 2: Tensor Path](phases/phase2_tensor_path/README.md) |
| **Faza 3** | Modular Architecture | Rejestr warstw, konfiguracja YAML/JSON, zerowy stan globalny | ✅ Complete | [Faza 3: Modular Arch](phases/phase3_modular_arch/README.md) |
| **Faza 4** | Unified Trainer & Callbacks | Centralny `Trainer`, 9 hooków cyklu życia `CallbackList`, AMP | ✅ Complete | [Faza 4: Training Loop](phases/phase4_training_loop/README.md) |
| **Faza 5** | Distributed Parallelization | `DistributedTrainer`, PyTorch DDP, multi-GPU scaling | ✅ Complete | [Faza 5: Parallelization](phases/phase5_parallelization/README.md) |
| **Faza 6** | Evaluation & Drift Detection | Z-score detekcja dryfu parametrów wagowych, deterministyczna ewaluacja | ✅ Complete | [Faza 6: Evaluation](phases/phase6_evaluation/README.md) |
| **Faza 7** | Deep Cognition | Silnik termiczny PINN, rezonans Diamond Yant, neurochemia C.R.A. | ✅ Complete | [Faza 7: Deep Cognition](phases/phase7_deep_cognition/README.md) |
| **Faza 8** | System Hardening & Defense | Tarcza immunologiczna Wolf Teeth, ADR 0001, 25 Praw Nethical | ✅ Complete | [Faza 8: Hardening & Security](phases/phase8_hardening_security/README.md) |
| **Faza 9** | Hyper-Synthesis v4.0 | Matryca 625 węzłów, solvery GR (OTW), model klimatu EBM, KEGG | ✅ Complete | [Faza 9: Hyper-Synthesis](phases/phase9_hyper_synthesis/README.md) |
| **Faza V10**| SPARKLE Desktop Shell | Historyczna faza Rust/Tauri; aktualny kontrakt offline/online i migracji jest prowadzony osobno | 🧭 Remediacja aktywna | [Faza V10: SPARKLE Shell](phases/v10_standalone_shell/README.md) |

---

## 🧠 Moduł 3: Układ Nerwowy, Kognicja i Neurochemia

Biologiczne mechanizmy adaptacyjne, cykle dobowe, neuroprzekaźniki i pamięć:

- **[AliveLoopNode Class Specification](alive_loop_node_documentation.md)** — Pełna specyfikacja żywego węzła sieci: stany fazowe (`active`, `sleep`, `inspired`), pamięć wielopoziomowa, regulacja lęku i spokoju.
- **[Podwójny Wirnik Kognitywny (Dual Rotor)](../adaptiveneuralnetwork/cognitive_tools/quantum_dual_rotor.py)** — Architektura pętli w pętli z falownikiem fazy i dławikami przeciwprzepięciowymi (AC, Motor, Compensation Chokes).
- **[Cognitive & Architectural Audit](cognitive_and_architectural_audit_results.md)** — Formalne wyniki audytu spójności kognitywnej i odporności na szum.
- **[Enhanced Trust Network](enhanced_trust_network_documentation.md)** — Odporność na manipulację społeczną i algorytm wyliczania zaufania węzłów.
- **[Spatial Dimensions Guide](SPATIAL_DIMENSIONS_GUIDE.md)** — Wielowymiarowa reprezentacja przestrzeni stanów i akustyka fal modalnych (figury Chladniego).
- **[Time Mitigation Architecture](TIME_MITIGATION.md)** — Asynchroniczne skalowanie czasu i kompensacja opóźnień przetwarzania.
- **[Dziennik Udanych Eksperymentów](successful_experiments.md)** — Udokumentowane odkrycia: kwantowa koherencja Orch OR w mikrotubulach, stabilizacja driftu IBM PCM przez Diamond Yant.
- **[Instrukcja Wybudzania z Hibernacji](RECOVERY_README.md)** — Procedura bezpiecznego wybudzania Błyskawicy z punktu kontrolnego (`checkpoints/blyskawica_hibernation.pt`).

---

## 🔬 Moduł 4: Fizyka Numeryczna, Cybernetyka i Solvery Środowiskowe

Ścisłe reguły fizyczne (Yang) zapobiegające halucynacjom modelu:

- **Fizyczna Sieć Termiczna (PINN)**: Równanie przewodnictwa cieplnego Fouriera włączone bezpośrednio w propagację wsteczną (`pinn_thermal_engine.py`).
- **Relatywistyczny Solver Grawitacji (GR)**: Numeryczne całkowanie równań geodezyjnych w czasoprzestrzeniach Schwarzschilda i Kerra (`astrophysics_climate.py`).
- **Cybernetyczny Model Klimatyczny (EBM)**: Nieliniowy stochastyczny model bilansu energii ze sprzężeniami albedo-lód i metan (`astrophysics_climate.py`).
- **Biochemiczne Szlaki Metaboliczne**: Lokalna baza KEGG (`data/kegg_metabolic_pathways.json`) do analizy bilansu przepływów (FBA) bez połączenia z siecią.
- **Kompilator Neuromorficzny Lava**: Wirtualny most sterownika Loihi 2 z pełną emulacją sprzętową (`lava_compiler.py`).

---

## 🤖 Moduł 5: Trening, Potoki Danych i Narzędzia CLI

Jednolite środowisko treningowe i konfiguracja hiperparametrów:

- **[Unified Training Guide](training/TRAINING_GUIDE.md)** — Kompleksowy podręcznik konfiguracji treningów we wszystkich domenach zbiorów.
- **[Script Consolidation Guide](SCRIPT_CONSOLIDATION.md)** — Zunifikowane interfejsy wiersza poleceń (`train.py`, `eval.py`).
- **[Bitext Baseline Training](training/bitext_training.md)** — Potok szybkiej klasyfikacji tekstu i NLP.
- **[Callback Architecture](CALLBACK_ARCHITECTURE.md)** — Architektura 9 punktów zaczepienia (lifecycle hooks) dla pętli treningowej.
- **[Podsumowanie Przebiegów Treningowych](summaries/TRAINING_RUN_SUMMARY.md)** — Wzorcowe metryki i konfiguracje uruchomieniowe.

---

## 🧪 Moduł 6: Jakość, Testy, Profilowanie i CI/CD

Standardy inżynierii oprogramowania i automatyczna weryfikacja:

- **[Testing Guide](testing/TESTING_GUIDE.md)** — Przewodnik po zestawach testów jednostkowych, integracyjnych, kognitywnych i odpornościowych.
- **[Smoke Tests Guide](technical/SMOKE_TESTS.md)** — Szybka weryfikacja poprawności potoków w CI/CD i lokalnie.
- **[Przykłady Testów Dymnych](technical/SMOKE_TESTS_EXAMPLES.md)** — Konkretne komendy uruchomieniowe i wzorce wyjścia.
- **[Walidacja Testów Dymnych](technical/SMOKE_TEST_VALIDATION.md)** — Kryteria diagnostyczne i weryfikacja kodów wyjścia.
- **[Przewodnik Profilowania Wydajności](performance.md)** — Metodologia profilowania przepustowości CPU/GPU i alokacji pamięci.

---

## 🛡️ Moduł 7: Etyka Cyfrowa, Bezpieczeństwo i Immunitet

Architektura bezpieczeństwa operacyjnego, suwerenności danych i nadrzędnego nadzoru etycznego:

- **[Kompleksowa Etyka AI (Ethics Framework)](ethics/ethicsframework.md)** — 25 Fundamentalnych Praw AI i procedury audytowe.
- **[Rozszerzenie Nethical: Prawa Fundamentalne](../extensions/nethical-recon/docs/FUNDAMENTAL_LAWS.md)** — Formalne dowody matematyczne i bramki walidacyjne Z3.
- **[ADR 0001: Single Shell Decision](adr/0001-single-shell-decision.md)** — Decyzja architektoniczna ustanawiająca Rust Tauri v2 jedyną kanoniczną powłoką desktopową.
- **[Polityka Zarządzania Danymi (Data Governance)](DATA_GOVERNANCE.md)** — Suwerenność offline i lokalna retencja wrażliwych danych.
- **[Kontrakt modelu danych i retencji SPARKLE](technical/DATA_MODEL_RETENTION_CONTRACT.md)** — Aktualna klasyfikacja magazynów runtime, granice ochrony i kryteria PRIV-01.
- **[Podsumowanie Bezpieczeństwa SQL](summaries/SQL_SECURITY_SUMMARY.md)** — Parametryzacja zapytań i ochrona baz lokalnych.
- **[SEC-02: Inwentaryzacja danych śledzonych przez Git](audit/SEC-02_TRACKED_DATA_INVENTORY.md)** — Rejestr artefaktów wymagających decyzji o wycofaniu, rotacji lub anonimizacji.

---

## 🖥️ Moduł 8: Powłoka Desktopowa Lightning

Lokalna suwerenność kognitywna w nowoczesnej powłoce desktopowej:

- **[Kontrakt samodzielnego runtime SPARKLE](technical/SPARKLE_RUNTIME_CONTRACT.md)** — Aktywna granica Rust/Python, tryby offline/online oraz kolejność migracji na Windows 11, Linux i macOS.
- **[CUDA 13.4 coherent GPU-memory preflight](technical/CUDA_13_4_COHERENT_MEMORY.md)** — Zakres zmiany r615, preflight węzła Linux oraz walidacja po aktualizacji sterownika.
- **[Zestaw Walidacji Modelu i Bramki Retencji EWC](../tests/test_golden_dataset_validation.py)** — 4-filarowa walidacja AI: Golden Dataset (F1/MSE), retencja wiedzy EWC, Data Slicing (SNR/Edge Cases) oraz kalibracja OOD.
- **[Kontrakt ciągłości kognitywnej](technical/COGNITIVE_CONTINUITY_CONTRACT.md)** — Ochrona charakteru działania Błyskawicy: referencje Python dla neurochemii, C.R.A. i PINN oraz bramki przed ich migracją do Rust.
- **[V11.3: Asynchroniczny Sen Kognitywny i EWC](technical/V11_3_ASYNC_EWC_SLEEP.md)** — Natywny moduł automatycznej konsolidacji wektorów zaskoczenia w Rust (`ewc_sleep.rs`), model zagrożeń fail-closed i pieczęć integralności wag.
- **[V11.4: Formalna Bramka Etyczna 25 Praw](technical/V11_4_NETHICAL_FORMAL_GATEWAY.md)** — Deterministyczna bramka aksjomatów 25 Praw Nethical w czystym Ruście (`nethical_gateway.rs`) z dowodami SHA-256 i wymuszeniem uprawnień w IPC.
- **[Przewodnik SPARKLE Desktop V10](phases/v10_standalone_shell/README.md)** — Architektura Rust Candle + Tauri v2.
- **[Skrypt Uruchomieniowy Desktopu](../Uruchom_Lightning.bat)** — Jednoklikowe uruchomienie środowiska offline Lightning w systemie Windows.
- **[Weryfikacja Narzędzi Środowiskowych](../setup_environment.ps1)** — Skrypt PowerShell sprawdzający kompilatory Python, Rust/Cargo, Node.js oraz wagi modeli.
- **[Pobieranie Modelu Qwen 2.5 Coder GGUF](../scripts/download_qwen_model.py)** — Narzędzie przygotowania lokalnego modelu językowego offline.

---

## 🎥 Moduł 9: Multimedia i Strumieniowanie Wideo

Przetwarzanie strumieniowe obrazu i modeli wideo w architekturze adaptacyjnej:

- **[Video Streaming Guide](VIDEO_STREAMING_GUIDE.md)** — Architektura buforowania klatek, ekstrakcji cech 3D i kompresji strumieni.
- **[Funkcjonalności Wideo (Video Features)](VIDEO_FEATURES.md)** — Integracja modeli Conv3D, ConvLSTM i Video Transformer z układem kognitywnym.

---

## 🗺️ Moduł 10: Plan Remediacji, Strategia i Roadmapy Historyczne

Plany rozwoju, ewolucja architektoniczna i cele strategiczne:

- **[Zaakceptowany plan rozwoju i remediacji (2026-10)](planning/2026-10-development-plan.md)** — Bieżący werdykt jakościowy, priorytety P0–P2, kryteria wydania i rejestr decyzji. Ten dokument ma pierwszeństwo przed historycznymi roadmapami.
- **[Plan ukończenia i audyt migracji Rust (2026-11-01)](planning/2026-11-01-finish-and-rust-audit-plan.md)** — Bieżący plan wykonawczy, audyt bezpieczeństwa i jakości kodu, rejestr dowodów testowych, status P0/P1 oraz otwarte bramki wydania.
- **[Audyt Statusu P2–P5 i Zadań Otwartych (2026-11-09)](planning/2026-11-09-p2-to-p5-status-and-roadmap-audit.md)** — Szczegółowe zestawienie stanu realizacji kroków 2–5, priorytetu P2, kamieni milowych migracji oraz bramek przed V11.
- **[Roadmap V11 Next-Gen](roadmaps/ROADMAP_V11_NEXTGEN.md)** — Historyczny kierunek funkcji WebGPU, BCI, EWC i Z3; nie jest aktywny przed zamknięciem P0 i P1 w planie remediacji.
- **[Raport ze Statusu Mapy Drogowej (Aktualizacja V10)](roadmaps/roadmapstatus.md)** — Potwierdzony audyt realizacji wszystkich celów historycznych.
- **[Plan Rozwoju Hybrydowego Rdzenia V9](roadmaps/roadmap_V9.md)** — Zrealizowany plan uniezależnienia od API zewnętrznych i integracji solverów fizycznych.
- **[Skonsolidowany Backlog i Zadania Zaległe](planning/backlog_i_zadania_zalegle.md)** — Zestawienie zrealizowanych zadań i braku zaległości w rdzeniu V10.
- **[Strategia Świadomości Maszynowej](roadmaps/roadmap_conscious.md)** — Filozoficzny i psychologiczny trajektor rozwoju podmiotowości AI.
- **[Plan Ekspansji Hybrydowej](roadmaps/Plan_ekspansji_hybrydowej.md)** — Dystrybucja brzegowa i ko-adaptacja modeli offline/online.

---

## 🔗 Dodatkowe Zasoby i Indeksy

- **[Techniczny Indeks Dokumentacji](technical/DOCUMENTATION_INDEX.md)** — Szczegółowy wykaz alfabetyczny i wg ról w zespole.
- **[Changelog Projektu](../CHANGELOG.md)** — Pełna historia wydań, napraw i wdrożeń architektonicznych.
- **[Główny Przewodnik Szybkiego Startu](../QUICKSTART.md)** — Pierwsze kroki w 5 minut.
