import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { ApiError, assignModel, fetchModels } from "../net/api";
import type { EntityId, SocialState, WorldStatus } from "../net/protocol";
import { GOAL_NAMES, TRIGGER_NAMES } from "./narrate";

/** A person's latest deliberation and the model that thinks for them. */
export function Mind({
  id,
  social,
  status,
  who,
}: {
  id: EntityId;
  social: SocialState;
  status: WorldStatus;
  who: (id: EntityId) => string;
}) {
  const qc = useQueryClient();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { data: registry } = useQuery({ queryKey: ["models"], queryFn: fetchModels, staleTime: 30_000, retry: false });
  const t = social.thought;
  const day = (tick: number) => Math.floor(tick / status.ticks_per_day);

  async function choose(value: string) {
    setBusy(true);
    setError(null);
    try {
      await assignModel(id, value === "" ? null : value);
      await qc.invalidateQueries({ queryKey: ["entity", id] });
    } catch (e) {
      setError(e instanceof ApiError && e.status === 401 ? "Admin token required (set it under the clock controls)." : e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-1" data-testid="mind">
      <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-500">Mind</h3>
      {t ? (
        <p className="text-xs text-stone-300" data-testid="thought">
          Day {day(t.tick)}, {TRIGGER_NAMES[t.trigger]}:{" "}
          {t.accepted ? (
            <>
              chose to {GOAL_NAMES[t.goal ?? "be_with_people"]}
              {t.target !== undefined && <> ({who(t.target)})</>}. <span className="italic text-amber-100">“{t.text}”</span>
            </>
          ) : (
            <span className="text-stone-400">thought it over, but {t.text}</span>
          )}{" "}
          <span className="text-stone-500">({t.model})</span>
        </p>
      ) : (
        <p className="text-xs text-stone-500">Has not stopped to think yet; lives by habit.</p>
      )}
      {registry && (
        <label className="flex items-center gap-2 text-xs text-stone-400">
          Thinks with
          <select
            className="rounded bg-stone-800 px-1 py-0.5 text-stone-200"
            data-testid="model-select"
            value={social.model ?? ""}
            disabled={busy}
            onChange={(e) => void choose(e.target.value)}
          >
            <option value="">world default ({registry.default_model})</option>
            {registry.models.map((m) => (
              <option key={m.id} value={m.id} disabled={!m.available} title={m.reason}>
                {m.id} ({m.provider}{m.available ? "" : ", unavailable"})
              </option>
            ))}
          </select>
        </label>
      )}
      {error && <p className="text-xs text-red-300">{error}</p>}
    </div>
  );
}
