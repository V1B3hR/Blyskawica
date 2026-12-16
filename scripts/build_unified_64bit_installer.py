"""Buduje 64-bitowy pakiet instalacyjny Lightning V11: setup_lightning.exe + lightning_data.pak."""

from __future__ import annotations

import hashlib
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

FOOTER_MAGIC = b"LIGHTNING64INST!"
CHUNK_SIZE = 4 * 1024 * 1024


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        while chunk := source.read(CHUNK_SIZE):
            digest.update(chunk)
    return digest.hexdigest()


def compile_stub(stub_src: Path, stub_exe: Path, expected_pak_sha256: str) -> None:
    env = dict(os.environ, LIGHTNING_DATA_PAK_SHA256=expected_pak_sha256)
    cmd = [
        "rustc",
        "--edition",
        "2021",
        "-O",
        "-C",
        "linker=rust-lld.exe",
        "-C",
        "target-feature=+crt-static",
        "-C",
        r"link-arg=/LIBPATH:C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\um\x64",
        "-C",
        r"link-arg=/LIBPATH:C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\ucrt\x64",
        "-C",
        r"link-arg=/LIBPATH:C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\lib\x64",
        "-C",
        r"link-arg=/LIBPATH:C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\lib\onecore\x64",
        str(stub_src),
        "-o",
        str(stub_exe),
    ]
    result = subprocess.run(
        cmd, capture_output=True, encoding="utf-8", errors="replace", env=env
    )
    if result.returncode != 0:
        raise RuntimeError(f"Kompilacja 64-bitowej powłoki instalatora nie powiodła się:\n{result.stderr}")


def write_pak(files: list[tuple[str, Path]], pak_path: Path) -> None:
    pak_path.parent.mkdir(parents=True, exist_ok=True)
    with pak_path.open("wb") as out:
        payload_offset = 0
        out.write(struct.pack("<I", len(files)))
        for rel_path, src_path in files:
            rel_bytes = rel_path.replace("\\", "/").encode("utf-8")
            size = src_path.stat().st_size
            out.write(struct.pack("<I", len(rel_bytes)))
            out.write(rel_bytes)
            out.write(struct.pack("<Q", size))
            with src_path.open("rb") as src:
                shutil.copyfileobj(src, out, length=CHUNK_SIZE)
        out.write(struct.pack("<Q", payload_offset))
        out.write(FOOTER_MAGIC)


def write_sha256_sidecar(path: Path) -> Path:
    sidecar = path.with_name(f"{path.name}.sha256")
    sidecar.write_text(f"{sha256_file(path)}  {path.name}\n", encoding="ascii")
    return sidecar


def verify_external_pak_roundtrip(stub_src: Path) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        sample_file = root / "sample.txt"
        sample_file.write_bytes(b"Lightning V11 64-bit external pak roundtrip OK\n")
        pkg_dir = root / "pkg"
        pkg_dir.mkdir()
        test_exe = pkg_dir / "setup_lightning.exe"
        pak_path = pkg_dir / "lightning_data.pak"
        write_pak([("model/sample.txt", sample_file)], pak_path)
        compile_stub(stub_src, test_exe, sha256_file(pak_path))

        extract_dir = root / "out"
        proc = subprocess.run(
            [str(test_exe), "--target", str(extract_dir), "--no-launch", "--no-shortcuts"],
            capture_output=True,
            encoding="utf-8",
            errors="replace",
        )
        if proc.returncode != 0:
            raise RuntimeError(f"Test rozpakowania instalatora nie powiódł się:\n{proc.stdout}\n{proc.stderr}")
        extracted = extract_dir / "model" / "sample.txt"
        if not extracted.is_file() or extracted.read_bytes() != sample_file.read_bytes():
            raise RuntimeError("Rozpakowany plik nie zgadza się z oryginałem.")

        pak_path.write_bytes(pak_path.read_bytes() + b"corruption")
        corrupt_dir = root / "corrupt-out"
        corrupt = subprocess.run(
            [str(test_exe), "--target", str(corrupt_dir), "--no-launch", "--no-shortcuts"],
            capture_output=True,
            encoding="utf-8",
            errors="replace",
        )
        if corrupt.returncode == 0:
            raise RuntimeError("Instalator zaakceptował zmieniony lightning_data.pak.")
        if corrupt_dir.exists():
            raise RuntimeError("Instalator rozpoczął ekstrakcję przed odrzuceniem zmian pakietu.")


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    stub_src = repo_root / "scripts" / "lightning_installer_stub.rs"
    stub_exe = repo_root / "target" / "release" / "lightning_installer_stub.exe"
    app_exe = repo_root / "target" / "release" / "sparkle_app.exe"
    model_dir = repo_root / "model"
    out_dir = repo_root / "dist" / "Lightning_Installer"
    out_exe = out_dir / "setup_lightning.exe"
    out_pak = out_dir / "lightning_data.pak"

    # Usuń poprzedni ponad-4GB pojedynczy plik .exe, aby uniknąć pomyłki
    legacy_oversized = repo_root / "dist" / "setup_lightning.exe"
    if legacy_oversized.is_file():
        legacy_oversized.unlink()

    if not app_exe.is_file():
        print(f"Brak pliku aplikacji: {app_exe}", file=sys.stderr)
        return 1

    print("[1/5] Weryfikacja bezpieczeństwa rozpakowywania (round-trip + corruption test)...")
    verify_external_pak_roundtrip(stub_src)
    print("  OK — setup_lightning.exe + lightning_data.pak przeszły test.")

    files: list[tuple[str, Path]] = [("sparkle_app.exe", app_exe)]
    for doc_name in ("viber_core_bond.md", "LICENSE", "NOTICE.md", "THIRD_PARTY_LICENSES.txt"):
        doc_file = repo_root / doc_name
        if doc_file.is_file():
            files.append((doc_name, doc_file))

    tokenizer = model_dir / "tokenizer.json"
    if tokenizer.is_file():
        files.append(("model/tokenizer.json", tokenizer))

    gguf_candidates = [
        model_dir / "qwen2.5-coder-7b-instruct-q4_k_m.gguf",
        model_dir / "qwen2.5-coder-3b-instruct-q4_k_m.gguf",
        model_dir / "qwen2.5-1.5b-coder.gguf",
    ]
    selected_gguf = next((p for p in gguf_candidates if p.is_file()), None)
    if selected_gguf is None:
        any_gguf = sorted(model_dir.glob("*.gguf"))
        selected_gguf = any_gguf[0] if any_gguf else None

    if selected_gguf is not None:
        files.append((f"model/{selected_gguf.name}", selected_gguf))
        sha_file = selected_gguf.with_suffix(".gguf.sha256")
        if sha_file.is_file():
            files.append((f"model/{sha_file.name}", sha_file))

    print(f"[2/5] Tworzenie pakietu w {out_dir}:")
    out_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as integrity_tmp:
        engine_dir = repo_root / "engine"
        if engine_dir.is_dir():
            for item in sorted(engine_dir.iterdir()):
                if not item.is_file():
                    continue
                files.append((f"engine/{item.name}", item))
                if item.name in ("llama-cli", "llama-cli.exe"):
                    sidecar = Path(integrity_tmp) / f"{item.name}.sha256"
                    sidecar.write_text(
                        f"{sha256_file(item)}  {item.name}\n", encoding="ascii"
                    )
                    files.append((f"engine/{sidecar.name}", sidecar))
        for rel, src in files:
            print(f"  + {rel} ({src.stat().st_size / (1024 * 1024):.2f} MB)")
        write_pak(files, out_pak)
    pak_sha256 = sha256_file(out_pak)
    write_sha256_sidecar(out_pak)

    print("[3/5] Kompilacja 64-bitowej powłoki z oczekiwanym skrótem pakietu...")
    compile_stub(stub_src, stub_exe, pak_sha256)
    shutil.copy2(stub_exe, out_exe)

    print("[4/5] Weryfikacja uruchomienia realnego setup_lightning.exe na Windows...")
    verify = subprocess.run(
        [str(out_exe), "--verify-only"],
        capture_output=True,
        encoding="utf-8",
        errors="replace",
    )
    if verify.returncode != 0:
        print(verify.stdout)
        print(verify.stderr, file=sys.stderr)
        return 1
    print(verify.stdout.strip())

    exe_kb = out_exe.stat().st_size / 1024
    pak_gb = out_pak.stat().st_size / (1024 * 1024 * 1024)
    print(f"\n[5/5] Gotowe! {out_exe.name} ({exe_kb:.1f} KB) + {out_pak.name} ({pak_gb:.2f} GiB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
