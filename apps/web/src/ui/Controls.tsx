import { useState } from "react";
import { ApiError, control, getToken, setToken } from "../net/api";
import { useUi } from "../state/store";

const SPEEDS = [0.1, 1, 10, 100, 1000];

/** Sends clock commands to the host. Nothing here changes time locally. */
export function Controls() {
  const status = useUi((s) => s.status);
  const [error, setError] = useState<string | null>(null);
  const [needToken, setNeedToken] = useState(false);
  const [token, setTokenInput] = useState(getToken());

  const run = async (fn: () => Promise<unknown>) => {
    setError(null);
    try {
      await fn();
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) setNeedToken(true);
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  if (!status) return null;
  const btn = "rounded px-2.5 py-1 text-sm bg-stone-800 hover:bg-stone-700 disabled:opacity-40 focus-visible:outline focus-visible:outline-2 focus-visible:outline-amber-300";
  const active = "bg-amber-600 hover:bg-amber-500 text-stone-950";

  return (
    <section className="space-y-2" aria-label="World clock controls">
      <div className="flex flex-wrap gap-1.5">
        {status.paused ? (
          <button className={`${btn} ${active}`} onClick={() => run(control.resume)}>
            Resume
          </button>
        ) : (
          <button className={btn} onClick={() => run(control.pause)}>
            Pause
          </button>
        )}
        <button className={btn} disabled={!status.paused} onClick={() => run(() => control.step(60))} title="Advance one simulated hour">
          Step 1 h
        </button>
        <button className={btn} onClick={() => run(control.checkpoint)} title="Save a checkpoint now">
          Save
        </button>
      </div>
      <div className="flex flex-wrap gap-1.5" role="group" aria-label="Speed">
        {SPEEDS.map((s) => (
          <button
            key={s}
            className={`${btn} ${!status.max_speed && status.speed === s ? active : ""}`}
            onClick={() => run(() => control.speed(s))}
          >
            {s}x
          </button>
        ))}
        <button className={`${btn} ${status.max_speed ? active : ""}`} onClick={() => run(control.maxSpeed)}>
          Max
        </button>
      </div>
      {needToken && (
        <form
          className="flex gap-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            setToken(token);
            setNeedToken(false);
            setError(null);
          }}
        >
          <input
            type="password"
            className="min-w-0 flex-1 rounded bg-stone-800 px-2 py-1 text-sm"
            placeholder="Admin token"
            aria-label="Admin token"
            value={token}
            onChange={(e) => setTokenInput(e.target.value)}
          />
          <button className={btn} type="submit">
            Use
          </button>
        </form>
      )}
      {error && (
        <p role="alert" className="text-sm text-rose-300">
          {error}
        </p>
      )}
    </section>
  );
}
