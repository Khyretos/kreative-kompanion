-- PC-MODELS: a provider whose models run in Ollama on a paired computer. Its address is made at every start (relay.rs);
-- the provider goes away with the computer.
ALTER TABLE custom_providers ADD COLUMN machine_id TEXT REFERENCES machines(id) ON DELETE CASCADE;
