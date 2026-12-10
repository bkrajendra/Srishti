CREATE TABLE IF NOT EXISTS srishti_meta (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE worlds (
    id               TEXT PRIMARY KEY NOT NULL,
    name             TEXT NOT NULL,
    seed             INTEGER NOT NULL,
    sim_version      TEXT NOT NULL,
    config           TEXT NOT NULL,
    created_at_ms    INTEGER NOT NULL,
    updated_at_ms    INTEGER NOT NULL,
    current_tick     INTEGER NOT NULL,
    paused           INTEGER NOT NULL,
    speed            REAL NOT NULL,
    max_speed        INTEGER NOT NULL,
    lease_owner      TEXT,
    lease_expires_ms INTEGER
);

CREATE TABLE snapshots (
    world_id       TEXT NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    tick           INTEGER NOT NULL,
    schema_version INTEGER NOT NULL,
    sim_version    TEXT NOT NULL,
    payload        TEXT NOT NULL,
    created_at_ms  INTEGER NOT NULL,
    PRIMARY KEY (world_id, tick)
);

CREATE TABLE events (
    world_id      TEXT NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    seq           INTEGER NOT NULL,
    tick          INTEGER NOT NULL,
    kind          TEXT NOT NULL,
    payload       TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY (world_id, seq)
);

CREATE INDEX events_by_kind ON events (world_id, kind, seq);
