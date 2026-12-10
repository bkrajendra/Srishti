import { useQuery } from "@tanstack/react-query";
import { fetchChronicle } from "../net/api";
import { useUi } from "../state/store";
import { controller } from "../world3d/controller";
import { narrate } from "./narrate";

/** Community memory: the events this world remembers, newest first. */
export function Chronicle() {
  const ticksPerDay = useUi((s) => s.status?.ticks_per_day ?? 1440);
  const { data } = useQuery({ queryKey: ["chronicle"], queryFn: fetchChronicle, refetchInterval: 10_000 });
  if (!data) return null;
  return (
    <section aria-label="Chronicle" className="space-y-1" data-testid="chronicle">
      <h2 className="text-sm font-semibold text-stone-300">Chronicle</h2>
      <ul className="max-h-48 space-y-0.5 overflow-y-auto text-xs">
        {[...data].reverse().map((e) => (
          <li key={e.seq} className="text-stone-300">
            <span className="text-stone-500">day {Math.floor(e.tick / ticksPerDay)}</span> {narrate(e, (id) => controller.describe(id))}
          </li>
        ))}
      </ul>
    </section>
  );
}
