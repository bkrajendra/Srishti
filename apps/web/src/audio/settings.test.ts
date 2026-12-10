import { describe, expect, it } from "vitest";
import { DEFAULT_SOUND, SOUND_STORAGE_KEY, loadSound, masterGain, nextTrack, parsePlaylist, saveSound } from "./settings";

function memoryStore(init: Record<string, string> = {}) {
  const m = new Map(Object.entries(init));
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
}

describe("sound settings", () => {
  it("defaults when nothing is stored or storage is missing", () => {
    expect(loadSound(memoryStore())).toEqual(DEFAULT_SOUND);
    expect(loadSound(undefined)).toEqual(DEFAULT_SOUND);
  });
  it("round-trips through storage", () => {
    const store = memoryStore();
    saveSound(store, { playing: false, volume: 0.6, muted: true });
    expect(loadSound(store)).toEqual({ playing: false, volume: 0.6, muted: true });
  });
  it("survives corrupt and out-of-range entries", () => {
    expect(loadSound(memoryStore({ [SOUND_STORAGE_KEY]: "{not json" }))).toEqual(DEFAULT_SOUND);
    const s = loadSound(memoryStore({ [SOUND_STORAGE_KEY]: JSON.stringify({ volume: 7, muted: "yes" }) }));
    expect(s).toEqual({ playing: DEFAULT_SOUND.playing, volume: 1, muted: false });
  });
  it("ignores a store that throws on write", () => {
    const store = { getItem: () => null, setItem: () => { throw new Error("quota"); } };
    expect(() => saveSound(store, DEFAULT_SOUND)).not.toThrow();
  });
});

describe("mixer", () => {
  it("mutes to zero and uses a squared curve", () => {
    expect(masterGain({ playing: true, volume: 0.5, muted: false })).toBeCloseTo(0.25);
    expect(masterGain({ playing: true, volume: 1, muted: true })).toBe(0);
  });
  it("cycles tracks and skips failed ones", () => {
    expect(nextTrack(0, 2, new Set())).toBe(1);
    expect(nextTrack(1, 2, new Set())).toBe(0);
    expect(nextTrack(0, 2, new Set([1]))).toBe(0);
    expect(nextTrack(0, 2, new Set([0, 1]))).toBe(-1);
    expect(nextTrack(0, 1, new Set())).toBe(0);
  });
});

describe("playlist", () => {
  it("keeps valid entries and rejects paths outside the music folder", () => {
    const tracks = parsePlaylist(
      { tracks: [{ file: "mus_bed_primordial_01.mp3", title: "Dawn" }, { file: "../secret.mp3" }, { file: 3 }, { file: "b.ogg" }] },
      "/",
    );
    expect(tracks).toEqual([
      { url: "/audio/music/mus_bed_primordial_01.mp3", title: "Dawn" },
      { url: "/audio/music/b.ogg", title: "b.ogg" },
    ]);
    expect(parsePlaylist(null, "/")).toEqual([]);
    expect(parsePlaylist({ tracks: "x" }, "/")).toEqual([]);
  });
});
