import type { CognitionStatus } from "../net/protocol";
import { useUi } from "../state/store";
import { clock, rupees, speedLabel } from "./format";

/** Connection state and world state are shown separately: a lost viewer is not a stopped world. */
export function StatusBar() {
  const connection = useUi((s) => s.connection);
  const status = useUi((s) => s.status);

  const conn =
    connection.kind === "connected"
      ? { text: "Viewer connected", cls: "bg-emerald-500" }
      : connection.kind === "connecting"
        ? { text: connection.attempt ? `Reconnecting (try ${connection.attempt + 1})` : "Connecting", cls: "bg-amber-400" }
        : { text: `Viewer offline, retrying in ${Math.ceil(connection.retryInMs / 1000)} s`, cls: "bg-rose-500" };

  return (
    <header className="flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-stone-800 bg-stone-900/90 px-4 py-2 text-sm">
      <span className="font-semibold tracking-wide text-amber-200">Srishti</span>
      <span className="flex items-center gap-2" data-testid="connection">
        <span className={`inline-block h-2.5 w-2.5 rounded-full ${conn.cls}`} aria-hidden />
        {conn.text}
      </span>
      {status && (
        <>
          <span data-testid="world-state">
            World {status.name}:{" "}
            <strong className={status.paused ? "text-amber-300" : "text-emerald-300"}>
              {status.paused ? "paused" : `running at ${speedLabel(status.speed, status.max_speed)}`}
            </strong>
          </span>
          <span data-testid="world-time">
            {status.season && (
              <span data-testid="world-season">
                Year {(status.year ?? 0) + 1}, {status.season}
                {" · "}
              </span>
            )}
            Day {status.day + 1}, {clock(status.minute_of_day)} {status.is_daylight ? "☀" : "☾"}
          </span>
          <span className="text-stone-400" data-testid="world-tick">
            tick {status.tick.toLocaleString("en-IN")} · {status.measured_ticks_per_second} ticks/s
          </span>
          <span className="text-stone-400">
            Saved: {status.durability.state}
            {status.durability.last_checkpoint_tick !== null && ` @ ${status.durability.last_checkpoint_tick.toLocaleString("en-IN")}`} ({status.durability.backend})
          </span>
          {status.cognition?.enabled && (
            <span className="text-stone-400" data-testid="cognition" title={`${status.cognition.rejected} refused, ${status.cognition.failed} failed, ${status.cognition.skipped} skipped; ${status.cognition.tokens_today.toLocaleString("en-IN")} tokens today`}>
              Minds: {status.cognition.in_flight} thinking, {status.cognition.waiting} waiting, {status.cognition.accepted.toLocaleString("en-IN")} choices ({status.cognition.default_model})
            </span>
          )}
          {status.cognition?.enabled && ((status.cognition.spent_month_inr ?? 0) > 0 || (status.cognition.monthly_cap_inr ?? 0) > 0) && (
            <span className={spendClass(status.cognition)} data-testid="llm-spend" title="Spend on priced models this month (UTC). At the cap only free models still run.">
              {rupees(status.cognition.spent_month_inr ?? 0)}
              {(status.cognition.monthly_cap_inr ?? 0) > 0 && ` of ${rupees(status.cognition.monthly_cap_inr ?? 0)}`} this month
            </span>
          )}
          {status.notice && <span className="text-rose-300">{status.notice}</span>}
        </>
      )}
    </header>
  );
}

function spendClass(c: CognitionStatus): string {
  const cap = c.monthly_cap_inr ?? 0;
  const spent = c.spent_month_inr ?? 0;
  if (cap > 0 && spent >= cap) return "text-rose-300";
  if (cap > 0 && spent >= 0.8 * cap) return "text-amber-300";
  return "text-stone-400";
}
