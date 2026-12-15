"""Przygotowuje strukturę paczki MSIX dla Microsoft Store (64-bit) i opcjonalnie pakuje ją przez makeappx.exe."""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path


def find_makeappx() -> Path | None:
    found = shutil.which("makeappx.exe")
    if found:
        return Path(found)
    kits_root = Path(r"C:\Program Files (x86)\Windows Kits\10\bin")
    if kits_root.is_dir():
        candidates = sorted(kits_root.rglob("x64/makeappx.exe"), reverse=True)
        if candidates:
            return candidates[0]
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--include-model",
        action="store_true",
        help="Dołącz lokalny katalog model/ (GGUF + tokenizer.json) bezpośrednio do paczki MSIX.",
    )
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    stage_dir = repo_root / "dist" / "msix_stage"
    output_msix = repo_root / "dist" / "Lightning_11.0.0_x64.msix"
    app_exe = repo_root / "target" / "release" / "sparkle_app.exe"
    manifest_src = repo_root / "packaging" / "msix" / "AppxManifest.xml"
    icons_dir = repo_root / "sparkle_app" / "src-tauri" / "icons"

    if not app_exe.is_file():
        print(f"Brak pliku aplikacji: {app_exe}", file=sys.stderr)
        return 1

    if stage_dir.exists():
        shutil.rmtree(stage_dir)
    assets_dir = stage_dir / "Assets"
    assets_dir.mkdir(parents=True)

    shutil.copy2(manifest_src, stage_dir / "AppxManifest.xml")
    shutil.copy2(app_exe, stage_dir / "sparkle_app.exe")

    for doc_name in ("LICENSE", "NOTICE.md", "THIRD_PARTY_LICENSES.txt", "viber_core_bond.md"):
        src = repo_root / doc_name
        if src.is_file():
            shutil.copy2(src, stage_dir / doc_name)

    for icon_name in (
        "StoreLogo.png",
        "Square44x44Logo.png",
        "Square71x71Logo.png",
        "Square150x150Logo.png",
        "Wide310x150Logo.png",
        "Square310x310Logo.png",
    ):
        src = icons_dir / icon_name
        if src.is_file():
            shutil.copy2(src, assets_dir / icon_name)

    if args.include_model:
        model_src = repo_root / "model"
        model_dst = stage_dir / "model"
        model_dst.mkdir(exist_ok=True)
        for item in model_src.iterdir():
            if item.is_file() and item.name in (
                "tokenizer.json",
                "qwen2.5-coder-7b-instruct-q4_k_m.gguf",
                "qwen2.5-coder-7b-instruct-q4_k_m.gguf.sha256",
            ):
                shutil.copy2(item, model_dst / item.name)

    makeappx = find_makeappx()
    if makeappx is None:
        print(f"Przygotowano katalog MSIX: {stage_dir}")
        print("Nie znaleziono makeappx.exe (Windows 10/11 SDK). Po instalacji Windows SDK uruchom ponownie, aby zbudować .msix.")
        return 0

    cmd = [str(makeappx), "pack", "/o", "/d", str(stage_dir), "/p", str(output_msix)]
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        return result.returncode

    print(f"Zbudowano paczkę MSIX dla Microsoft Store: {output_msix}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
