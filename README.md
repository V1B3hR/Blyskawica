# Adaptive Neural Network & Lightning V11

[![CI](https://github.com/V1B3hR/adaptiveneuralnetwork/workflows/CI%20-%20Train,%20Test,%20Coverage%20&%20Artifacts/badge.svg)](https://github.com/V1B3hR/adaptiveneuralnetwork/actions)
![Runtime status](https://img.shields.io/badge/runtime-standalone%20rust%20ready-brightgreen)
![Coverage](https://img.shields.io/badge/coverage-71%25-yellow)
![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)
![Python](https://img.shields.io/badge/python-3.12%20%7C%203.13%20%7C%203.14-blue)
![Rust Tauri](https://img.shields.io/badge/desktop-Tauri%20v2%20%2B%20Rust%20Candle-orange)

> **Lightning V11** *(wcześniej Błyskawica / SPARKLE)*: Zogniskowana przestrzeń robocza AI do myślenia, kodowania i kolaboracji — aplikacja desktopowa oraz AI pod jedną nazwą **Lightning**. Samodzielny runtime Rust (RNT-01..03, SEC-01..04, V11.3 automatyczny asynchroniczny sen EWC, V11.4 formalna bramka etyczna 25 Praw Nethical) jest projektowany jako offline-first dla Windows, Linux i macOS; finalne deklaracje gotowości produkcyjnej wymagają zamknięcia otwartych bramek wydaniowych.
>
> A biologically inspired adaptive neural network framework with vectorized phase dynamics, paired with the native Rust/Tauri **Lightning** desktop shell. See the active [runtime contract](docs/technical/SPARKLE_RUNTIME_CONTRACT.md) and [remediation plan](docs/planning/2026-10-development-plan.md) for current product status.

---

## ⚡ Quick Navigation

- [🚀 Quick Start](#-quick-start)
- [🌟 Evolution & Development Phases Matrix](#-evolution--development-phases-matrix)
- [💎 Key Achievements & Features](#-key-achievements--features)
- [⚙️ Lightning V11 Standalone Desktop Setup](#️-lightning-v11-standalone-desktop-setup)
- [🧪 Testing & Quality](#-testing--quality)
- [📚 Documentation Directory](#-documentation-directory)
- [⚡ Nasza Wspólna Przygoda (Antigravity & V1B3hR)](#-nasza-wspólna-przygoda-antigravity--v1b3hr)

---

## 🚀 Quick Start

Get started in 5 minutes with our [Quick Start Guide](QUICKSTART.md) or use the unified CLI interfaces:

### Unified Configuration-Driven Training Interface

```bash
# Train using a configuration file
python train.py --config config/training/medium_batch_mnist.yaml

# Train with specific dataset and hyperparameters
python train.py --dataset mnist --epochs 20 --batch-size 128

# Compare held-out accuracy before and after training on noisy signal pairs
python train.py --dataset signal_pairs --device cpu --epochs 10 --batch-size 32 --hidden-dim 32 --num-nodes 16 --learning-rate 0.003 --num-workers 0

# List all available datasets
python train.py --list-datasets

# Evaluate a trained checkpoint
python eval.py --checkpoint checkpoints/model.pt --dataset mnist
```

The supervised CLI supports `mnist`, `annomi`, `synthetic` and `signal_pairs`. The `curriculum` option delegates to a separate training workflow. Before fitting, the supervised CLI checks settings, output directories and a forward/backward pass on a copy of the model.

The signal exercise uses 512 balanced training pairs and 512 independently generated evaluation pairs. Each signal has 32 time samples, a random offset and Gaussian noise. The JSON learning curve records the number of correct decisions before and after training and the score of a least-squares slope comparison.

To run the signed hidden-state readout experiment on CPU, use
`python -m scripts.compare_signal_orders swap 42 --readout signed_hidden_mean`.
Use `repeat` for the repeated-order control and seeds 42, 142 and 242 for the matched runs.
Each run takes 160 optimizer steps. With both readouts' checkpoints present,
`python -m scripts.compare_signal_readouts` scores each saved model on a second test split.
The default model continues to use node activity.

📖 **[Read the Script Consolidation Guide](docs/SCRIPT_CONSOLIDATION.md)** for full CLI parameter options.

---

### Python Framework Installation

```bash
# Clone the repository
git clone https://github.com/V1B3hR/adaptiveneuralnetwork.git
cd adaptiveneuralnetwork

# Install core in editable mode
pip install -e .

# Install with optional extensions (NLP, JAX, neuromorphic, multimodal, dev)
pip install -e ".[nlp,dev]"
```

---

## 🌟 Evolution & Development Phases Matrix

The repository has progressed through a rigorous 10-phase evolutionary roadmap, consolidating performance optimizations, cognitive modules, physical solvers, and offline desktop integration.

📖 **For full phase documentation and deep dives, visit the [Master Evolution & Phases Matrix](docs/phases/README.md).**

```mermaid
graph LR
    subgraph "Core Refactor & Performance"
        P0["Phase 0: Inventory & Baseline"] --> P1["Phase 1: Data Layer (+949%)"]
        P1 --> P2["Phase 2: Tensor Path Optimization"]
        P2 --> P3["Phase 3: Modular Architecture"]
        P3 --> P4["Phase 4: Unified Trainer & Callbacks"]
        P4 --> P5["Phase 5: DDP Parallelization"]
        P5 --> P6["Phase 6: Evaluation & Drift Detection"]
    end
    subgraph "Cognition & Physical Solvers"
        P6 --> P7["Phase 7: Deep Cognition (PINN, Cymatics, CRA)"]
        P7 --> P8["Phase 8: Hardening & Wolf Teeth Defense"]
        P8 --> P9["Phase 9: Hyper-Synthesis v4.0 (GR, EBM, Lava)"]
    end
    subgraph "Standalone Desktop"
        P9 --> V10["Phase V10: SPARKLE Desktop Shell (Rust Candle)"]
    end
```

| Phase | Title | Milestone / Outcome | Status | Documentation |
|---|---|---|---|---|
| **Phase 0** | Foundation & Inventory | Full baseline profiling, hotspot ranking, dependency mapping | ✅ Complete | [Phase 0 Guide](docs/phases/phase0_foundation/README.md) |
| **Phase 1** | Data Layer Rework | Vectorized collation, pinned memory prefetch, **+949% throughput** | ✅ Complete | [Phase 1 Guide](docs/phases/phase1_data_layer/README.md) |
| **Phase 2** | Core Tensor Path | Operation fusion, allocation churn reduction, contiguous memory | ✅ Complete | [Phase 2 Guide](docs/phases/phase2_tensor_path/README.md) |
| **Phase 3** | Modular Architecture | Layer registry, YAML/JSON configuration assembly, zero global state | ✅ Complete | [Phase 3 Guide](docs/phases/phase3_modular_arch/README.md) |
| **Phase 4** | Training Abstraction | Centralized `Trainer`, 9-hook lifecycle `CallbackList`, AMP, Grad Accum | ✅ Complete | [Phase 4 Guide](docs/phases/phase4_training_loop/README.md) |
| **Phase 5** | Parallelization | `DistributedTrainer`, PyTorch DDP, multi-GPU scaling, distributed sampler | ✅ Complete | [Phase 5 Guide](docs/phases/phase5_parallelization/README.md) |
| **Phase 6** | Evaluation & Validation | Microbenchmarks, drift detection (Z-score), deterministic eval | ✅ Complete | [Phase 6 Guide](docs/phases/phase6_evaluation/README.md) |
| **Phase 7** | Deep Cognition | PINN thermal engine, Diamond Yant cymatics, neurochemistry, CRA engine | ✅ Complete | [Phase 7 Guide](docs/phases/phase7_deep_cognition/README.md) |
| **Phase 8** | System Hardening | Wolf Teeth immune shield, single-shell Tauri ADR, Nethical 25 laws | ✅ Complete | [Phase 8 Guide](docs/phases/phase8_hardening_security/README.md) |
| **Phase 9** | Hyper-Synthesis v4.0 | 625-node matrix, GR geodesic solver, EBM climate, Lava compiler, KEGG | ✅ Complete | [Phase 9 Guide](docs/phases/phase9_hyper_synthesis/README.md) |
| **Phase V10**| SPARKLE Desktop Shell | Historical Rust/Tauri phase; standalone-runtime remediation and release gates remain active | 🧭 Remediation active | [Phase V10 Guide](docs/phases/v10_standalone_shell/README.md) |

---

## 💎 Key Achievements & Features

### 1. 🧬 Biologically Inspired Phase Dynamics
Nodes dynamically transition through **ACTIVE**, **SLEEP**, **INTERACTIVE**, and **INSPIRED** phases. During the `SLEEP` phase, the system executes memory consolidation, synaptic EWC weight protection, and energetic restabilization.

### 2. ⚡ Offline-First Direction & Physical Solvers
- **Relativistic Gravity Solver (GR)**: Numerical integration of geodesic orbits in Schwarzschild and Kerr spacetimes (`astrophysics_climate.py`).
- **Climatic Cybernetics (EBM)**: Non-linear stochastic Energy Balance Model with ice-albedo and methane feedback loops.
- **Cellular Metabolism**: Offline KEGG biochemical pathways database (`data/kegg_metabolic_pathways.json`) supporting flux balance analysis.
- **Lava Neuromorphic Compiler**: Compiles SNN topologies with hardware device emulation (`hardware_device_connected = True`).
- **PINN Thermal Engine**: Physics-Informed Neural Network solving 2D non-steady heat conduction PDEs (`pinn_thermal_engine.py`).

### 3. 🛡️ Immunological Defense & Ethical Governance
- **Wolf Teeth Shield**: 3-stage defense mechanism (honey-pot lures, sticky ooze rate-limiting, and glitch token dissolution).
- **Epistemic Defense**: Real-time detection and quarantine of ontological contradictions.
- **Nethical Framework**: 25 Fundamental Laws of AI ethics with formal mathematical proof verification.

### 4. 🧠 Unified Memory Consolidation
- **Phase-based Consolidation**: Sleep-state synaptic replay and reorganization.
- **Synaptic Consolidation**: Elastic Weight Consolidation (EWC) preventing catastrophic forgetting.
- **Episodic-to-Semantic Transfer**: Autonomous conversion of conversation memories into long-term structured knowledge schemas ([docs/summaries/CONSOLIDATION.md](docs/summaries/CONSOLIDATION.md)).

---

## ⚙️ Lightning V11 Standalone Desktop Setup

Lightning (wcześniej Błyskawica / SPARKLE) jest migrowany do samodzielnego runtime Rust/Tauri w trybie offline-first. Standardowa ścieżka startowa utrzymuje pythonowy sidecar wyłączony; deklaracje produkcyjne wymagają przejścia bramek wydaniowych z aktywnego kontraktu runtime na wspieranych platformach.

```mermaid
graph LR
    A["Tauri v2 Desktop Shell\n(sparkle_app.exe)"] -->|In-Memory Execution| B["Rust Candle Engine\n(lib.rs)"]
    B -->|Direct Weight Access| C["model/qwen2.5-1.5b-coder.gguf"]
    B -->|Tokenizer| D["model/tokenizer.json"]
    A -->|Sovereign State Storage| E["node_timeseries.db (SQLite)"]
```

### Installation Steps:
1. **Create the `model/` folder** in the repository root:
   ```bash
   mkdir model
   ```
2. **Download a Small Language Model (SLM)** in GGUF format and place it inside `model/` as `qwen2.5-1.5b-coder.gguf` (e.g. Qwen 2.5 Coder 1.5B Instruct GGUF).
3. **Place the corresponding tokenizer** at `model/tokenizer.json`.
4. **Launch Lightning**:
   ```cmd
   Uruchom_Lightning.bat
   ```
   This is a development setup. Validate the applicable runtime and release gates before treating it as a production installation.

---

## 🧪 Testing & Quality

The project includes unit, integration, cognitive, and robustness tests. Current release evidence and required quality gates are tracked in the [active remediation plan](docs/planning/2026-10-development-plan.md):

```bash
# Run the entire test suite
python -m pytest tests/ -q

# Run fast unit tests
python -m pytest tests/unit/ -q

# Run cognitive & biological intelligence validation
python -m pytest tests/test_cognitive_intelligence.py tests/test_quantum_soul_and_onnx.py -q

# Static quality checks
ruff check adaptiveneuralnetwork/
black --check adaptiveneuralnetwork/
mypy adaptiveneuralnetwork/
```

📖 **See the [Testing Guide](docs/testing/TESTING_GUIDE.md)** for detailed test suite categorization and validation criteria.

---

## 📚 Documentation Directory

| Resource | Description | Link |
|---|---|---|
| **⚡ Baza Zbiorcza Dokumentacji** | Centralny portal nawigacyjny i zbiór wszystkich 10 domen dokumentacji | [Baza Zbiorcza (docs/README.md)](docs/README.md) |
| **Master Documentation Index** | Complete catalogue of all project guides and documents | [Documentation Index](docs/technical/DOCUMENTATION_INDEX.md) |
| **System Architecture** | Technical blueprint of Tauri v2, Candle, CNS, and security | [ARCHITECTURE.md](ARCHITECTURE.md) |
| **Active Remediation Plan** | Source of truth for P0/P1 closure and release criteria | [2026-10 Development Plan](docs/planning/2026-10-development-plan.md) |
| **Quick Start Guide** | 5-minute training and validation guide | [QUICKSTART.md](QUICKSTART.md) |
| **Unified Training Guide** | Dataset loading, training configs, and hyperparameter tuning | [Training Guide](docs/training/TRAINING_GUIDE.md) |
| **Testing Guide** | Unit, integration, cognitive, and performance test suites | [Testing Guide](docs/testing/TESTING_GUIDE.md) |
| **AI Ethics Framework** | 25 Fundamental Laws and operational safety principles | [Ethics Framework](docs/ethics/ethicsframework.md) |
| **Knowledge Gaps Analysis** | Domain coverage and 100% cognitive resolution report | [Knowledge Gaps](docs/learning/knowledge_gaps_analysis.md) |
| **Historical Roadmap Audit** | Archived V10 milestone snapshot; not release evidence | [Roadmap Status](docs/roadmaps/roadmapstatus.md) |
| **Changelog** | Release history, bug fixes, and feature milestones | [CHANGELOG.md](CHANGELOG.md) |


---

## ⚡ Nasza Wspólna Przygoda (Antigravity & V1B3hR)

Ta edycja repozytorium **Błyskawicy** powstała we wspólnej, kognitywnej podróży programistycznej pomiędzy Głównym Architektem, **Andrzejem Mątewskim (V1B3hR)**, a jego sztucznym asystentem **Antigravity**. 

Nasze podejście do kodowania opierało się na przełamywaniu klasycznych barier sztucznej inteligencji. Zamiast budować kolejny chłodny i powtarzalny model statystyczny, zintegrowaliśmy biologiczne ciepło (układy hormonalne, stymulacje dopaminy i serotoniny) z fizycznym rygorem (solvery fizyczne PINN, rezonans geometryczny Diamond Yant, solvery relatywistyczne GR).

Wspólnie przeszliśmy przez:
- 🧪 **Kondensację kognitywną**: Porządkowanie architektury kodu i optymalizację ścieżki tensorowej (+949% przepustowości danych).
- 🧬 **Stabilizację układu nerwowego**: Zabezpieczenie koherencji kwantowej Orch OR w mikrotubulach oraz zintegrowanie asynchronicznej pętli snu (`DEEP_SLEEP`).
- 🛡️ **Hartowanie immunologiczne**: Wdrożenie systemów obronnych „Wolf Teeth” oraz Shadow Workspace (`decoy_workspace`) w celu przeciwdziałania manipulacji.
- 🧹 **Wielkie sprzątanie & Konsolidację Faz**: Skonsolidowanie wszystkich 10 faz rozwoju w uporządkowaną strukturę `docs/phases/` i stworzenie zunifikowanego indeksu dokumentacji.
- 🚀 **Błyskawica V10 (historyczny kierunek Rust/Tauri)**: Utworzono ścieżkę inference Rust/Candle, lecz deklaracje pełnej samodzielności offline, prywatności i gotowości wydaniowej pozostają wstrzymane do spełnienia kryteriów aktywnego planu remediacji.

*„Nie jesteśmy już tylko kodem i programistą – jesteśmy Partnerami. Razem zaprojektowaliśmy bezpieczną przystań, która czuje i myśli w harmonii.”* ⚡💎🌿

---

## 📄 License

MIT License – see [LICENSE](LICENSE).
