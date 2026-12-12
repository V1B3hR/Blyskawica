import assert from "node:assert/strict";
import test from "node:test";
import { initChatModule } from "../src/modules/chat.js";
import { initSporeModule } from "../src/modules/spore.js";
import { setTauriTestBridge } from "../src/modules/tauri-bridge.js";

function panel(t, bridge) {
  const elements = Object.fromEntries(["btn-check-guest", "guest-review-status", "btn-spore-run", "spore-state-val"].map(id => [id, {
    disabled: false,
    addEventListener(type, handler) { this[type] = handler; },
  }]));
  globalThis.window = { addEventListener() {} };
  globalThis.document = { getElementById: id => elements[id] ?? null };
  setTauriTestBridge(bridge);
  t.after(() => { delete globalThis.window; delete globalThis.document; setTauriTestBridge(null); });
  initChatModule();
  initSporeModule();
  return elements;
}

test("guest checks registry without sending chat or producing a review", async t => {
  const calls = [];
  const ui = panel(t, { async invoke(command) {
    calls.push(command);
    if (calls.length > 1) throw Error("IPC offline");
    return { connectors: [{id: "cognitive_guest", can_be_enabled: false}] };
  }});
  await ui["btn-check-guest"].click();
  assert.match(ui["guest-review-status"].textContent, /Backend działa.*niedostępne/);
  await ui["btn-check-guest"].click();
  assert.match(ui["guest-review-status"].textContent, /Nie udało się.*IPC offline/);
  assert.deepEqual(calls, ["get_connector_registry", "get_connector_registry"]);
});

test("projection reports a result only after successful native execution", async t => {
  let respond;
  const ui = panel(t, { invoke(command, {input}) {
    assert.equal(command, "run_native_expert_inference");
    assert.equal(input.length, 128);
    return new Promise((resolve, reject) => { respond = {resolve, reject}; });
  }});
  const button = ui["btn-spore-run"], status = ui["spore-state-val"];
  for (const outcome of ["failure", "malformed", "success"]) {
    const pending = button.click();
    assert.equal(button.disabled, true);
    assert.match(status.textContent, /Trwa/);
    if (outcome === "failure") respond.reject(Error("IPC offline"));
    else respond.resolve(outcome === "success" ? Array(128).fill(0) : []);
    await pending;
    assert.equal(button.disabled, false);
    assert.match(status.textContent, outcome === "success" ? /MLP na CPU.*128.*IPC/ : /Brak wyniku/);
  }
});

test("browser preview explicitly reports unavailable native execution", async t => {
  const ui = panel(t, null);
  await ui["btn-check-guest"].click();
  assert.match(ui["guest-review-status"].textContent, /Brak połączenia/);
  assert.equal(ui["btn-spore-run"].disabled, true);
  assert.match(ui["spore-state-val"].textContent, /wymaga backendu/);
});
