import { invoke, isTauriRuntime } from './tauri-bridge.js';

export function initSporeModule(addLogFn) {
  const button = document.getElementById("btn-spore-run");
  const status = document.getElementById("spore-state-val");
  if (!button || !status) return;
  if (!isTauriRuntime()) {
    status.textContent = "Projekcja wymaga backendu aplikacji desktopowej.";
    button.disabled = true;
    return;
  }
  button.addEventListener("click", async () => {
    if (button.disabled) return;
    button.disabled = true;
    status.textContent = "Trwa wywołanie projekcji CPU…";
    try {
      const input = Array.from({ length: 128 }, () => 2 * Math.random() - 1);
      const start = performance.now();
      const result = await invoke("run_native_expert_inference", { input });
      if (!Array.isArray(result) || result.length !== 128 || !result.every(Number.isFinite)) {
        throw new Error("Backend zwrócił nieprawidłowy wektor projekcji.");
      }
      const elapsed = (performance.now() - start).toFixed(1);
      status.textContent = `Wykonano projekcję MLP na CPU. Wynik: ${result.length} wartości. Czas wywołania z IPC: ${elapsed} ms.`;
    } catch (error) {
      status.textContent = `Brak wyniku projekcji CPU. ${error}`;
    } finally {
      button.disabled = false;
    }
    addLogFn?.(status.textContent);
  });
}
