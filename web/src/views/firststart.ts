// SOLO-01: the first start. The user picks one of the models found on this computer.
import { html, type SafeHtml } from "../core/html";

export interface FoundServer { id: string; name: string; models: string[] }
export interface FirstStartState { servers: FoundServer[] | null; picked: string; busy: boolean; error: string }

function getOne(): SafeHtml {
  return html`
    <ol class="first-steps">
      <li>Install Ollama from <a href="https://ollama.com/download" target="_blank" rel="noopener">ollama.com</a>.</li>
      <li>Get a model: <code>ollama pull qwen3.5:9b</code></li>
      <li>Come back here and press "Look again".</li>
    </ol>
    <p class="hint">Does Ollama run already? On Linux it must also listen for Docker; the README says how.</p>
  `;
}

function group(s: FoundServer, picked: string): SafeHtml {
  const radios = s.models.map((m) => {
    const value = `${s.id}::${m}`;
    return html`<label class="first-model">
      <input type="radio" name="first-model" value="${value}" ${value === picked ? "checked" : ""}>
      <span>${m}</span>
    </label>`;
  });
  return html`<fieldset class="first-group"><legend>${s.name}</legend>${radios}</fieldset>`;
}

export function firstStart(s: FirstStartState): SafeHtml {
  const full = s.servers?.filter((srv) => srv.models.length > 0) ?? [];
  const empty = s.servers?.filter((srv) => srv.models.length === 0) ?? [];

  const body = s.servers === null
    ? html`<p class="hint" role="status">Looking for models on this computer…</p>`
    : html`${full.map((srv) => group(srv, s.picked))}
      ${empty.map((srv) => html`<p class="hint">${srv.name} runs, but has no models yet.</p>`)}
      ${full.length ? "" : html`${empty.length ? "" : html`<p>No models found on this computer.</p>`}${getOne()}`}`;
  const off = s.busy ? "disabled" : "";

  return html`
    <main class="connect">
      <form class="connect-card first-start" id="first-start">
        <p class="first-step">Step 1 of 3</p>
        <h1>Pick a model</h1>
        <p class="muted">Kompanion works with models on your own computer, so what you write stays here. You can change this later in Settings.</p>
        ${body}
        ${s.error ? html`<p class="error" role="alert">${s.error}</p>` : ""}
        <div class="first-buttons">
          ${full.length > 0 ? html`<button class="btn primary" type="submit" id="first-use" ${s.busy || !s.picked ? "disabled" : ""}>Use this model</button>` : ""}
          ${s.servers !== null ? html`<button class="${full.length ? "btn" : "btn primary"}" type="button" id="first-again" ${off}>Look again</button>` : ""}
          <button class="btn" type="button" id="first-skip" ${off}>Skip for now</button>
        </div>
      </form>
    </main>
  `;
}
