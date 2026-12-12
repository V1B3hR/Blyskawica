"""Exercise the actual Windows Tauri window in a disposable smoke profile."""
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time

from playwright.sync_api import sync_playwright, expect


def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    evidence = Path("ui-evidence")
    evidence.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as temp, sync_playwright() as pw:
        root = Path(temp)
        (root / ".sparkle-ui-smoke").touch()
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        env = dict(os.environ, SPARKLE_UI_SMOKE_ROOT=temp,
                   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
        proc = subprocess.Popen([str(binary)], env=env)
        page = None
        observations = {}
        try:
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    raise RuntimeError(f"Window process exited: {proc.returncode}")
                try:
                    browser = pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}", timeout=2000)
                    break
                except Exception:
                    time.sleep(0.5)
            else:
                raise RuntimeError("WebView2 did not expose its test endpoint")
            context = browser.contexts[0]
            page = context.pages[0] if context.pages else context.wait_for_event("page")
            page.locator("#tab-btn-guests").click()
            page.locator("#btn-check-guest").click()
            guest = page.locator("#guest-review-status")
            expect(guest).to_have_text("Backend działa. Połączenie z modelem gościa jest niedostępne.")
            observations["guest"] = guest.inner_text()
            page.screenshot(path=str(evidence / "guest.png"))
            page.locator("#tab-btn-spore").click()
            run = page.locator("#btn-spore-run")
            status = page.locator("#spore-state-val")
            weights = root / "data/mock_weights.bin"
            assert not weights.exists()
            run.click()
            expect(status).to_contain_text("Brak wyniku projekcji CPU")
            observations["missing_weights"] = status.inner_text()
            page.screenshot(path=str(evidence / "missing-weights.png"))
            weights.parent.mkdir(exist_ok=True)
            # Finite synthetic MLP weights for the 128 -> 64 -> 128 CPU projection.
            weights.write_bytes(struct.pack("<f", 0.01) * (128*64 + 64 + 64*128 + 128))
            run.click()
            expect(status).to_contain_text("Wykonano projekcję MLP na CPU. Wynik: 128 wartości.")
            observations["valid_weights"] = status.inner_text()
            page.screenshot(path=str(evidence / "valid-weights.png"))
        finally:
            if page is not None:
                page.screenshot(path=str(evidence / "last-window.png"), timeout=5000)
            (evidence / "observations.json").write_text(json.dumps(observations, ensure_ascii=False, indent=2), encoding="utf-8")
            proc.terminate()
            proc.wait(timeout=15)
        print(json.dumps(observations, ensure_ascii=True))


if __name__ == "__main__":
    main()
