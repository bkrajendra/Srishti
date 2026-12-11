/** Viewer-side sound settings. They belong to this browser, not to the world, so they live in localStorage. */
export interface SoundSettings {
  /** The viewer wants music on. It may still be waiting for a click because of autoplay rules. */
  playing: boolean;
  /** Slider position, 0..1. */
  volume: number;
  muted: boolean;
}

export const SOUND_STORAGE_KEY = "srishti.sound.v1";
export const DEFAULT_SOUND: SoundSettings = { playing: true, volume: 0.3, muted: false };

type KeyValueStore = Pick<Storage, "getItem" | "setItem">;

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/** Reads settings, falling back field by field so a corrupt or older entry never breaks the page. */
export function loadSound(store: KeyValueStore | undefined): SoundSettings {
  let raw: unknown;
  try {
    const text = store?.getItem(SOUND_STORAGE_KEY);
    raw = text ? JSON.parse(text) : undefined;
  } catch {
    raw = undefined;
  }
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  return {
    playing: typeof r.playing === "boolean" ? r.playing : DEFAULT_SOUND.playing,
    volume: typeof r.volume === "number" && Number.isFinite(r.volume) ? clamp01(r.volume) : DEFAULT_SOUND.volume,
    muted: typeof r.muted === "boolean" ? r.muted : DEFAULT_SOUND.muted,
  };
}

export function saveSound(store: KeyValueStore | undefined, s: SoundSettings): void {
  try {
    store?.setItem(SOUND_STORAGE_KEY, JSON.stringify(s));
  } catch {
    // Private mode or full storage: the setting just doesn't persist.
  }
}

/** Gain sent to the mixer. Squared so the slider feels even to the ear rather than bunched at the top. */
export function masterGain(s: SoundSettings): number {
  return s.muted ? 0 : clamp01(s.volume) ** 2;
}

/** Next playable track after `current`, skipping ones that failed to load; -1 when none can play. */
export function nextTrack(current: number, count: number, failed: ReadonlySet<number>): number {
  for (let step = 1; step <= count; step++) {
    const i = (current + step) % count;
    if (!failed.has(i)) return i;
  }
  return -1;
}

export interface Track {
  url: string;
  title: string;
}

/** Parses public/audio/music/playlist.json. Bad entries are dropped; paths can't leave the music folder. */
export function parsePlaylist(raw: unknown, baseUrl: string): Track[] {
  const list = raw && typeof raw === "object" ? (raw as { tracks?: unknown }).tracks : undefined;
  if (!Array.isArray(list)) return [];
  const out: Track[] = [];
  for (const t of list) {
    const file = t && typeof t === "object" ? (t as { file?: unknown }).file : undefined;
    if (typeof file !== "string" || !/^[\w.-]+\.(mp3|ogg|m4a|opus|wav)$/i.test(file)) continue;
    const title = (t as { title?: unknown }).title;
    out.push({ url: `${baseUrl}audio/music/${file}`, title: typeof title === "string" ? title : file });
  }
  return out;
}

/** Live notices: sounds and how many toasts stay on screen. Also per browser. */
export interface AlertSettings {
  sounds: boolean;
  /** Toasts shown at once at the bottom left; 0 hides them (banners still show). */
  maxToasts: number;
}

export const ALERT_STORAGE_KEY = "srishti.alerts.v1";
export const DEFAULT_ALERTS: AlertSettings = { sounds: true, maxToasts: 3 };
export const MAX_TOASTS_CHOICES = [0, 3, 4, 5] as const;

export function loadAlerts(store: KeyValueStore | undefined): AlertSettings {
  let raw: unknown;
  try {
    const text = store?.getItem(ALERT_STORAGE_KEY);
    raw = text ? JSON.parse(text) : undefined;
  } catch {
    raw = undefined;
  }
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const max = typeof r.maxToasts === "number" && (MAX_TOASTS_CHOICES as readonly number[]).includes(r.maxToasts) ? r.maxToasts : DEFAULT_ALERTS.maxToasts;
  return { sounds: typeof r.sounds === "boolean" ? r.sounds : DEFAULT_ALERTS.sounds, maxToasts: max };
}

export function saveAlerts(store: KeyValueStore | undefined, s: AlertSettings): void {
  try {
    store?.setItem(ALERT_STORAGE_KEY, JSON.stringify(s));
  } catch {
    // Not persisted; harmless.
  }
}

/**
 * Keeps alert sounds rare (docs/audio-plan.md section 8): one at a time, a cooldown per kind,
 * and at most `budget` in any `windowMs`. Higher priority (lower number) may cut in early.
 */
export class SoundGate {
  private last = new Map<string, number>();
  private recent: number[] = [];
  private busyUntil = 0;
  private busyPriority = 9;

  constructor(
    private readonly budget = 4,
    private readonly windowMs = 30_000,
  ) {}

  /** True if a sound of `kind` may start at `now` (ms); records it when it may. */
  admit(kind: string, now: number, opts: { priority: number; cooldownMs: number; lengthMs: number }): boolean {
    const last = this.last.get(kind);
    if (last !== undefined && now - last < opts.cooldownMs) return false;
    if (now < this.busyUntil && opts.priority >= this.busyPriority) return false;
    this.recent = this.recent.filter((t) => now - t < this.windowMs);
    if (this.recent.length >= this.budget && opts.priority > 1) return false;
    this.recent.push(now);
    this.last.set(kind, now);
    this.busyUntil = now + opts.lengthMs;
    this.busyPriority = opts.priority;
    return true;
  }
}
