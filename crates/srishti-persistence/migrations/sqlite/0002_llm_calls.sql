-- Model call audit log. `meta` is the record without text; `body` holds prompt and reply
-- text (or NULL when the host keeps metadata only). Pruned to a per-world cap by the host.
CREATE TABLE llm_calls (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    world_id TEXT NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    entity   INTEGER NOT NULL,
    tick     INTEGER NOT NULL,
    wall_ms  INTEGER NOT NULL,
    model    TEXT NOT NULL,
    outcome  TEXT NOT NULL,
    meta     TEXT NOT NULL,
    body     TEXT
);

CREATE INDEX llm_calls_by_world ON llm_calls (world_id, id);
CREATE INDEX llm_calls_by_entity ON llm_calls (world_id, entity, id);
