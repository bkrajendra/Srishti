import { useEffect, useSyncExternalStore } from "react";
import { alertSounds } from "../audio/alerts";
import { music } from "../audio/music";
import { MAX_TOASTS_CHOICES } from "../audio/settings";

/** Background music for this viewer. Settings stay in this browser; the world is unaffected. */
export function WorldSound() {
  const { settings, status } = useSyncExternalStore(music.subscribe, music.getSnapshot);
  const alerts = useSyncExternalStore(alertSounds.subscribe, alertSounds.getSnapshot);
  useEffect(() => music.init(), []);

  const btn = "rounded px-2.5 py-1 text-sm bg-stone-800 hover:bg-stone-700 focus-visible:outline focus-visible:outline-2 focus-visible:outline-amber-300";
  const on = settings.playing;
  const pct = Math.round(settings.volume * 100);

  return (
    <section className="space-y-1.5" aria-label="World sound" data-testid="world-sound">
      <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">World sound</h2>
      <div className="flex items-center gap-1.5">
        <button
          className={`${btn} ${on ? "bg-amber-600 text-stone-950 hover:bg-amber-500" : ""}`}
          onClick={() => (on ? music.stop() : void music.play())}
          aria-pressed={on}
          data-testid="music-toggle"
        >
          {on ? "Stop" : "Play"}
        </button>
        <button
          className={btn}
          onClick={() => music.toggleMute()}
          aria-pressed={settings.muted}
          aria-label={settings.muted ? "Unmute" : "Mute"}
          title={settings.muted ? "Unmute" : "Mute"}
        >
          {settings.muted || settings.volume === 0 ? "🔇" : "🔊"}
        </button>
        <input
          type="range"
          min={0}
          max={100}
          step={1}
          value={pct}
          onChange={(e) => music.setVolume(Number(e.target.value) / 100)}
          className="min-w-0 flex-1 accent-amber-500"
          aria-label="Music volume"
          aria-valuetext={`${pct}%`}
          data-testid="music-volume"
        />
        <span className="w-9 text-right text-xs tabular-nums text-stone-400">{settings.muted ? "muted" : `${pct}%`}</span>
      </div>
      <div className="flex items-center gap-3 text-xs text-stone-300">
        <label className="flex items-center gap-1.5">
          <input
            type="checkbox"
            className="accent-amber-500"
            checked={alerts.sounds}
            onChange={(e) => alertSounds.update({ sounds: e.target.checked })}
            data-testid="alert-sounds"
          />
          Alert sounds
        </label>
        <label className="flex items-center gap-1.5">
          Notices
          <select
            className="rounded bg-stone-800 px-1 py-0.5 text-xs"
            value={alerts.maxToasts}
            onChange={(e) => alertSounds.update({ maxToasts: Number(e.target.value) })}
            aria-label="Notices shown at once"
            data-testid="max-toasts"
          >
            {MAX_TOASTS_CHOICES.map((n) => (
              <option key={n} value={n}>
                {n === 0 ? "off" : n}
              </option>
            ))}
          </select>
        </label>
      </div>
      {status === "blocked" && (
        <p className="text-xs text-amber-300" role="status">
          Your browser held back the music. Click anywhere or press a key to start it.
        </p>
      )}
      {status === "unavailable" && (
        <p className="text-xs text-rose-300" role="status">
          No music could be loaded (check apps/web/public/audio/music/playlist.json).
        </p>
      )}
    </section>
  );
}
