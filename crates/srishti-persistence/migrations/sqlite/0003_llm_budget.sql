-- Model spend for the current month, kept so a restart does not reset it, and the cap an
-- admin set at runtime (NULL: use the host config). Amounts in micro-rupees (1e-6 INR).
CREATE TABLE llm_budget (
    world_id        TEXT PRIMARY KEY REFERENCES worlds(id) ON DELETE CASCADE,
    month           TEXT NOT NULL,
    spent_micro_inr INTEGER NOT NULL,
    cap_micro_inr   INTEGER
);
