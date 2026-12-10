-- Model call audit log. `meta` is the record without text; `body` holds prompt and reply
-- text (or NULL when the host keeps metadata only). Pruned to a per-world cap by the host.
CREATE TABLE llm_calls (
    id       BIGSERIAL PRIMARY KEY,
    world_id TEXT NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    entity   BIGINT NOT NULL,
    tick     BIGINT NOT NULL,
    wall_ms  BIGINT NOT NULL,
    model    TEXT NOT NULL,
    outcome  TEXT NOT NULL,
    meta     JSONB NOT NULL,
    body     TEXT
);

CREATE INDEX llm_calls_by_world ON llm_calls (world_id, id);
CREATE INDEX llm_calls_by_entity ON llm_calls (world_id, entity, id);
