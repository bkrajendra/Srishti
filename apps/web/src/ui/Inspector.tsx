import { useQuery } from "@tanstack/react-query";
import { fetchEntity } from "../net/api";
import { useUi } from "../state/store";
import { ageYears } from "./format";

/** Details for the selected entity, fetched on demand from the host. */
export function Inspector() {
  const selected = useUi((s) => s.selected);
  const status = useUi((s) => s.status);
  const follow = useUi((s) => s.follow);
  const setFollow = useUi((s) => s.setFollow);
  const select = useUi((s) => s.select);

  const { data, error } = useQuery({
    queryKey: ["entity", selected],
    queryFn: () => fetchEntity(selected as number),
    enabled: selected !== null,
    refetchInterval: 1000,
  });

  if (selected === null) {
    return <p className="text-sm text-stone-400">Click a person, animal or resource to inspect it.</p>;
  }
  if (error) return <p className="text-sm text-rose-300">Could not load #{selected}: {String(error)}</p>;
  if (!data || !status) return <p className="text-sm text-stone-400">Loading #{selected}…</p>;

  const b = data.body;
  const rows: [string, string][] = [["ID", String(data.id)]];
  let title = "";
  if (b.type === "human") {
    title = b.name;
    rows.push(["Sex", b.sex], ["Age", `${ageYears(b.birth_tick, status.tick, status.ticks_per_day)} years`]);
  } else if (b.type === "animal") {
    title = b.species[0]!.toUpperCase() + b.species.slice(1);
    rows.push(["Sex", b.sex], ["Age", `${ageYears(b.birth_tick, status.tick, status.ticks_per_day)} years`]);
  } else {
    title = b.kind[0]!.toUpperCase() + b.kind.slice(1);
    rows.push(
      ["Quantity", `${b.quantity.toFixed(1)} / ${b.capacity}`],
      ["Regrowth", b.regen_per_day > 0 ? `${b.regen_per_day} per day` : "finite"],
      ["State", b.depleted ? "exhausted" : "available"],
    );
  }
  rows.push(["Position", `${data.position.x.toFixed(1)}, ${data.position.y.toFixed(1)}`]);
  if (data.locomotion) {
    const t = data.locomotion.target;
    rows.push(["Activity", t ? `walking to ${t.x.toFixed(0)}, ${t.y.toFixed(0)}` : `idle (${data.locomotion.idle_ticks} min)`]);
  }

  return (
    <section aria-label="Inspector" className="space-y-2">
      <div className="flex items-center justify-between">
        <h2 className="text-base font-semibold text-amber-200" data-testid="inspector-title">
          {title}
        </h2>
        <button className="text-xs text-stone-400 hover:text-stone-200" onClick={() => select(null)} aria-label="Close inspector">
          ✕
        </button>
      </div>
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-sm">
        {rows.map(([k, v]) => (
          <div key={k} className="contents">
            <dt className="text-stone-400">{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
      {data.locomotion && (
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={follow} onChange={(e) => setFollow(e.target.checked)} /> Follow with camera
        </label>
      )}
      <p className="text-xs text-stone-500">Needs, skills, memories and relationships arrive with milestone M1 onwards.</p>
    </section>
  );
}
