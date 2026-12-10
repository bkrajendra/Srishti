import { controller } from "../world3d/controller";
import { useUi } from "../state/store";

export function Roster() {
  const humans = useUi((s) => s.humans);
  const selected = useUi((s) => s.selected);
  const select = useUi((s) => s.select);
  const status = useUi((s) => s.status);
  if (!status) return null;
  const animals = Object.entries(status.animals)
    .map(([k, v]) => `${v} ${k}`)
    .join(", ");
  return (
    <section aria-label="Population" className="space-y-1.5">
      <h2 className="text-sm font-semibold text-stone-300">
        People ({status.humans}) <span className="font-normal text-stone-500">· animals: {animals || "none"}</span>
      </h2>
      <ul className="flex flex-wrap gap-1">
        {humans.map((h) => (
          <li key={h.id}>
            <button
              className={`rounded px-2 py-0.5 text-xs ${selected === h.id ? "bg-amber-600 text-stone-950" : "bg-stone-800 hover:bg-stone-700"}`}
              onClick={() => {
                select(h.id);
                controller.focus(h.id);
              }}
            >
              {h.name}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
