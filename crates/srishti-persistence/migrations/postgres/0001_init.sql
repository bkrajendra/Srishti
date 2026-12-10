CREATE TABLE IF NOT EXISTS srishti_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE worlds (
    id               TEXT PRIMARY KEY,
    name             TEXT NOT NULL,
    seed             BIGINT NOT NULL,
    sim_version      TEXT NOT NULL,
    config           JSONB NOT NULL,
    created_at_ms    BIGINT NOT NULL,
    updated_at_ms    BIGINT NOT NULL,
    current_tick     BIGINT NOT NULL,
    paused           BOOLEAN NOT NULL,
    speed            DOUBLE PRECISION NOT NULL,
    max_speed        BOOLEAN NOT NULL,
    lease_owner      TEXT,
    lease_expires_ms BIGINT
);

CREATE TABLE snapshots (
    world_id       TEXT NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    tick           BIGINT NOT NULL,
    schema_version INTEGER NOT NULL,
    sim_version    TEXT NOT NULL,
    payload        JSONB NOT NULL,
    created_at_ms  BIGINT NOT NULL,
    PRIMARY KEY (world_id, tick)
);

CREATE TABLE events (
    world_id      TEXT NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    seq           BIGINT NOT NULL,
    tick          BIGINT NOT NULL,
    kind          TEXT NOT NULL,
    payload       JSONB NOT NULL,
    created_at_ms BIGINT NOT NULL,
    PRIMARY KEY (world_id, seq)
);

CREATE INDEX events_by_kind ON events (world_id, kind, seq);
