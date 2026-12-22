// LOOK-01: the Devices page: every computer Kompanion knows, and what it may do on each.
import { html, type SafeHtml } from "../core/html";
import type { AppState } from "../state";
import { pageHead } from "./pagehead";
import { renderAccess } from "./access";
import { renderMachines, setGpuView } from "./machines";

export function renderDevices(s: AppState): SafeHtml {
  const tab = (id: AppState["devicesTab"], label: string) =>
    html`<button role="tab" id="devices-tab-${id}" data-action="tab" data-tab="${id}" aria-controls="devices-body" aria-selected="${s.devicesTab === id ? "true" : "false"}">${label}</button>`;
  setGpuView(s.gpuOpen, s.gpuPins);
  return html`<div class="devices">
    ${pageHead("Devices", "Your computers, what they do now, and what Kompanion may do on them.")}
    <div class="tabs" role="tablist" aria-label="Devices">${tab("machines", "Computers")}${tab("access", "Access")}</div>
    <div id="devices-body" role="tabpanel" aria-labelledby="devices-tab-${s.devicesTab}">
      ${s.devicesTab === "access"
        ? renderAccess(s.machines.filter((m) => m.id !== "server").map((m) => ({ id: m.id, name: m.name, os: m.os })), s.grants, s.accessHistory)
        : renderMachines(s.machines, s.today, s.machinesRefresh, s.pairing, s.machineName)}
    </div>
  </div>`;
}
