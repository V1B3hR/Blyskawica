@echo off
title Lightning V11 — Standalone Offline AI
echo ========================================================
echo   ⚡ LIGHTNING V11 — STANDALONE OFFLINE AI ^& IDE ⚡
echo ========================================================
cd /d "%~dp0"

:: 1. Priorytet: Dedykowany folder Standalone
if exist "..\Lightning standalone\sparkle_app.exe" (
    echo [Wykryto natywny silnik w Lightning standalone] Uruchamianie...
    start "" "..\Lightning standalone\sparkle_app.exe"
    goto :done
)
if exist "..\Błyskawica standalone\sparkle_app.exe" (
    echo [Wykryto natywny silnik w Błyskawica standalone] Uruchamianie...
    start "" "..\Błyskawica standalone\sparkle_app.exe"
    goto :done
)
if exist "C:\Projekty\Błyskawica standalone\sparkle_app.exe" (
    echo [Wykryto natywny silnik w Błyskawica standalone] Uruchamianie...
    start "" "C:\Projekty\Błyskawica standalone\sparkle_app.exe"
    goto :done
)

:: 2. Lokalna wersja release (repo)
if exist target\release\sparkle_app.exe (
    echo [Wykryto lokalny silnik Release] Uruchamianie Standalone Lightning...
    start "" target\release\sparkle_app.exe
    goto :done
)

if exist sparkle_app\src-tauri\target\release\sparkle_app.exe (
    echo [Wykryto natywny silnik Release] Uruchamianie Standalone Lightning...
    start "" sparkle_app\src-tauri\target\release\sparkle_app.exe
    goto :done
)

:: 3. Tryb deweloperski (jeśli brak binarki release)
echo [Brak wersji release] Uruchamianie deweloperskiej powłoki Tauri...
cd sparkle_app
start "" cmd /c "npm run tauri dev"
cd ..

:done
echo Gotowe! Lightning działa w natywnym oknie aplikacji.
