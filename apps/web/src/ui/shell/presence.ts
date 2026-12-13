import { useEffect, useState, useSyncExternalStore } from "react";

/**
 * How present the viewer is. `awake`: panels shown. `asleep`: the pointer has rested over the
 * world for a while, so ambient panels fade (an open flyout and the inspector stay). `away`: the
 * pointer left the window or it lost focus, so every panel fades. Any movement wakes it.
 */
export type Presence = "awake" | "asleep" | "away";

const KEY = "srishti.shell.v1";
export interface ShellSettings {
  /** Fade panels when the viewer is idle or away. */
  autoHide: boolean;
  /** Seconds of stillness before ambient panels fade. */
  idleSecs: number;
}
const DEFAULTS: ShellSettings = { autoHide: true, idleSecs: 4 };

function load(): ShellSettings {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return DEFAULTS;
    const v = JSON.parse(raw) as Partial<ShellSettings>;
    return {
      autoHide: typeof v.autoHide === "boolean" ? v.autoHide : DEFAULTS.autoHide,
      idleSecs: typeof v.idleSecs === "number" && v.idleSecs >= 1 && v.idleSecs <= 60 ? v.idleSecs : DEFAULTS.idleSecs,
    };
  } catch {
    return DEFAULTS;
  }
}

let settings = typeof localStorage === "undefined" ? DEFAULTS : load();
const listeners = new Set<() => void>();

export const shellSettings = {
  get: () => settings,
  subscribe: (fn: () => void) => {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },
  update: (patch: Partial<ShellSettings>) => {
    settings = { ...settings, ...patch };
    try {
      localStorage.setItem(KEY, JSON.stringify(settings));
    } catch {
      // Private mode or full storage: the setting lasts for this visit only.
    }
    for (const fn of listeners) fn();
  },
};

export function useShellSettings(): ShellSettings {
  return useSyncExternalStore(shellSettings.subscribe, shellSettings.get, shellSettings.get);
}

/** Pure state step, exported for tests. */
export function nextPresence(
  current: Presence,
  event: "activity" | "idle" | "leave" | "blur",
  autoHide: boolean,
): Presence {
  if (!autoHide || event === "activity") return "awake";
  if (event === "idle") return current === "away" ? "away" : "asleep";
  return "away";
}

export function usePresence(): Presence {
  const { autoHide, idleSecs } = useShellSettings();
  const [presence, setPresence] = useState<Presence>("awake");

  useEffect(() => {
    let timer = 0;
    const step = (e: "activity" | "idle" | "leave" | "blur") => setPresence((p) => nextPresence(p, e, autoHide));
    const arm = () => {
      window.clearTimeout(timer);
      if (autoHide) timer = window.setTimeout(() => step("idle"), idleSecs * 1000);
    };
    const wake = () => {
      step("activity");
      arm();
    };
    const out = (e: MouseEvent) => {
      if (!e.relatedTarget) {
        window.clearTimeout(timer);
        step("leave");
      }
    };
    const blur = () => {
      window.clearTimeout(timer);
      step("blur");
    };
    const opts = { passive: true } as const;
    window.addEventListener("pointermove", wake, opts);
    window.addEventListener("pointerdown", wake, opts);
    window.addEventListener("wheel", wake, opts);
    window.addEventListener("keydown", wake);
    window.addEventListener("focus", wake);
    document.addEventListener("mouseout", out);
    window.addEventListener("blur", blur);
    wake();
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("pointermove", wake);
      window.removeEventListener("pointerdown", wake);
      window.removeEventListener("wheel", wake);
      window.removeEventListener("keydown", wake);
      window.removeEventListener("focus", wake);
      document.removeEventListener("mouseout", out);
      window.removeEventListener("blur", blur);
    };
  }, [autoHide, idleSecs]);

  return presence;
}
