-- VISION-01: whether a model can see pictures. manual is the admin's word (1 sees, 0 text only, NULL automatic); detected
-- is what the model did with a test picture (1 or 0, NULL not asked); detail is what it answered, to show in Settings.
CREATE TABLE model_vision (
    provider_id TEXT NOT NULL,
    model_id    TEXT NOT NULL,
    manual      INTEGER CHECK (manual IN (0, 1)),
    detected    INTEGER CHECK (detected IN (0, 1)),
    detected_at TEXT,
    detail      TEXT,
    PRIMARY KEY (provider_id, model_id)
);
