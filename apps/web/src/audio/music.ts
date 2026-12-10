import { loadSound, masterGain, nextTrack, parsePlaylist, saveSound, type SoundSettings, type Track } from "./settings";

/**
 * Background music beds are static files listed in public/audio/music/playlist.json
 * (served from dist by the host's web_dir). They are streamed, never bundled.
 * See docs/audio-plan.md for naming and loudness targets.
 */
const BASE = import.meta.env.BASE_URL;

/** Seconds of overlap when one bed hands over to the next. */
const CROSSFADE_S = 6;
/** Fade used for play, stop and volume changes. */
const FADE_S = 0.8;

export type MusicStatus =
  | "stopped"
  /** Wants to play, but the browser needs a click or key press first. */
  | "blocked"
  | "playing"
  /** No track could be loaded. */
  | "unavailable"
  /** Reading the playlist. */
  | "loading";

export interface MusicSnapshot {
  settings: SoundSettings;
  status: MusicStatus;
}

interface Deck {
  el: HTMLAudioElement;
  gain: GainNode;
  track: number;
}

const storage = (): Storage | undefined => {
  try {
    return globalThis.localStorage;
  } catch {
    return undefined;
  }
};

class MusicPlayer {
  private snap: MusicSnapshot;
  private listeners = new Set<() => void>();
  private ctx?: AudioContext;
  private master?: GainNode;
  private decks?: [Deck, Deck];
  private active: 0 | 1 = 0;
  private fading = false;
  private failed = new Set<number>();
  private gestureArmed = false;
  private started = false;
  private tracks: Track[] = [];
  private playlist?: Promise<void>;

  constructor() {
    this.snap = { settings: loadSound(storage()), status: "stopped" };
  }

  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  };

  getSnapshot = () => this.snap;

  /** Called once by the app. Honours the saved choice; the browser may still hold it until the first click. */
  init() {
    if (this.started) return;
    this.started = true;
    if (this.snap.settings.playing) void this.play();
  }

  /** Diagnostics for tests and the console. */
  debug() {
    const d = this.decks?.[this.active];
    return {
      status: this.snap.status,
      context: this.ctx?.state ?? "none",
      tracks: this.tracks.length,
      src: d?.el.currentSrc ?? "",
      time: d?.el.currentTime ?? 0,
      paused: d?.el.paused ?? true,
      gain: this.master?.gain.value ?? 0,
    };
  }

  /** Test hook: jump the playing bed to `seconds` before its end, to exercise the crossfade. */
  debugSeekFromEnd(seconds: number) {
    const el = this.decks?.[this.active].el;
    if (el && Number.isFinite(el.duration)) el.currentTime = Math.max(0, el.duration - seconds);
  }

  private loadPlaylist(): Promise<void> {
    this.playlist ??= fetch(`${BASE}audio/music/playlist.json`, { cache: "no-cache" })
      .then((r) => (r.ok ? r.json() : null))
      .catch(() => null)
      .then((raw) => {
        this.tracks = parsePlaylist(raw, BASE);
      });
    return this.playlist;
  }

  async play() {
    this.update({ playing: true });
    if (!this.tracks.length) {
      this.setStatus("loading");
      await this.loadPlaylist();
      if (!this.snap.settings.playing) return this.setStatus("stopped");
    }
    if (!this.tracks.length || this.failed.size >= this.tracks.length) return this.setStatus("unavailable");
    const { ctx, decks } = this.ensureGraph();
    const deck = decks[this.active];
    if (!deck.el.src) this.load(deck, nextTrack(this.tracks.length - 1, this.tracks.length, this.failed));
    try {
      await deck.el.play();
    } catch (e) {
      if (e instanceof DOMException && e.name === "NotAllowedError") {
        this.setStatus("blocked");
        this.armGesture();
      }
      // Load errors are handled by the element's error listener.
      return;
    }
    // Without a user gesture resume() can stay pending forever, so don't wait on it alone.
    if (ctx.state !== "running") {
      await Promise.race([ctx.resume(), new Promise((r) => setTimeout(r, 300))]);
    }
    if (ctx.state !== "running") {
      deck.el.pause();
      this.setStatus("blocked");
      this.armGesture();
      return;
    }
    if (!this.snap.settings.playing) {
      deck.el.pause();
      return;
    }
    deck.gain.gain.setValueAtTime(1, ctx.currentTime);
    this.applyGain(FADE_S);
    this.setStatus("playing");
  }

  stop() {
    this.update({ playing: false });
    this.setStatus("stopped");
    if (!this.ctx || !this.master) return;
    const t = this.ctx.currentTime;
    this.master.gain.cancelScheduledValues(t);
    this.master.gain.setTargetAtTime(0, t, FADE_S / 4);
    const decks = this.decks ?? [];
    window.setTimeout(() => {
      if (this.snap.settings.playing) return;
      for (const d of decks) d.el.pause();
      this.fading = false;
    }, FADE_S * 1000);
  }

  setVolume(volume: number) {
    this.update({ volume, muted: volume > 0 ? false : this.snap.settings.muted });
    this.applyGain(0.1);
  }

  toggleMute() {
    this.update({ muted: !this.snap.settings.muted });
    this.applyGain(0.2);
  }

  private ensureGraph(): { ctx: AudioContext; decks: [Deck, Deck] } {
    if (this.ctx && this.decks) return { ctx: this.ctx, decks: this.decks };
    const ctx = new AudioContext();
    const master = ctx.createGain();
    master.gain.value = 0;
    master.connect(ctx.destination);
    const makeDeck = (): Deck => {
      const el = new Audio();
      el.preload = "auto";
      const gain = ctx.createGain();
      gain.gain.value = 0;
      ctx.createMediaElementSource(el).connect(gain).connect(master);
      const deck: Deck = { el, gain, track: -1 };
      el.addEventListener("timeupdate", () => this.onTime(deck));
      el.addEventListener("ended", () => this.onTime(deck, true));
      el.addEventListener("error", () => this.onError(deck));
      return deck;
    };
    const decks: [Deck, Deck] = [makeDeck(), makeDeck()];
    this.ctx = ctx;
    this.master = master;
    this.decks = decks;
    return { ctx, decks };
  }

  private load(deck: Deck, track: number) {
    deck.track = track;
    const t = this.tracks[track];
    if (!t) return;
    deck.el.src = t.url;
    deck.el.currentTime = 0;
  }

  /** Starts the other deck near the end of this one, so beds overlap instead of cutting. */
  private onTime(deck: Deck, ended = false) {
    if (!this.ctx || !this.decks || deck !== this.decks[this.active] || this.fading || !this.snap.settings.playing) return;
    const left = deck.el.duration - deck.el.currentTime;
    if (!ended && !(Number.isFinite(left) && left <= CROSSFADE_S)) return;
    const next = nextTrack(deck.track, this.tracks.length, this.failed);
    if (next < 0) return;
    const other = this.decks[this.active === 0 ? 1 : 0];
    this.load(other, next);
    this.fading = true;
    const t = this.ctx.currentTime;
    const span = Math.max(0.5, Math.min(CROSSFADE_S, Number.isFinite(left) ? left : 0));
    other.gain.gain.cancelScheduledValues(t);
    other.gain.gain.setValueAtTime(0, t);
    other.gain.gain.linearRampToValueAtTime(1, t + span);
    deck.gain.gain.cancelScheduledValues(t);
    deck.gain.gain.setValueAtTime(deck.gain.gain.value, t);
    deck.gain.gain.linearRampToValueAtTime(0, t + span);
    this.active = this.active === 0 ? 1 : 0;
    other.el.play().catch(() => undefined);
    window.setTimeout(() => {
      deck.el.pause();
      this.fading = false;
    }, span * 1000 + 50);
  }

  private onError(deck: Deck) {
    if (deck.track < 0) return;
    this.failed.add(deck.track);
    if (!this.decks || deck !== this.decks[this.active]) return;
    const next = nextTrack(deck.track, this.tracks.length, this.failed);
    if (next < 0) {
      this.setStatus("unavailable");
      return;
    }
    this.load(deck, next);
    if (this.snap.settings.playing) void this.play();
  }

  /** Autoplay rules: retry on the first real interaction with the page. */
  private armGesture() {
    if (this.gestureArmed) return;
    this.gestureArmed = true;
    const retry = () => {
      window.removeEventListener("pointerdown", retry, true);
      window.removeEventListener("keydown", retry, true);
      this.gestureArmed = false;
      if (this.snap.settings.playing && this.snap.status !== "playing") void this.play();
    };
    window.addEventListener("pointerdown", retry, true);
    window.addEventListener("keydown", retry, true);
  }

  private applyGain(fade: number) {
    if (!this.ctx || !this.master) return;
    const target = this.snap.status === "playing" || this.snap.settings.playing ? masterGain(this.snap.settings) : 0;
    const t = this.ctx.currentTime;
    this.master.gain.cancelScheduledValues(t);
    this.master.gain.setTargetAtTime(target, t, fade / 4);
  }

  private update(patch: Partial<SoundSettings>) {
    this.snap = { ...this.snap, settings: { ...this.snap.settings, ...patch } };
    saveSound(storage(), this.snap.settings);
    this.emit();
  }

  private setStatus(status: MusicStatus) {
    if (this.snap.status === status) return;
    this.snap = { ...this.snap, status };
    this.emit();
  }

  private emit() {
    for (const fn of this.listeners) fn();
  }
}

export const music = new MusicPlayer();

declare global {
  interface Window {
    /** Diagnostics for tests and the console. */
    __srishtiMusic?: { state: () => ReturnType<MusicPlayer["debug"]>; seekFromEnd: (s: number) => void };
  }
}
if (typeof window !== "undefined") {
  window.__srishtiMusic = { state: () => music.debug(), seekFromEnd: (s) => music.debugSeekFromEnd(s) };
}
