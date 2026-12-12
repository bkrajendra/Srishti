import { useState } from "react";
import { ApiError, setPopulationLimits } from "../net/api";
import { useUi } from "../state/store";

/**
 * Population ceilings. Anyone can see them; changing them needs the admin token. Births
 * stop at the human limit; lowering it removes nobody.
 */
export function Limits() {
  const s = useUi((st) => st.status);
  const [humans, setHumans] = useState("");
  const [animals, setAnimals] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (!s?.max_humans) return null;
  const living = s.humans;
  const animalsLiving = Object.values(s.animals).reduce((a, b) => a + b, 0);
  const c = s.cognition;

  function parse(v: string): number | undefined | null {
    if (v.trim() === "") return undefined;
    const n = Number(v);
    return Number.isInteger(n) && n > 0 ? n : null;
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    const h = parse(humans);
    const a = parse(animals);
    if (h === null || a === null || (h === undefined && a === undefined)) {
      setError("Enter whole numbers above 0; people and animals together at most 5,000.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await setPopulationLimits({ max_humans: h, max_animals: a });
      setHumans("");
      setAnimals("");
    } catch (err) {
      setError(
        err instanceof ApiError && err.status === 401
          ? "Admin token required (set it under the clock controls)."
          : err instanceof Error
            ? err.message
            : String(err),
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <section aria-label="Population limits" className="space-y-1 text-xs" data-testid="limits">
      <h3 className="text-sm font-semibold text-stone-300">Population limits</h3>
      <p className="text-stone-300">
        People {living} of {s.max_humans} · animals {animalsLiving} of {s.max_animals}
      </p>
      {living >= s.max_humans && <p className="text-amber-300">At the limit: no new births until someone dies or it is raised.</p>}
      {c?.enabled && (c.daily_ceiling ?? 0) > 0 && (
        <p className="text-stone-400">
          Deliberations today {c.thoughts_today ?? 0} of {c.daily_ceiling}
          {(c.held_back ?? 0) > 0 && <span> · {c.held_back} routine held back</span>}
        </p>
      )}
      <form className="flex items-center gap-1" onSubmit={submit}>
        <label className="text-stone-400" htmlFor="max-humans">
          People
        </label>
        <input
          id="max-humans"
          className="w-14 rounded bg-stone-800 px-1 py-0.5 text-stone-200"
          inputMode="numeric"
          placeholder={String(s.max_humans)}
          value={humans}
          onChange={(e) => setHumans(e.target.value)}
        />
        <label className="text-stone-400" htmlFor="max-animals">
          Animals
        </label>
        <input
          id="max-animals"
          className="w-14 rounded bg-stone-800 px-1 py-0.5 text-stone-200"
          inputMode="numeric"
          placeholder={String(s.max_animals)}
          value={animals}
          onChange={(e) => setAnimals(e.target.value)}
        />
        <button className="rounded bg-stone-800 px-2 py-0.5 hover:bg-stone-700" disabled={busy} type="submit">
          Set
        </button>
      </form>
      {error && <p className="text-red-300">{error}</p>}
    </section>
  );
}
