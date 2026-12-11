import { useState } from "react";
import { ApiError, setSpendCap } from "../net/api";
import { useUi } from "../state/store";
import { rupees } from "./format";

/**
 * Model spend this month, the cap, the fallback order and models resting after failures.
 * Anyone can see it; changing the cap needs the admin token.
 */
export function Spend() {
  const c = useUi((s) => s.status?.cognition);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (!c?.enabled) return null;
  const cap = c.monthly_cap_inr ?? 0;
  const spent = c.spent_month_inr ?? 0;
  const resting = (c.models ?? []).filter((m) => m.resting_secs > 0);

  async function apply(value: number | null) {
    setBusy(true);
    setError(null);
    try {
      await setSpendCap(value);
      setDraft("");
    } catch (e) {
      setError(e instanceof ApiError && e.status === 401 ? "Admin token required (set it under the clock controls)." : e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  function submit(e: React.FormEvent) {
    e.preventDefault();
    const v = Number(draft);
    if (draft.trim() === "" || !Number.isFinite(v) || v < 0) {
      setError("Enter an amount in ₹, or 0 for no cap.");
      return;
    }
    void apply(v);
  }

  return (
    <section aria-label="Model spend" className="space-y-1 text-xs" data-testid="spend">
      <h3 className="text-sm font-semibold text-stone-300">Model spend</h3>
      <p className="text-stone-300">
        {rupees(spent)} {cap > 0 ? `of ${rupees(cap)}` : "(no cap)"} in {c.month || "this month"} (UTC)
        <span className="text-stone-500"> · cap from {c.cap_source === "admin" ? "admin" : "config"}</span>
      </p>
      {cap > 0 && spent >= cap && <p className="text-rose-300">Cap reached: priced models are skipped; free models still run.</p>}
      {(c.fallback ?? []).length > 0 && <p className="text-stone-400">Fallback order: {(c.fallback ?? []).join(" → ")}</p>}
      {resting.length > 0 && (
        <ul className="text-amber-300" data-testid="resting-models">
          {resting.map((m) => (
            <li key={m.id} title={m.last_failure}>
              {m.id} resting {m.resting_secs}s after {m.strikes} failure{m.strikes === 1 ? "" : "s"}
            </li>
          ))}
        </ul>
      )}
      <form className="flex items-center gap-1" onSubmit={submit}>
        <label className="text-stone-400" htmlFor="spend-cap">
          Cap ₹
        </label>
        <input
          id="spend-cap"
          className="w-20 rounded bg-stone-800 px-1 py-0.5 text-stone-200"
          inputMode="decimal"
          placeholder={cap > 0 ? String(cap) : "none"}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <button className="rounded bg-stone-800 px-2 py-0.5 hover:bg-stone-700" disabled={busy} type="submit">
          Set
        </button>
        {c.cap_source === "admin" && (
          <button className="rounded bg-stone-800 px-2 py-0.5 hover:bg-stone-700" disabled={busy} type="button" onClick={() => void apply(null)}>
            Use config
          </button>
        )}
      </form>
      {error && <p className="text-red-300">{error}</p>}
    </section>
  );
}
