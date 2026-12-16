import { useEffect, useRef, useState } from "react";
import type { CognitionStatus } from "../../net/protocol";
import { useUi } from "../../state/store";
import { clock, rupees, speedLabel } from "../format";
import { Icon } from "./Icon";

const BACKEND_NAMES: Record<string, string> = { sqlite: "SQLite", postgres: "PostgreSQL", memory: "Memory" };
const SEASON_TITLE: Record<string, string> = { spring: "Spring", summer: "Summer", autumn: "Autumn", winter: "Winter" };

/** Top left: the world, its time and pace. Connection and world state are shown apart: a lost viewer is not a stopped world. */
export function WorldPill() {
  const connection = useUi((s) => s.connection);
  const status = useUi((s) => s.status);

  const conn =
    connection.kind === "connected"
      ? { short: "Live", text: "Viewer connected", dot: "bg-emerald-400" }
      : connection.kind === "connecting"
        ? { short: "Connecting", text: connection.attempt ? `Reconnecting (try ${connection.attempt + 1})` : "Connecting", dot: "bg-amber-300" }
        : { short: `Offline · ${Math.ceil(connection.retryInMs / 1000)} s`, text: `Viewer offline, retrying in ${Math.ceil(connection.retryInMs / 1000)} s`, dot: "bg-rose-400" };

  return (
    <div className="glass shell-fade from-top pointer-events-auto flex h-14 items-center gap-1.5 rounded-full py-1.5 pr-2 pl-4 text-sm">
      <span className="flex items-center gap-2 pr-2 text-[1.05rem] font-semibold tracking-wide">
        <Icon name="sprout" size={22} className="text-[var(--accent)]" />
        Srishti
      </span>
      <span className="glass-chip flex items-center gap-2 rounded-full px-3 py-1.5 text-xs font-medium uppercase tracking-wider" data-testid="connection" title={conn.text} role="status">
        <span className={`inline-block h-2 w-2 rounded-full ${conn.dot}`} aria-hidden />
        <span aria-hidden>{conn.short}</span>
        <span className="sr-only">{conn.text}</span>
      </span>
      {status && connection.kind === "connected" && (
        <span
          className="glass-chip flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium tabular-nums"
          data-testid="watching"
          data-count={status.observers}
          title="Open live viewers on this world, counting each browser tab or client once"
        >
          <Icon name="eye" size={14} />
          <span aria-hidden>{status.observers.toLocaleString("en-IN")}</span>
          <span className="sr-only">
            {status.observers} {status.observers === 1 ? "viewer" : "viewers"} watching live
          </span>
        </span>
      )}
      {status && (
        <>
          <span className="max-w-[14rem] truncate px-3 font-medium" title={`World ${status.name}, seed ${status.seed}`}>
            {status.name}
          </span>
          <span className="h-5 w-px bg-white/20" aria-hidden />
          <span className="flex items-center gap-2 px-3 tabular-nums" data-testid="world-time">
            {status.season && (
              <span data-testid="world-season">
                Year {(status.year ?? 0) + 1} · {SEASON_TITLE[status.season] ?? status.season} ·{" "}
              </span>
            )}
            Day {status.day + 1}, {clock(status.minute_of_day)}
            <Icon name={status.is_daylight ? "sun" : "moon"} size={16} className={status.is_daylight ? "text-[var(--accent)]" : "text-indigo-200"} label={status.is_daylight ? "day" : "night"} />
          </span>
          <span
            className={`flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold ${status.paused ? "accent" : "glass-chip"}`}
            data-testid="world-state"
            title={status.paused ? "The world is paused" : `Running at ${speedLabel(status.speed, status.max_speed)}`}
          >
            <Icon name={status.paused ? "pause" : "play"} size={13} />
            <span aria-hidden>{status.paused ? "Paused" : speedLabel(status.speed, status.max_speed)}</span>
            <span className="sr-only">World {status.name}: {status.paused ? "paused" : `running at ${speedLabel(status.speed, status.max_speed)}`}</span>
          </span>
        </>
      )}
    </div>
  );
}

/** Top right: minds, storage and spend at a glance; the rest of the world's vitals behind "more". */
export function SystemPill() {
  const status = useUi((s) => s.status);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: PointerEvent | KeyboardEvent) => {
      if (e instanceof KeyboardEvent ? e.key === "Escape" : !ref.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", close);
    };
  }, [open]);
  if (!status) return null;
  const c = status.cognition;
  const d = status.durability;
  const saveTone = d.state === "failed" ? "text-rose-300" : d.state === "degraded" ? "text-amber-300" : "";
  const showSpend = c?.enabled && ((c.spent_month_inr ?? 0) > 0 || (c.monthly_cap_inr ?? 0) > 0);

  return (
    <div ref={ref} className="glass shell-fade from-top pointer-events-auto relative flex h-14 items-center gap-1.5 rounded-full p-1.5 text-sm">
      {c?.enabled && (
        <span
          className="glass-chip flex items-center gap-2 rounded-full px-3.5 py-2"
          data-testid="cognition"
          title={`${c.in_flight} thinking, ${c.waiting} waiting, ${c.accepted.toLocaleString("en-IN")} choices (${c.default_model}); ${c.rejected} refused, ${c.failed} failed, ${c.skipped} skipped; ${c.tokens_today.toLocaleString("en-IN")} tokens today`}
        >
          <Icon name="brain" size={18} />
          <span aria-hidden className="tabular-nums">
            Minds {c.in_flight}/{c.in_flight + c.waiting}
          </span>
          <span className="sr-only">
            Minds: {c.in_flight} thinking, {c.waiting} waiting, {c.accepted} choices ({c.default_model})
          </span>
        </span>
      )}
      {showSpend && c && (
        <span className={`glass-chip rounded-full px-3.5 py-2 tabular-nums ${spendClass(c)}`} data-testid="llm-spend" title="Spend on priced models this month (UTC). At the cap only free models still run.">
          {rupees(c.spent_month_inr ?? 0)}
          {(c.monthly_cap_inr ?? 0) > 0 && ` / ${rupees(c.monthly_cap_inr ?? 0)}`}
        </span>
      )}
      <span className={`glass-chip flex items-center gap-2 rounded-full px-3.5 py-2 ${saveTone}`} title={`Saved: ${d.state}${d.last_checkpoint_tick !== null ? ` at tick ${d.last_checkpoint_tick.toLocaleString("en-IN")}` : ""}${d.last_error ? ` (${d.last_error})` : ""}`}>
        <Icon name="db" size={17} />
        <span>{BACKEND_NAMES[d.backend] ?? d.backend}</span>
        <span className="sr-only">, saved: {d.state}</span>
      </span>
      <button
        className="glass-chip grid h-10 w-10 place-items-center rounded-full"
        aria-label="World details"
        aria-expanded={open}
        aria-controls="world-details"
        onClick={() => setOpen((o) => !o)}
      >
        <Icon name="more" size={22} />
      </button>
      <div
        id="world-details"
        hidden={!open}
        className="glass glass-strong shell-pop absolute top-[calc(100%+0.6rem)] right-0 w-72 rounded-3xl p-4 text-xs"
      >
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5">
          <dt className="text-stone-300">Tick</dt>
          <dd className="tabular-nums" data-testid="world-tick">
            {status.tick.toLocaleString("en-IN")} · {status.measured_ticks_per_second} ticks/s
          </dd>
          <dt className="text-stone-300">Saved</dt>
          <dd>
            {d.state}
            {d.last_checkpoint_tick !== null && ` @ ${d.last_checkpoint_tick.toLocaleString("en-IN")}`} ({d.backend})
          </dd>
          <dt className="text-stone-300">Seed</dt>
          <dd className="tabular-nums">{status.seed}</dd>
          <dt className="text-stone-300">Simulation</dt>
          <dd>v{status.sim_version}</dd>
          <dt className="text-stone-300">Watching</dt>
          <dd>
            {status.observers} viewer{status.observers === 1 ? "" : "s"}
          </dd>
          {status.dropped_ticks > 0 && (
            <>
              <dt className="text-stone-300">Dropped</dt>
              <dd>{status.dropped_ticks.toLocaleString("en-IN")} ticks (host could not keep up)</dd>
            </>
          )}
          {c?.enabled && (
            <>
              <dt className="text-stone-300">Minds</dt>
              <dd>
                {c.accepted.toLocaleString("en-IN")} choices, {c.rejected} refused, {c.failed} failed · {c.tokens_today.toLocaleString("en-IN")} tokens today
              </dd>
            </>
          )}
        </dl>
      </div>
    </div>
  );
}

/** A host notice (e.g. a failed save) under the top bar. */
export function HostNotice() {
  const notice = useUi((s) => s.status?.notice);
  if (!notice) return null;
  return (
    <p role="alert" className="glass pointer-events-auto mx-auto mt-2 w-fit max-w-xl rounded-full px-4 py-2 text-sm text-rose-200">
      {notice}
    </p>
  );
}

function spendClass(c: CognitionStatus): string {
  const cap = c.monthly_cap_inr ?? 0;
  const spent = c.spent_month_inr ?? 0;
  if (cap > 0 && spent >= cap) return "text-rose-300";
  if (cap > 0 && spent >= 0.8 * cap) return "text-amber-300";
  return "";
}
