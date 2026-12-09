# 🌙 V11.3: Asynchroniczny Sen Kognitywny i Regularyzacja EWC (Rust Core)

> **Status:** Wdrożony pierwszy pionowy wycinek V11 (2026-11-25)  
> **Moduł główny:** `blyskawica_core/src/ewc_sleep.rs`  
> **Integracja runtime:** `blyskawica_core/src/state_manager.rs`, `sparkle_app/src-tauri/src/lib.rs`, `sparkle_app/src/main.js`  
> **Referencja ciągłości kognitywnej:** `adaptiveneuralnetwork/central_nervous_system/intelligence/consolidation.py`

---

## 1. Cel i Architektura

Moduł **V11.3** przenosi mechanizm nocnej konsolidacji pamięci (**Elastic Weight Consolidation — EWC**) z prototypu Python do natywnego rdzenia Rust, działającego w 100% offline bez zależności od PyTorch ani sidecara.

Podczas pracy dziennej (`QueryWithVector`) wykryte anomalie (`best_distance > surprise_threshold`) są automatycznie rejestrowane w ograniczonej kolejce `EwcSleepConsolidator` jako wektory zaskoczenia (`SurpriseRecord`). Podczas snu:

* **`StateCommand::DeepSleep`** konsoliduje pamięć wektorową HNSW w WAL, zwalnia uchwyty `Mmap` przez hibernację i aktualizuje wagi MLP (128 → 64 ReLU → 128, `16_576` parametrów `f32` w formacie `LocalInferenceEngine`).
* **`StateCommand::AsyncDeepSleep`** uruchamia konsolidację w tle przez `tokio::spawn` i `tokio::task::spawn_blocking`. Obie komendy zapisują wspólny plik `*.ewc.bin.checkpoint.v2`. Pierwsza konsolidacja zaczyna od istniejącego pliku bazowego i sprawdza jego manifest, jeśli jest obecny.

### Formuła matematyczna (EWC + profil neurochemiczny)

1. **Profil snu** (`SleepProfile::from_neurochemistry`):
   * `melatonin = clamp(1.0 - adenosine / 1.5, 0.1, 1.0)`
   * `adenosine_cleared = clamp(1.0 - adenosine, 0.0, 1.0)`
   * `consolidation_depth = melatonin * adenosine_cleared`
   * `plasticity_gate = 1.0 - serotonin * 0.5`
   * `pruning_threshold = 0.05 + gaba * 0.15`
2. **Gradient regularyzowany macierzą Fishera**:
   $$g_i^{\text{total}} = \frac{\partial \mathcal{L}_{\text{surprise}}}{\partial \theta_i} + \lambda \cdot F_i \cdot (\theta_i - \theta_i^*)$$
   gdzie $F_i$ jest akumulowaną diagonalną informacją Fishera (online EWC), a $\theta_i^*$ stanowi kotwicę historycznej wiedzy.
3. **Selektywny pruning GABA**: delikatne wygaszanie (`*= 0.9`) dotyczy wyłącznie niechronionych wag o niskim $F_i$; wagi chronione o wysokim $F_i$ nigdy nie podlegają pruningowi.

---

## 2. Model Zagrożeń i Kontrole Bezpieczeństwa (Fail-Closed)

Zadanie asynchroniczne pobiera własną partię i zwalnia blokadę kolejki na czas obliczeń. Nowe obserwacje zachowują swoje identyfikatory i znaczniki czasu. Po błędzie procedura ponownie łączy obie kolejki, stosując dotychczasowy limit i priorytet zaskoczenia. Pusty cykl nie zapisuje wag i nie ogłasza ukończonej konsolidacji. Hibernacja zachowuje czas ostatniej aktywności na potrzeby automatycznego snu.

Plik checkpoint zawiera bajty projekcji i manifest. Po synchronizacji pliku tymczasowego jedna zmiana nazwy publikuje całość. Wybudzenie eksperta, projekcja CPU w Tauri i kolejny cykl uczenia czytają ten sam zapis i sprawdzają jego pieczęć. Błędny checkpoint zatrzymuje odczyt. Przy pierwszym uruchomieniu po aktualizacji silnik korzysta z dotychczasowej migawki i jej manifestu, a przy ich braku z bazy. Następny zakończony sen zapisuje nowy format i zachowuje historyczne pliki.

Test procesu potomnego przerywa zapis po synchronizacji i przed zmianą nazwy. W tym przypadku poprzedni checkpoint pozostaje dostępny, a kolejny proces może opublikować nowe wagi. Przerwanie może pozostawić plik tymczasowy, który czytnik pomija. Zachowanie przy utracie zasilania wymaga osobnej weryfikacji. Dla każdej generacji runtime losuje 32-bajtowy klucz HMAC. Manifest zawiera jego opakowaną postać chronioną przez DPAPI na Windows lub lokalny sejf BLY1 na Unix. Przed publikacją runtime sprawdza odpakowanie i podpis. Same wagi pozostają jawne. Wersja v2 ma pierwszeństwo. Błąd jej weryfikacji zatrzymuje odczyt. Przy braku v2 można odczytać wcześniejszy checkpoint i opublikować v2 po kolejnym uczeniu. Starsze dane zachowują pierwotny poziom zaufania. Liczniki sesji, kotwica i macierz Fishera pozostają w pamięci.

Zgodnie z wymogiem planu `2026-10-development-plan.md` każdy moduł V11 posiada jawny model zagrożeń:

| Zagrożenie | Kontrola w `ewc_sleep.rs` / `lib.rs` |
|---|---|
| **Zatrucie numeryczne (NaN / Inf)** | Każda waga, wektor zaskoczenia i parametr neurochemiczny przechodzi walidację `is_finite()`. Wykrycie wartości niefinitywnej podczas kroku EWC uruchamia **atomowy rollback** do snapshotu sprzed kroku. |
| **Wyczerpanie pamięci (OOM / DoS kolejki)** | Sztywny limit `MAX_SURPRISE_QUEUE = 256` (zastępowanie najmniej istotnego elementu) oraz limit metadanych `MAX_METADATA_CHARS = 256`. |
| **Wybuch gradientów / destabilizacja wag** | Przycinanie normy L2 gradientu (`MAX_GRAD_NORM = 1.0`) oraz twardy sufit kroku adaptacji (`MAX_ADAPT_STRENGTH = 0.05`). |
| **Uszkodzenie lub manipulacja pliku wag** | Checkpoint przechowuje wagi i pieczęć SHA-256/HMAC-SHA256 w jednym pliku. Czytnik sprawdza pieczęć przed użyciem wag. |
| **Nieautoryzowane wywołanie z WebView** | Komenda IPC `trigger_async_deep_sleep` wymaga poziomu **L2 (Workspace)** (`require_permission_level(..., 2, ...)`). Komenda `get_ewc_sleep_status` zwraca wyłącznie metadane tylko do odczytu (bezpieczna na L1). |

---

## 3. Kryteria Akceptacji (Zweryfikowane Testami)

* Zgodność numeryczna `SleepProfile` z referencją Python (`sleep_profile_matches_python_neurochemistry_contract`).
* Zgodność binarna i inferencyjna z `LocalInferenceEngine` (Candle) (`mlp_weights_binary_roundtrip_matches_local_inference_engine`).
* Odrzucanie wektorów NaN/Inf oraz egzekwowanie limitu 256 wpisów (`surprise_registry_rejects_non_finite_and_enforces_dos_cap`).
* Spadek straty rekonstrukcji na wektorach zaskoczenia (`ewc_assimilates_surprise_vectors_and_reduces_loss`).
* Mierzalna ochrona chronionych wag przed katastrofalnym zapominaniem vs uczenie bez EWC (`ewc_protects_high_fisher_weights_against_catastrophic_forgetting`).
* Atomowa krystalizacja + odrzucenie 1-bitowej manipulacji (`sealed_weights_atomic_save_verify_and_tamper_rejection`).
* Nieblokujące wykonanie asynchroniczne w Tokio i integracja z `BlyskawicaEngine` (`async_sleep_consolidation_runs_non_blocking_on_tokio`, `async_deep_sleep_assimilates_anomalies_without_blocking`).
* Bramka uprawnień L2 w Tauri (`async_deep_sleep_trigger_requires_workspace_permission_and_dispatches`).
