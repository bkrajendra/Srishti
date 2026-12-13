import { useState, useSyncExternalStore } from "react";
import { music } from "../../audio/music";
import { ApiError, control } from "../../net/api";
import { useUi } from "../../state/store";
import { Icon } from "./Icon";

const SPEEDS = [0.1, 1, 10, 100, 1000];

/**
 * Runs an admin command. A 401 opens Settings, where the admin token is entered, and the
 * message says so; other errors are returned for the caller to show.
 */
export async function runAdmin(fn: () => Promise<unknown>): Promise<string | null> {
  try {
    await fn();
    return null;
  } catch (e) {
    if (e instanceof ApiError && e.status === 401) {
      useUi.getState().setPanel("settings");
      return "Admin token required: enter it in Settings.";
    }
    return e instanceof Error ? e.message : String(e);
  }
}

/** Bottom left: clock commands sent to the host. Nothing here changes time locally. */
export function PlaybackBar() {
  const status = useUi((s) => s.status);
  const sound = useSyncExternalStore(music.subscribe, music.getSnapshot);
  const [error, setError] = useState<string | null>(null);
  if (!status) return null;
  const run = async (fn: () => Promise<unknown>) => setError(await runAdmin(fn));
  const chip = "glass-chip rounded-full px-3.5 py-2 text-sm tabular-nums transition-colors disabled:opacity-40";
  const on = sound.settings.playing;

  return (
    <section aria-label="World clock controls" className="glass shell-fade from-bottom pointer-events-auto relative flex items-center gap-2 rounded-full p-2 pr-3">
      <button
        className="accent grid h-14 w-14 shrink-0 place-items-center rounded-full shadow-lg shadow-black/20"
        onClick={() => run(status.paused ? control.resume : control.pause)}
        aria-label={status.paused ? "Resume" : "Pause"}
        title={status.paused ? "Resume the world (Space)" : "Pause the world (Space)"}
        data-shortcut="space"
      >
        <Icon name={status.paused ? "play" : "pause"} size={24} className="[stroke-width:2.6]" />
      </button>
      <div className="flex items-center gap-1 rounded-full bg-black/15 p-1" role="group" aria-label="Speed">
        {SPEEDS.map((s) => {
          const active = !status.max_speed && status.speed === s;
          return (
            <button key={s} className={`rounded-full px-3 py-1.5 text-sm tabular-nums ${active ? "accent font-semibold" : "hover:bg-white/10"}`} aria-pressed={active} onClick={() => run(() => control.speed(s))}>
              {s}×
            </button>
          );
        })}
        <button className={`rounded-full px-3 py-1.5 text-sm ${status.max_speed ? "accent font-semibold" : "hover:bg-white/10"}`} aria-pressed={status.max_speed} onClick={() => run(control.maxSpeed)} title="As fast as the host can go">
          Max
        </button>
      </div>
      <button className={`${chip} flex items-center gap-1.5`} disabled={!status.paused} onClick={() => run(() => control.step(60))} aria-label="Step 1 h" title="Advance one simulated hour (only while paused)">
        <Icon name="step" size={16} />
        Step 1 h
      </button>
      <button className={`${chip} grid h-10 w-10 place-items-center !p-0`} onClick={() => run(control.checkpoint)} aria-label="Save" title="Save a checkpoint now">
        <Icon name="save" size={18} />
      </button>
      <button
        className={`${chip} grid h-10 w-10 place-items-center !p-0 ${on ? "!bg-white/20" : ""}`}
        onClick={() => (on ? music.stop() : void music.play())}
        aria-pressed={on}
        aria-label={on ? "Stop music" : "Play music"}
        title={on ? "Stop the music" : "Play the music"}
      >
        <Icon name={on ? "sound" : "mute"} size={18} />
      </button>
      {error && (
        <p role="alert" className="glass glass-strong shell-pop absolute bottom-[calc(100%+0.6rem)] left-2 max-w-md rounded-2xl px-4 py-2 text-sm text-rose-200">
          {error}
        </p>
      )}
    </section>
  );
}
