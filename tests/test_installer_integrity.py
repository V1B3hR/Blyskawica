import importlib.util
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]
SCRIPT_PATH = REPO_ROOT / "scripts" / "build_unified_64bit_installer.py"
SPEC = importlib.util.spec_from_file_location("build_unified_64bit_installer", SCRIPT_PATH)
assert SPEC is not None
assert SPEC.loader is not None
BUILD_INSTALLER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILD_INSTALLER)


@pytest.mark.skipif(sys.platform != "win32", reason="Windows installer binary required")
def test_installer_rejects_corrupt_external_pak() -> None:
    try:
        BUILD_INSTALLER.verify_external_pak_roundtrip(
            REPO_ROOT / "scripts" / "lightning_installer_stub.rs"
        )
    except OSError as error:
        if getattr(error, "winerror", None) == 4551:
            pytest.skip("Local Application Control policy blocks unsigned test executables")
        raise


def test_pak_sha256_sidecar_matches_package(tmp_path: Path) -> None:
    pak_path = tmp_path / "lightning_data.pak"
    pak_path.write_bytes(b"trusted package bytes")

    sidecar = BUILD_INSTALLER.write_sha256_sidecar(pak_path)

    digest, filename = sidecar.read_text(encoding="ascii").strip().split()
    assert digest == BUILD_INSTALLER.sha256_file(pak_path)
    assert filename == pak_path.name
