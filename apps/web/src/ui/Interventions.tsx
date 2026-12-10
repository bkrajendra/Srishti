import { useState } from "react";
import { ApiError, acts } from "../net/api";
import type { Intervention, Species } from "../net/protocol";
import { useUi } from "../state/store";

/**
 * Observer interventions. A world starts as a pure experiment (observer mode). Raising it to
 * nature mode is permanent and marks the world as influenced; every act is written to history.
 */
export function Interventions() {
  const status = useUi((s) => s.status);
  const selected = useUi((s) => s.selected);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  if (!status) return null;

  const run = async (fn: () => Promise<unknown>) => {
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof ApiError && e.status === 401 ? "Admin token required (set it under the clock controls)." : e instanceof Error ? e.message : String(e));
    }
  };
  const btn = "rounded px-2.5 py-1 text-sm bg-stone-800 hover:bg-stone-700 focus-visible:outline focus-visible:outline-2 focus-visible:outline-amber-300";

  if (status.intervention_mode === "observer") {
    return (
      <section aria-label="Interventions" className="space-y-1.5 text-sm">
        <p className="text-stone-400">
          Observer mode: this world is a pure experiment{status.influenced ? " (previously influenced)" : ""}.
        </p>
        {confirming ? (
          <div className="space-y-1.5">
            <p className="text-amber-200">Enable nature interventions? This cannot be undone and is recorded in history.</p>
            <div className="flex gap-1.5">
              <button className={`${btn} bg-amber-600 text-stone-950 hover:bg-amber-500`} onClick={() => run(async () => { await acts.raiseMode("nature"); setConfirming(false); })}>
                Enable
              </button>
              <button className={btn} onClick={() => setConfirming(false)}>
                Cancel
              </button>
            </div>
          </div>
        ) : (
          <button className={btn} onClick={() => setConfirming(true)}>
            Allow nature interventions…
          </button>
        )}
        {error && <p role="alert" className="text-rose-300">{error}</p>}
      </section>
    );
  }

  const act = (i: Intervention) => run(() => acts.intervene(i));
  const spot = async (): Promise<{ x: number; y: number } | null> => {
    if (selected === null) return null;
    const res = await fetch(`/v1/world/entities/${selected}`);
    if (!res.ok) return null;
    const e = (await res.json()) as { position: { x: number; y: number } };
    return e.position;
  };
  const herd = (species: Species) =>
    run(async () => {
      const p = await spot();
      if (!p) throw new Error("Select someone or something on land first; the herd arrives there.");
      await acts.intervene({ act: "spawn_animals", species, count: 3, x: p.x, y: p.y });
    });

  return (
    <section aria-label="Interventions" className="space-y-1.5">
      <h2 className="text-sm font-semibold text-stone-300">
        Nature interventions <span className="font-normal text-rose-300">· world influenced</span>
      </h2>
      <div className="flex flex-wrap gap-1.5">
        <button className={btn} onClick={() => act({ act: "drought", days: 10 })}>
          Drought 10 d
        </button>
        <button className={btn} onClick={() => act({ act: "bounty", days: 10 })}>
          Bounty 10 d
        </button>
        <button className={btn} onClick={() => herd("deer")} title="Three deer arrive near the selected entity">
          Deer herd
        </button>
        <button className={btn} onClick={() => herd("rabbit")} title="Three rabbits arrive near the selected entity">
          Rabbits
        </button>
      </div>
      {error && <p role="alert" className="text-sm text-rose-300">{error}</p>}
    </section>
  );
}
