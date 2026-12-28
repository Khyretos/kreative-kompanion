use std::{collections::HashMap, path::PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_bind")]
    pub bind: String,
    #[serde(default = "default_db")]
    pub database: PathBuf,
    #[serde(default = "default_web")]
    pub web_dir: PathBuf,
    #[serde(default)]
    pub allowed_origins: Vec<String>,
    /// The Secure flag on cookies: true always, false never, unset (the default) only on requests that
    /// came in over https (X-Forwarded-Proto or an https Origin), so a LAN IP over plain http works.
    /// `KOMPANION_SECURE_COOKIES` overrides it.
    #[serde(default)]
    pub secure_cookies: Option<bool>,
    /// SOLO-01: no accounts, for one person on this computer (solo.rs). KOMPANION_SOLO=1 sets it.
    #[serde(default)]
    pub solo: bool,
    /// Name shown for this server in the Machines panel.
    #[serde(default)]
    pub machine_name: Option<String>,
    /// CHAT-04: where this server is installed, e.g. "the Netherlands"; the chat prompt gets it with the date.
    #[serde(default)]
    pub location: Option<String>,
    /// What each GPU of this server is used for, by PCI slot, e.g.
    /// `gpu_labels = { "0000:10:00.0" = "AI (OVMS)" }`.
    #[serde(default)]
    pub gpu_labels: std::collections::HashMap<String, String>,
    /// GPUs for the M6 ledger and scheduler (`[[gpu]]`), with what may live on each.
    #[serde(default, rename = "gpu")]
    pub gpus: Vec<GpuConfig>,
    #[serde(default, rename = "provider")]
    pub providers: Vec<ProviderConfig>,
    /// KG-04: `[[ladder]]` rungs a task run escalates to, in order, when the worker role cannot finish
    /// it (a strong model on any provider is opt-in: add it here). None: the run asks the user at once.
    #[serde(default, rename = "ladder")]
    pub ladder: Vec<LadderRung>,
    #[serde(default)]
    pub roles: HashMap<String, RoleDefault>,
    /// Single sign-on with an OpenID Connect provider such as Keycloak.
    pub oidc: Option<OidcConfig>,
    /// Folder with the runner binaries the one-line installer downloads
    /// (`kompanion-runner-<version>-x86_64-linux-musl` plus `.sha256`).
    #[serde(default = "default_runner_dir")]
    pub runner_dir: PathBuf,
    /// UnifiedPush servers the Android app may register endpoints on (`[push] servers = [...]`).
    #[serde(default)]
    pub push: PushConfig,
    /// `[skills]`: how many tokens of skill cards a plan step gets on top of the role cores.
    /// `budget_tokens` is a number, or a table per model name with an optional "default"
    /// (`budget_tokens = { "Coder" = 1500, default = 2000 }`); 1500 when not set.
    #[serde(default)]
    pub skills: SkillsConfig,
    /// CHAT-01: `[[mcp]]` tool servers (MCP over streamable HTTP) for chats; none by default.
    #[serde(default, rename = "mcp")]
    pub mcp: Vec<McpServerConfig>,
    /// CHAT-02: `[search]`: SearXNG for the built-in web_search and read_page chat tools; off when empty.
    #[serde(default)]
    pub search: SearchConfig,
    /// CHAT-03b: `[knowledge]`: Open WebUI's database to re-import from when it changes; off when empty.
    #[serde(default)]
    pub knowledge: KnowledgeConfig,
    /// `[assets]`: the models the asset library uses for tags and search; empty = the worker role's provider and model.
    #[serde(default)]
    pub assets: AssetsConfig,
    /// `[voice]`: speech to text and text to speech; off when neither URL is set.
    #[serde(default)]
    pub voice: VoiceConfig,
    /// `[studio]`: saved ComfyUI workflows and where their outputs go (M6-05).
    #[serde(default)]
    pub studio: StudioConfig,
    /// `[features]`: switch whole areas off (all on by default).
    #[serde(default)]
    pub features: FeaturesConfig,
    /// OVR-01: `[overseer]`: the Overseer's default name and whether it may add context to running tasks.
    #[serde(default)]
    pub overseer: OverseerConfig,
}

/// OVR-01: defaults for every user who hasn't chosen in Settings.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct OverseerConfig {
    /// The Overseer's name in chats ("Overseer" when empty).
    #[serde(default)]
    pub name: Option<String>,
    /// May the Overseer add context to running tasks without asking (off by default).
    #[serde(default)]
    pub interject: bool,
}

/// `[skills]`: how many tokens of skill cards a plan step gets on top of the role cores.
/// CHAT-02: web search through a SearXNG instance (its JSON API) and page reading for chats.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchConfig {
    #[serde(default)]
    pub searxng_url: Option<String>,
    /// read_page may fetch private and local addresses (off: only public ones).
    #[serde(default)]
    pub allow_private: bool,
}

/// CHAT-03b: `[knowledge]`. `openwebui_db` is Open WebUI's webui.db (mounted read-only); its knowledge
/// collections are re-imported into `openwebui_user`'s collections whenever the file changes.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct KnowledgeConfig {
    #[serde(default)]
    pub openwebui_db: Option<String>,
    #[serde(default)]
    pub openwebui_user: Option<String>,
    /// KNOW-01: folders of documents (Markdown, text, HTML, PDF; mounted read-only) kept as collections
    /// of `folder_user` (default `openwebui_user`, else the first admin), re-read every 10 minutes.
    #[serde(default)]
    pub folders: Vec<KnowledgeFolder>,
    #[serde(default)]
    pub folder_user: Option<String>,
}

/// KNOW-01: one `[[knowledge.folders]]`: the collection's name and the folder to read.
#[derive(Debug, Clone, Deserialize)]
pub struct KnowledgeFolder {
    pub name: String,
    pub path: String,
}

/// CHAT-01: one MCP tool server. `token_env` names an environment variable (.env) with its
/// bearer token; never the token itself.
#[derive(Debug, Clone, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub token_env: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub description: Option<String>,
    /// MCP-ADD: a file with the bearer token instead (a Docker secret).
    #[serde(default)]
    pub token_file: Option<String>,
    /// MCP-ADD: the id of a server a user added in the app; empty for the config file's.
    #[serde(skip)]
    pub key: String,
    /// MCP-ADD: a program on a user's computer instead of an address.
    #[serde(skip)]
    pub program: Option<crate::mcp_added::Program>,
}

/// `budget_tokens` is a number, or a table per model name with an optional "default"
/// (`budget_tokens = { "Coder" = 1500, default = 2000 }`); 1500 when not set.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SkillsConfig {
    #[serde(default)]
    pub budget_tokens: Option<toml::Value>,
}

impl SkillsConfig {
    pub fn budget(&self, model: &str) -> usize {
        let as_usize = |v: &toml::Value| v.as_integer().and_then(|n| usize::try_from(n).ok());
        match &self.budget_tokens {
            Some(toml::Value::Table(t)) => t.get(model).or_else(|| t.get("default")).and_then(as_usize).unwrap_or(1500),
            Some(v) => as_usize(v).unwrap_or(1500),
            None => 1500,
        }
    }
}

/// `[push]`: where phones may receive pushes (an ntfy server); empty = push off.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PushConfig {
    #[serde(default)]
    pub servers: Vec<String>,
}

/// `[assets]`. Every field is optional; environment variables (ASSET_AI_URL, ASSET_AI_MODEL,
/// ASSET_EMBED_URL) still win, so older deploys keep working.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AssetsConfig {
    /// OpenAI-compatible base URL for tagging, e.g. "http://ovms:8000/v3".
    #[serde(default)]
    pub chat_url: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// Base URL with /embeddings and /rerank for search; none = the chat URL.
    #[serde(default)]
    pub embed_url: Option<String>,
    #[serde(default)]
    pub embed_model: Option<String>,
    #[serde(default)]
    pub rerank_model: Option<String>,
    /// Model for describing audio files (speech to text).
    #[serde(default)]
    pub audio_model: Option<String>,
    /// Environment variable with the API key, e.g. "OVMS_API_KEY".
    #[serde(default)]
    pub api_key_env: Option<String>,
}

/// `[voice]`. Environment variables (VOICE_STT_URL, VOICE_STT_MODEL, VOICE_TTS_URL,
/// VOICE_TTS_MODEL) still win.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct VoiceConfig {
    #[serde(default)]
    pub stt_url: Option<String>,
    #[serde(default)]
    pub stt_model: Option<String>,
    #[serde(default)]
    pub tts_url: Option<String>,
    #[serde(default)]
    pub tts_model: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
}

/// `[studio]`: `workflows_dir` holds `<name>/graph.json` + `workflow.toml`; outputs and their
/// provenance land in `output_dir`.
#[derive(Debug, Clone, Deserialize)]
pub struct StudioConfig {
    #[serde(default = "default_workflows_dir")]
    pub workflows_dir: PathBuf,
    #[serde(default = "default_output_dir")]
    pub output_dir: PathBuf,
    /// GPU-02: the GPU studio jobs use (at the cost of its other role, e.g. Coder on the A770)
    /// when no studio computer is on; None: they are refused instead.
    #[serde(default)]
    pub fallback_gpu: Option<String>,
    /// STU-C4: the anatomy checker (tools/anatomy, e.g. http://anatomy:8000); None: no check.
    #[serde(default)]
    pub anatomy_url: Option<String>,
}

impl Default for StudioConfig {
    fn default() -> Self {
        Self { workflows_dir: default_workflows_dir(), output_dir: default_output_dir(), fallback_gpu: None, anatomy_url: None }
    }
}

fn default_workflows_dir() -> PathBuf {
    "/app/studio/workflows".into()
}

fn default_output_dir() -> PathBuf {
    "/data/generated".into()
}

/// `[features]`: an area that is off has no routes, no background jobs and no menu item.
#[derive(Debug, Clone, Deserialize)]
pub struct FeaturesConfig {
    #[serde(default = "yes")]
    pub assets: bool,
    #[serde(default = "yes")]
    pub gpus: bool,
    #[serde(default = "yes")]
    pub voice: bool,
    #[serde(default = "yes")]
    pub windshift: bool,
}

impl Default for FeaturesConfig {
    fn default() -> Self {
        FeaturesConfig { assets: true, gpus: true, voice: true, windshift: true }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct OidcConfig {
    /// e.g. https://auth.example.com/realms/example
    pub issuer: String,
    /// Keycloak role (realm role, or client role of `client_id`) that makes a
    /// user admin; checked at every sign-in. Unset: admins are managed here.
    #[serde(default)]
    pub admin_role: Option<String>,
    pub client_id: String,
    /// Name of the environment variable that holds the client secret.
    pub client_secret_env: String,
    /// Must match the redirect URI registered with the provider:
    /// https://<your host>/api/auth/oidc/callback
    pub redirect_url: String,
    /// Text on the sign-in button.
    #[serde(default = "default_oidc_label")]
    pub label: String,
    /// Keep name-and-password sign-in next to single sign-on.
    #[serde(default = "yes")]
    pub password_login: bool,
    /// Link a first single sign-on to an existing account with the same
    /// name as the provider's username. Only safe when users can't pick
    /// their own username at the provider.
    #[serde(default = "yes")]
    pub link_by_username: bool,
    /// Emails or usernames that may get a new account on first sign-in.
    /// Everyone else must match an existing account. `"*"` lets everyone the
    /// provider signs in get an account (the provider decides who gets in).
    #[serde(default)]
    pub allow_new: Vec<String>,
}

impl OidcConfig {
    pub fn client_secret(&self) -> Option<String> {
        std::env::var(&self.client_secret_env)
            .ok()
            .filter(|s| !s.is_empty())
    }
}

fn default_oidc_label() -> String {
    "Single sign-on".into()
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    OpenaiCompatible,
    Anthropic,
}

/// One escalation rung (KG-04): another model that retries a task the one below could not finish.
#[derive(Debug, Clone, Deserialize)]
pub struct LadderRung {
    /// Shown in the task's notes; the model name when not set.
    #[serde(default)]
    pub name: Option<String>,
    pub provider: String,
    pub model: String,
    /// Fix rounds this rung may use (at most what the effort level allows); None keeps the level's.
    #[serde(default)]
    pub fix_rounds: Option<i64>,
}

impl LadderRung {
    pub fn label(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.model.clone())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    #[serde(default)]
    pub local: bool,
    /// Name of the environment variable that holds the API key.
    pub api_key_env: Option<String>,
    /// PROV-UI: or a file that holds it (a Docker secret, say); read on use, never shown.
    #[serde(default)]
    pub api_key_file: Option<String>,
    /// Extra fields merged into every chat request, e.g. to turn off long
    /// "thinking" on Qwen: `extra_body = { chat_template_kwargs = { enable_thinking = false } }`
    #[serde(default)]
    pub extra_body: Option<toml::Table>,
    /// What an effort level means for this provider (EF-01), keyed "low", "medium", "high":
    /// `[provider.effort.high] extra_body = { chat_template_kwargs = { enable_thinking = true } }`.
    #[serde(default)]
    pub effort: std::collections::HashMap<String, EffortMapping>,
    /// KC-01: how long Anthropic keeps the cached prompt, "5m" (default) or "1h" (costs more to write).
    #[serde(default)]
    pub ttl: Option<String>,
    /// Most output tokens one answer or tool step may use. Unset: 2048 for a local server, 16000
    /// for a cloud OpenAI-compatible one, 32000 on Anthropic (its models think within this too).
    #[serde(default)]
    pub max_tokens: Option<u32>,
    /// CTX-01: tokens the model takes in at most (prompt plus answer), for the context meter and
    /// when to summarise. Unset: a known size for common cloud models (context::window), else unknown.
    #[serde(default)]
    pub context_window: Option<u32>,
    /// PC-MODELS: the paired computer whose Ollama this is; base_url is then the relay on this server.
    #[serde(skip)]
    pub machine_id: Option<String>,
}

/// One effort level on one provider: fields merged over extra_body, and/or another model.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct EffortMapping {
    #[serde(default)]
    pub extra_body: Option<toml::Table>,
    #[serde(default)]
    pub model: Option<String>,
}

impl ProviderConfig {
    pub fn api_key(&self) -> Option<String> {
        if self.machine_id.is_some() {
            return Some(crate::relay::key());
        }
        self.api_key_env
            .as_ref()
            .and_then(|v| std::env::var(v).ok())
            .or_else(|| self.api_key_file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()))
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
    }
}

/// One GPU: `[[gpu]] id = "gpu0", machine = "homeserver", pci = "0000:10:00.0", vram_gb = 16`.
#[derive(Debug, Clone, Deserialize)]
pub struct GpuConfig {
    pub id: String,
    /// This server's machine_name, or a paired computer's name.
    pub machine: String,
    pub pci: String,
    pub vram_gb: f64,
    /// false: never scheduled (the A580: desktop and Jellyfin).
    #[serde(default = "yes")]
    pub schedulable: bool,
    #[serde(default, rename = "holder")]
    pub holders: Vec<HolderConfig>,
    /// GPU-01: the studio apps on this GPU's computer, by their name in the runner's
    /// [gpu_apps] (e.g. ["comfyui", "heartmula", "sfx"]); empty: no gaming switch.
    #[serde(default)]
    pub apps: Vec<String>,
    /// BUG-02: VRAM kept free for a desktop on this GPU (a PC's display ran out of VRAM
    /// during a Studio run on 2026-10-07 and the compositor crashed).
    #[serde(default)]
    pub headroom_mib: u64,
    /// "amd", "intel" or "nvidia". Left out, Kompanion takes what the computer reports. Studio workflows look at it.
    #[serde(default)]
    pub maker: Option<String>,
}

/// Something that can hold VRAM on a GPU and how to see it:
/// probe "ovms:<url>" (model = OVMS name), "ollama:<url>" (model = name, or "*" for any),
/// "comfyui:<url>", or "studio:<url>" (an app with GET /health {loaded, busy}).
/// Its reserved peak is weights_mb + kv_mb_per_seq x max_seqs: an LLM's KV cache grows with
/// every parallel sequence (2026-10-04: Coder with 8 sequences outgrew the A770).
#[derive(Debug, Clone, Deserialize)]
pub struct HolderConfig {
    pub name: String,
    #[serde(default = "model_kind")]
    pub kind: String,
    pub probe: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub weights_mb: u64,
    #[serde(default)]
    pub kv_mb_per_seq: u64,
    #[serde(default = "one")]
    pub max_seqs: u64,
    /// STU-02: the studio app this holder is ("heartmula", "moss-sfx"), for audio jobs.
    #[serde(default)]
    pub app: Option<String>,
}

impl HolderConfig {
    pub fn peak_mb(&self) -> u64 {
        self.weights_mb + self.kv_mb_per_seq * self.max_seqs
    }
}

fn model_kind() -> String {
    "model".into()
}

fn one() -> u64 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoleDefault {
    pub provider: String,
    pub model: String,
}

fn default_bind() -> String {
    "0.0.0.0:8080".into()
}
fn default_db() -> PathBuf {
    "kompanion.db".into()
}
fn default_runner_dir() -> PathBuf {
    "/dist".into()
}
fn default_web() -> PathBuf {
    "../web/dist".into()
}
fn yes() -> bool {
    true
}

/// Docker and Podman each leave a file.
fn in_container() -> bool {
    ["/.dockerenv", "/run/.containerenv"].iter().any(|f| std::path::Path::new(f).exists())
}

/// The config used when there is no kompanion.toml: the example file, which fits the Docker image.
pub const DEFAULT_CONFIG: &str = include_str!("../kompanion.example.toml");

impl Config {
    /// Reads KOMPANION_CONFIG (default kompanion.toml). Without that file the built-in default
    /// (server/kompanion.example.toml) is used, so `docker compose up -d` needs no config file.
    /// KOMPANION_ORIGIN, KOMPANION_MACHINE_NAME, KOMPANION_NTFY_URL, KOMPANION_SOLO and KOMPANION_SECURE_COOKIES apply on top of either.
    pub fn load() -> Result<Self> {
        let path = std::env::var("KOMPANION_CONFIG").unwrap_or_else(|_| "kompanion.toml".into());
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            // A missing file, or the empty folder Docker makes for a bind mount whose file is missing.
            Err(_) if !std::path::Path::new(&path).is_file() => {
                tracing::info!("no config file at {path}: using the built-in default");
                DEFAULT_CONFIG.to_string()
            }
            Err(e) => return Err(e).with_context(|| format!("reading {path}")),
        };
        let mut config: Config = toml::from_str(&text).with_context(|| format!("parsing {path}"))?;
        config.apply_env(|k| std::env::var(k).ok())?;
        config.validate()?;
        config.keep_local(in_container());
        Ok(config)
    }

    /// KOMPANION_ORIGIN (comma-separated public addresses, e.g. https://kompanion.example.com) joins
    /// allowed_origins, KOMPANION_MACHINE_NAME sets machine_name, KOMPANION_NTFY_URL joins [push] servers, KOMPANION_SECURE_COOKIES (true/false)
    /// sets secure_cookies.
    fn apply_env(&mut self, var: impl Fn(&str) -> Option<String>) -> Result<()> {
        if let Some(list) = var("KOMPANION_ORIGIN") {
            for origin in list.split(',').map(|o| o.trim().trim_end_matches('/')).filter(|o| !o.is_empty()) {
                if !(origin.starts_with("http://") || origin.starts_with("https://")) {
                    bail!("KOMPANION_ORIGIN: {origin} must start with http:// or https://");
                }
                if !self.allowed_origins.iter().any(|o| o == origin) {
                    self.allowed_origins.push(origin.to_string());
                }
            }
        }
        if let Some(name) = var("KOMPANION_MACHINE_NAME").map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
            self.machine_name = Some(name);
        }
        // The push profile's ntfy server (docker compose --profile push): phones may register on it.
        if let Some(url) = var("KOMPANION_NTFY_URL").map(|u| u.trim().trim_end_matches('/').to_string()).filter(|u| !u.is_empty()) {
            if !url.starts_with("https://") {
                bail!("KOMPANION_NTFY_URL must be ntfy's public https address, got {url}");
            }
            if !self.push.servers.iter().any(|s| s.trim_end_matches('/') == url) {
                self.push.servers.push(url);
            }
        }
        if let Some(v) = var("KOMPANION_SOLO").filter(|v| !v.trim().is_empty()) {
            self.solo = match v.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => true,
                "0" | "false" | "no" | "off" => false,
                _ => bail!("KOMPANION_SOLO must be 1 or 0, got {v}"),
            };
        }
        if let Some(v) = var("KOMPANION_SECURE_COOKIES").filter(|v| !v.trim().is_empty()) {
            self.secure_cookies = Some(match v.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => true,
                "0" | "false" | "no" | "off" => false,
                _ => bail!("KOMPANION_SECURE_COOKIES must be true or false, got {v}"),
            });
        }
        Ok(())
    }

    /// SOLO-01: a server without accounts listens on this computer only. In a container it can't: there the published
    /// port decides, and docker-compose.yml puts that on 127.0.0.1 with the same setting.
    fn keep_local(&mut self, in_container: bool) {
        if self.solo && !in_container {
            let port = self.bind.rsplit_once(':').map_or("8080", |(_, p)| p);
            self.bind = format!("127.0.0.1:{port}");
        }
    }

    fn validate(&self) -> Result<()> {
        for p in &self.providers {
            if !(p.base_url.starts_with("http://") || p.base_url.starts_with("https://")) {
                bail!(
                    "provider {}: base_url must start with http:// or https://",
                    p.id
                );
            }
            if let Some(env) = &p.api_key_env
                && std::env::var(env).is_err()
            {
                tracing::warn!(provider = %p.id, env = %env, "API key variable is not set");
            }
        }
        if let Some(o) = &self.oidc {
            if !o.issuer.starts_with("https://") {
                bail!("oidc.issuer must start with https://");
            }
            if !o.redirect_url.ends_with("/api/auth/oidc/callback") {
                bail!("oidc.redirect_url must end with /api/auth/oidc/callback");
            }
            if o.client_secret().is_none() {
                bail!(
                    "oidc: environment variable {} is not set",
                    o.client_secret_env
                );
            }
        }
        for (role, d) in &self.roles {
            if !["orchestrator", "worker", "reviewer", "overseer"].contains(&role.as_str()) {
                bail!("unknown role {role}");
            }
            if self.provider(&d.provider).is_none() {
                bail!("role {role} uses unknown provider {}", d.provider);
            }
        }
        Ok(())
    }

    pub fn password_login(&self) -> bool {
        self.oidc.as_ref().is_none_or(|o| o.password_login)
    }

    pub fn provider(&self, id: &str) -> Option<&ProviderConfig> {
        self.providers.iter().find(|p| p.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_budget_is_a_number_or_per_model() {
        let one: SkillsConfig = toml::from_str("budget_tokens = 900").unwrap();
        assert_eq!(one.budget("Coder"), 900);
        let per: SkillsConfig = toml::from_str("budget_tokens = { Coder = 1200, default = 2000 }").unwrap();
        assert_eq!(per.budget("Coder"), 1200);
        assert_eq!(per.budget("qwen3.5:9b"), 2000);
        assert_eq!(SkillsConfig::default().budget("x"), 1500);
    }

    #[test]
    fn built_in_default_parses_and_validates() {
        let config: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        config.validate().unwrap();
        assert_eq!(config.database, PathBuf::from("/data/kompanion.db"));
        assert_eq!(config.web_dir, PathBuf::from("/app/web"));
        assert_eq!(config.secure_cookies, None);
    }

    #[test]
    fn env_adds_origins_and_sets_cookies() {
        let mut config: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        let env = |k: &str| match k {
            "KOMPANION_ORIGIN" => Some("https://kk.example.org/, http://192.168.1.5:8080".to_string()),
            "KOMPANION_SECURE_COOKIES" => Some("false".to_string()),
            "KOMPANION_NTFY_URL" => Some("https://ntfy.example.org/".to_string()),
            "KOMPANION_MACHINE_NAME" => Some(" homeserver ".to_string()),
            _ => None,
        };
        config.apply_env(env).unwrap();
        config.apply_env(env).unwrap(); // twice: no duplicates
        assert_eq!(config.allowed_origins, ["https://kk.example.org", "http://192.168.1.5:8080"]);
        assert_eq!(config.secure_cookies, Some(false));
        assert_eq!(config.push.servers, ["https://ntfy.example.org"]);
        assert_eq!(config.machine_name.as_deref(), Some("homeserver"));
        assert!(!config.solo);
        config.keep_local(false);
        assert_eq!(config.bind, "0.0.0.0:8080");
        config.apply_env(|k: &str| (k == "KOMPANION_SOLO").then(|| "1".to_string())).unwrap();
        config.keep_local(true);
        assert_eq!(config.bind, "0.0.0.0:8080");
        config.keep_local(false);
        assert_eq!(config.bind, "127.0.0.1:8080", "without accounts it listens on this computer only");
        assert!(config.apply_env(|k: &str| (k == "KOMPANION_SOLO").then(|| "maybe".to_string())).is_err());
        let bad = |k: &str| (k == "KOMPANION_ORIGIN").then(|| "kk.example.org".to_string());
        assert!(config.apply_env(bad).is_err());
    }
}
