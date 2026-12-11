import type { AlertKind } from "../ui/alerts";
import { loadAlerts, masterGain, saveAlerts, SoundGate, type AlertSettings } from "./settings";
import { music } from "./music";

/**
 * Short alert sounds for live notices. Static files in public/audio/ui/, made once with
 * ElevenLabs and levelled to docs/audio-plan.md targets; the viewer never calls a service.
 * Uses the World sound master volume and mute; the alerts toggle only silences these.
 */
const BASE = import.meta.env.BASE_URL;

interface SoundSpec {
  file: string;
  /** 1 is highest; see docs/audio-plan.md section 4. */
  priority: number;
  cooldownMs: number;
}

export const ALERT_SOUNDS: Record<AlertKind, SoundSpec> = {
  milestone: { file: "ui_alert_milestone_01.mp3", priority: 1, cooldownMs: 0 },
  season: { file: "ui_alert_season_01.mp3", priority: 2, cooldownMs: 20_000 },
  loss: { file: "ui_alert_loss_01.mp3", priority: 3, cooldownMs: 20_000 },
  achievement: { file: "ui_alert_achievement_01.mp3", priority: 3, cooldownMs: 8_000 },
  dawn: { file: "ui_alert_dawn_01.mp3", priority: 4, cooldownMs: 60_000 },
  night: { file: "ui_alert_night_01.mp3", priority: 4, cooldownMs: 60_000 },
  chronicle: { file: "ui_alert_chronicle_01.mp3", priority: 5, cooldownMs: 6_000 },
};

const storage = (): Storage | undefined => {
  try {
    return globalThis.localStorage;
  } catch {
    return undefined;
  }
};

class AlertSounds {
  private settings: AlertSettings = loadAlerts(storage());
  private listeners = new Set<() => void>();
  private ctx?: AudioContext;
  private out?: GainNode;
  private buffers = new Map<AlertKind, Promise<AudioBuffer | null>>();
  private gate = new SoundGate();
  private playing?: { src: AudioBufferSourceNode; gain: GainNode };

  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  };

  getSnapshot = () => this.settings;

  update(patch: Partial<AlertSettings>) {
    this.settings = { ...this.settings, ...patch };
    saveAlerts(storage(), this.settings);
    for (const fn of this.listeners) fn();
  }

  /** Plays the sound for `kind` if alerts are on, the page has been interacted with and the gate allows it. */
  play(kind: AlertKind) {
    if (!this.settings.sounds) return;
    const gain = masterGain(music.getSnapshot().settings);
    if (gain <= 0) return;
    // Never create or resume audio without a user gesture: browsers block it, and a
    // background tab should not suddenly start making noise.
    if (typeof navigator !== "undefined" && navigator.userActivation && !navigator.userActivation.hasBeenActive) return;
    if (typeof document !== "undefined" && document.visibilityState === "hidden") return;
    const spec = ALERT_SOUNDS[kind];
    const now = performance.now();
    const lengthMs = kind === "chronicle" || kind === "achievement" ? 1500 : 3200;
    if (!this.gate.admit(kind, now, { priority: spec.priority, cooldownMs: spec.cooldownMs, lengthMs })) return;
    void this.start(kind, gain);
  }

  private ensure(): { ctx: AudioContext; out: GainNode } {
    if (this.ctx && this.out) return { ctx: this.ctx, out: this.out };
    const ctx = new AudioContext();
    const out = ctx.createGain();
    out.connect(ctx.destination);
    this.ctx = ctx;
    this.out = out;
    return { ctx, out };
  }

  private load(kind: AlertKind, ctx: AudioContext): Promise<AudioBuffer | null> {
    let p = this.buffers.get(kind);
    if (!p) {
      p = fetch(`${BASE}audio/ui/${ALERT_SOUNDS[kind].file}`)
        .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(String(r.status)))))
        .then((b) => ctx.decodeAudioData(b))
        .catch((err: unknown) => {
          console.warn(`[srishti] alert sound ${kind} unavailable:`, err);
          return null;
        });
      this.buffers.set(kind, p);
    }
    return p;
  }

  private async start(kind: AlertKind, gain: number) {
    const { ctx, out } = this.ensure();
    if (ctx.state !== "running") await Promise.race([ctx.resume(), new Promise((r) => setTimeout(r, 200))]);
    if (ctx.state !== "running") return;
    const buf = await this.load(kind, ctx);
    if (!buf) return;
    const t = ctx.currentTime;
    // A newer, more important sound cuts the old one with a short fade.
    if (this.playing) {
      const old = this.playing;
      old.gain.gain.cancelScheduledValues(t);
      old.gain.gain.setValueAtTime(old.gain.gain.value, t);
      old.gain.gain.linearRampToValueAtTime(0, t + 0.2);
      try {
        old.src.stop(t + 0.25);
      } catch {
        /* already ended */
      }
    }
    const g = ctx.createGain();
    g.gain.value = gain;
    g.connect(out);
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.connect(g);
    src.start(t + 0.02);
    const voice = { src, gain: g };
    src.onended = () => {
      g.disconnect();
      if (this.playing === voice) this.playing = undefined;
    };
    this.playing = voice;
  }
}

export const alertSounds = new AlertSounds();
