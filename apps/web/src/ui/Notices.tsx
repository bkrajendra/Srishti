import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { alertSounds } from "../audio/alerts";
import { useUi, type ShownAlert } from "../state/store";
import { controller } from "../world3d/controller";
import type { AlertKind } from "./alerts";

const TOAST_MS = 7000;
const BANNER_MS = 5500;

const ICON: Record<AlertKind, string> = {
  dawn: "🌅",
  night: "🌙",
  season: "🍃",
  achievement: "⭐",
  chronicle: "📜",
  loss: "🕯️",
  milestone: "🎉",
};

const ACCENT: Record<AlertKind, string> = {
  dawn: "border-l-amber-300",
  night: "border-l-indigo-400",
  season: "border-l-lime-400",
  achievement: "border-l-yellow-400",
  chronicle: "border-l-stone-400",
  loss: "border-l-slate-500",
  milestone: "border-l-amber-500",
};

function pick(a: ShownAlert) {
  if (a.subject === undefined) return;
  useUi.getState().select(a.subject);
  controller.focus(a.subject);
}

/** Runs `done` after `ms`, paused while `paused` is true. */
function useLifetime(ms: number, paused: boolean, done: () => void) {
  const left = useRef(ms);
  const doneRef = useRef(done);
  doneRef.current = done;
  useEffect(() => {
    if (paused) return;
    const started = performance.now();
    const t = window.setTimeout(() => doneRef.current(), left.current);
    return () => {
      window.clearTimeout(t);
      left.current = Math.max(800, left.current - (performance.now() - started));
    };
  }, [paused]);
}

function Toast({ a }: { a: ShownAlert }) {
  const dismiss = useUi((s) => s.dismissToast);
  const [hover, setHover] = useState(false);
  useLifetime(TOAST_MS, hover, () => dismiss(a.id));
  const clickable = a.subject !== undefined;
  return (
    <li
      className={`srishti-toast pointer-events-auto flex max-w-sm items-start gap-2 rounded-md border-l-4 ${ACCENT[a.kind]} bg-stone-900/90 px-3 py-2 text-sm text-stone-100 shadow-lg ring-1 ring-black/40 backdrop-blur-sm ${clickable ? "cursor-pointer hover:bg-stone-800/95" : ""}`}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onClick={() => pick(a)}
      title={clickable ? "Click to select and look" : undefined}
      data-testid="toast"
      data-kind={a.kind}
    >
      <span aria-hidden className="leading-5">
        {ICON[a.kind]}
      </span>
      <span className="min-w-0 flex-1 leading-5">{a.text}</span>
      <button
        className="-mr-1 rounded px-1 text-stone-500 hover:text-stone-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-amber-300"
        onClick={(ev) => {
          ev.stopPropagation();
          dismiss(a.id);
        }}
        aria-label="Dismiss"
      >
        ×
      </button>
    </li>
  );
}

function Banner({ a }: { a: ShownAlert }) {
  const dismiss = useUi((s) => s.dismissBanner);
  const [hover, setHover] = useState(false);
  useLifetime(BANNER_MS, hover, () => dismiss(a.id));
  return (
    <div className="pointer-events-none absolute inset-x-0 top-[18%] flex justify-center px-4" role="status" aria-live="polite">
      <button
        className="srishti-banner pointer-events-auto max-w-xl rounded-xl border border-amber-400/60 bg-gradient-to-b from-stone-900/95 to-stone-950/95 px-8 py-4 text-center shadow-2xl shadow-amber-500/20 focus-visible:outline focus-visible:outline-2 focus-visible:outline-amber-300"
        onMouseEnter={() => setHover(true)}
        onMouseLeave={() => setHover(false)}
        onClick={() => {
          pick(a);
          dismiss(a.id);
        }}
        data-testid="banner"
      >
        <div className="text-xs font-semibold uppercase tracking-[0.3em] text-amber-300/90">✦ {a.title ?? "Milestone"} ✦</div>
        <div className="mt-1.5 text-lg font-semibold leading-snug text-stone-50">{a.text}</div>
      </button>
    </div>
  );
}

/** Live notices over the world view: toasts at the bottom left, the newest at the bottom, and a centred banner for world milestones. */
export function Notices() {
  const toasts = useUi((s) => s.toasts);
  const banner = useUi((s) => s.banners[0]);
  const { maxToasts } = useSyncExternalStore(alertSounds.subscribe, alertSounds.getSnapshot);
  // Older toasts beyond the limit go for good rather than coming back when a newer one leaves.
  useEffect(() => {
    const extra = toasts.length - maxToasts;
    if (extra > 0) for (const t of toasts.slice(0, extra)) useUi.getState().dismissToast(t.id);
  }, [toasts, maxToasts]);
  const shown = maxToasts > 0 ? toasts.slice(-maxToasts) : [];
  return (
    <>
      {banner && <Banner key={banner.id} a={banner} />}
      <ol className="pointer-events-none absolute bottom-3 left-3 flex flex-col gap-1.5" aria-live="polite" aria-label="Live notices" data-testid="toasts">
        {shown.map((a) => (
          <Toast key={a.id} a={a} />
        ))}
      </ol>
    </>
  );
}

declare global {
  interface Window {
    /** Test and console hook: show a notice as if it came from the world. */
    __srishtiNotices?: { push: (a: import("./alerts").Alert) => boolean; state: () => { toasts: number; banners: number } };
  }
}
if (typeof window !== "undefined") {
  window.__srishtiNotices = {
    push: (a) => useUi.getState().pushAlert(a),
    state: () => ({ toasts: useUi.getState().toasts.length, banners: useUi.getState().banners.length }),
  };
}
