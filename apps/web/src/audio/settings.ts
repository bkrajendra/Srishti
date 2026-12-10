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
