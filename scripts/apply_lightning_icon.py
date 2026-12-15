"""Konwertuje główną ikonę Lightning na komplet plików PNG/ICO dla Tauri, instalatora i Microsoft Store (MSIX)."""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw

PNG_TARGETS: dict[str, tuple[int, int]] = {
    "32x32.png": (32, 32),
    "128x128.png": (128, 128),
    "128x128@2x.png": (256, 256),
    "icon.png": (512, 512),
    "StoreLogo.png": (50, 50),
    "Square30x30Logo.png": (30, 30),
    "Square44x44Logo.png": (44, 44),
    "Square71x71Logo.png": (71, 71),
    "Square89x89Logo.png": (89, 89),
    "Square107x107Logo.png": (107, 107),
    "Square142x142Logo.png": (142, 142),
    "Square150x150Logo.png": (150, 150),
    "Square284x284Logo.png": (284, 284),
    "Square310x310Logo.png": (310, 310),
}


def make_rounded_icon(source_path: Path, size: int = 512) -> Image.Image:
    img = Image.open(source_path).convert("RGBA")
    w, h = img.size
    # Wytnij centralny obszar emblematu (18% marginesu z każdej strony) dla maksymalnej wyrazistości w małych rozmiarach
    margin_x = int(w * 0.175)
    margin_y = int(h * 0.175)
    cropped = img.crop((margin_x, margin_y, w - margin_x, h - margin_y))
    resized = cropped.resize((size, size), Image.Resampling.LANCZOS)

    # Miękka zaokrąglona maska (styl Windows 11 / macOS squircle) z przezroczystym tłem poza emblematem
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    radius = int(size * 0.22)
    draw.rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    resized.putalpha(mask)
    return resized


def main() -> int:
    if len(sys.argv) < 2:
        print("Użycie: python scripts/apply_lightning_icon.py <sciezka_do_obrazu>", file=sys.stderr)
        return 1

    src = Path(sys.argv[1]).resolve(strict=True)
    repo_root = Path(__file__).resolve().parent.parent
    icons_dir = repo_root / "sparkle_app" / "src-tauri" / "icons"
    master_out = repo_root / "docs" / "assets" / "lightning_icon_master.png"
    master_out.parent.mkdir(parents=True, exist_ok=True)

    master = make_rounded_icon(src, size=512)
    master.save(master_out, format="PNG")

    for filename, dims in PNG_TARGETS.items():
        resized = master.resize(dims, Image.Resampling.LANCZOS)
        resized.save(icons_dir / filename, format="PNG")

    # Szeroki kafelek Windows / Microsoft Store (310x150) z wyśrodkowanym emblematem
    wide_tile = Image.new("RGBA", (310, 150), (11, 17, 32, 255))
    icon_for_wide = master.resize((126, 126), Image.Resampling.LANCZOS)
    wide_tile.alpha_composite(icon_for_wide, ((310 - 126) // 2, (150 - 126) // 2))
    wide_tile.save(icons_dir / "Wide310x150Logo.png", format="PNG")

    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    master.save(icons_dir / "icon.ico", format="ICO", sizes=ico_sizes)

    print(f"Zaktualizowano {len(PNG_TARGETS)} plików PNG + icon.ico w {icons_dir}")
    print(f"Zapisano master ikony: {master_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
