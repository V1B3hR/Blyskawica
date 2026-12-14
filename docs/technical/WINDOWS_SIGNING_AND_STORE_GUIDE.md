# Podpisywanie Windows, Microsoft Store (MSIX) i Licencje — Lightning V11

Ten przewodnik opisuje globalną dystrybucję **Lightning V11** (z UK / Europy na wszystkie kontynenty) przy najniższym koszcie oraz z pełną zgodnością licencyjną.

## 1. Licencje (globalne, 0 kosztów)

Każda dystrybucja Lightning powinna zawierać trzy pliki z katalogu głównego repozytorium:
- `LICENSE` — Twoja licencja **MIT** dla aplikacji Lightning (`Copyright (c) 2026 Andrzej Mątewski`).
- `NOTICE.md` — atrybucja dołączonego lokalnego modelu **Qwen 2.5 Coder** (**Apache License 2.0**) oraz zasady BYOK dla opcjonalnych Gości AI.
- `THIRD_PARTY_LICENSES.txt` — wygenerowany wykaz wszystkich bibliotek Open Source Rust i JavaScript (odświeżany przez `python scripts/generate_third_party_licenses.py`).

## 2. Microsoft Store (MSIX) — £0, blisko 200 krajów, zero SmartScreen

1. Zarejestruj bezpłatne konto deweloperskie indywidualne w Microsoft Partner Center: `https://storedeveloper.microsoft.com` (weryfikacja dokumentem tożsamości + selfie, dostępne w UK i na całym świecie).
2. W panelu Partner Center zarezerwuj nazwę aplikacji i skopiuj przypisane pole `Publisher` (`CN=...`) do pliku `packaging/msix/AppxManifest.xml`.
3. Zbuduj paczkę MSIX:
   ```powershell
   python scripts/build_msix_package.py
   # lub z wbudowanym lokalnym modelem 4,4 GB:
   python scripts/build_msix_package.py --include-model
   ```
4. Prześlij plik `dist/Lightning_11.0.0_x64.msix` w Partner Center. Microsoft **automatycznie podpisze paczkę własnym certyfikatem** — użytkownicy na Windows 10/11 instalują ją jednym kliknięciem bez ostrzeżeń SmartScreen.

## 3. Dystrybucja poza Sklepem (Certum Open Source / SimplySign)

Jeśli chcesz dodatkowo rozdawać `dist/Lightning_Installer/setup_lightning.exe` na GitHubie lub na pendrive:
1. Złóż wniosek o **Certum Open Source Code Signing (SimplySign w chmurze)** (~€49–€58/rok, globalne zaufanie Windows na wszystkich kontynentach).
2. Zainstaluj aplikację **SimplySign Desktop** na Windows i zaloguj się.
3. Podpisz aplikację i instalator poleceniem:
   ```powershell
   .\scripts\sign_windows_release.ps1 -CertSubject "Open Source Developer"
   ```
4. Do lokalnego przetestowania procesu podpisywania (bez zakupu certyfikatu) możesz użyć:
   ```powershell
   .\scripts\sign_windows_release.ps1 -SelfSignedTest
   ```
