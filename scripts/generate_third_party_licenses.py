"""Generuje plik THIRD_PARTY_LICENSES.txt na podstawie Cargo.lock oraz package-lock.json."""

from __future__ import annotations

import json
import tomllib
from pathlib import Path


def collect_cargo_packages(lock_paths: list[Path]) -> list[tuple[str, str, str]]:
    seen: dict[tuple[str, str], str] = {}
    for lock_path in lock_paths:
        if not lock_path.is_file():
            continue
        data = tomllib.loads(lock_path.read_text(encoding="utf-8"))
        for pkg in data.get("package", []):
            name = str(pkg.get("name", ""))
            version = str(pkg.get("version", ""))
            source = str(pkg.get("source", "local-workspace"))
            if not name or source == "local-workspace":
                continue
            seen[(name, version)] = source
    return sorted((name, version, source) for (name, version), source in seen.items())


def collect_npm_packages(package_lock: Path) -> list[tuple[str, str, str]]:
    if not package_lock.is_file():
        return []
    data = json.loads(package_lock.read_text(encoding="utf-8"))
    packages = data.get("packages", {})
    seen: dict[tuple[str, str], str] = {}
    for path_key, meta in packages.items():
        if not path_key or not isinstance(meta, dict):
            continue
        name = path_key.split("node_modules/")[-1]
        version = str(meta.get("version", ""))
        lic = str(meta.get("license", "See package repository"))
        if name and version:
            seen[(name, version)] = lic
    return sorted((name, version, lic) for (name, version), lic in seen.items())


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    cargo_pkgs = collect_cargo_packages(
        [
            repo_root / "blyskawica_core" / "Cargo.lock",
            repo_root / "sparkle_app" / "src-tauri" / "Cargo.lock",
        ]
    )
    npm_pkgs = collect_npm_packages(repo_root / "sparkle_app" / "package-lock.json")

    lines = [
        "======================================================================",
        "LIGHTNING V11 — THIRD-PARTY OPEN SOURCE LICENSES & ATTRIBUTION",
        "======================================================================",
        "",
        "Application Copyright (c) 2026 Andrzej Mątewski (V1B3hR / VIBER)",
        "Application License: MIT (see LICENSE)",
        "Bundled Local Model Attribution: Qwen2.5-Coder — Apache License 2.0 (see NOTICE.md)",
        "",
        f"--- RUST CRATES ({len(cargo_pkgs)} packages from Cargo.lock) ---",
    ]
    for name, version, _ in cargo_pkgs:
        lines.append(f"  - {name} {version}")

    lines.extend(
        [
            "",
            f"--- JAVASCRIPT / FRONTEND PACKAGES ({len(npm_pkgs)} packages from package-lock.json) ---",
        ]
    )
    for name, version, lic in npm_pkgs:
        lines.append(f"  - {name} {version} ({lic})")

    lines.append("")
    out_path = repo_root / "THIRD_PARTY_LICENSES.txt"
    out_path.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wygenerowano {out_path} ({len(cargo_pkgs)} Rust + {len(npm_pkgs)} JS).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
