import { controller } from "../world3d/controller";
import { useUi } from "../state/store";
import type { SettlementSummary } from "../net/protocol";
import { PRIORITY_NAMES, recipeName } from "./narrate";

export function Roster() {
  const humans = useUi((s) => s.humans);
  const selected = useUi((s) => s.selected);
  const select = useUi((s) => s.select);
  const status = useUi((s) => s.status);
  if (!status) return null;
  const animals = Object.entries(status.animals)
    .map(([k, v]) => `${v} ${k}`)
    .join(", ");
  const pop = status.population;
  const stages = ["infant", "child", "adolescent", "adult", "elder"]
    .filter((k) => pop?.stages[k])
    .map((k) => `${pop.stages[k]} ${k}${pop.stages[k] === 1 ? "" : k === "child" ? "ren" : "s"}`)
    .join(", ");
  return (
    <section aria-label="Population" className="space-y-1.5">
      <h2 className="text-sm font-semibold text-stone-300">
        People ({status.humans}) <span className="font-normal text-stone-500">· animals: {animals || "none"}</span>
      </h2>
      {pop && (
        <p className="text-xs text-stone-400" data-testid="population">
          {stages || "nobody"}
          {pop.pregnancies > 0 && ` · ${pop.pregnancies} expecting`} · {pop.totals.human_births} born, {pop.totals.human_deaths} died · generation {pop.max_generation}
        </p>
      )}
      {pop && <WorldKnowledge pop={pop} />}
      {pop && (
        <p className="text-xs text-stone-400" data-testid="settlements">
          Settlements:{" "}
          {pop.settlements?.length
            ? pop.settlements
                .map((s) => `${s.name} (${s.residents} living, ${s.structures} buildings, ${s.stored_food} food stored, since day ${Math.floor(s.founded_tick / status.ticks_per_day)}${governance(s, status.ticks_per_day)}${standing(s, pop.settlements ?? [])})`)
                .join("; ")
            : "none yet; people need homes and a place to come back to"}
        </p>
      )}
      {pop?.trade && pop.trade.exchanges > 0 && (
        <p className="text-xs text-stone-400" data-testid="trade">
          Trade: {pop.trade.exchanges} swaps
          {pop.trade.markets > 0 && ` · ${pop.trade.markets} meeting place${pop.trade.markets === 1 ? "" : "s"} for trade`}
          {pop.trade.money && ` · ${pop.trade.money.replace(/_/g, " ")} used as money`}
        </p>
      )}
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

/** What this world has learned and built so far. */
function WorldKnowledge({ pop }: { pop: NonNullable<ReturnType<typeof useUi.getState>["status"]>["population"] }) {
  const found = pop.discoveries ?? [];
  const holders = pop.knowledge ?? {};
  const built = Object.entries(pop.structures ?? {})
    .map(([k, n]) => `${n} × ${recipeName(k).replace(/^an? /, "")}`)
    .join(", ");
  return (
    <p className="text-xs text-stone-400" data-testid="world-knowledge">
      Know-how:{" "}
      {found.length
        ? found.map((r) => `${recipeName(r).replace(/^an? /, "")} (${holders[r] ?? 0} can)`).join(", ")
        : "nothing discovered yet"}
      {" · "}Buildings: {built || "none"}
      {(pop.sites ?? 0) > 0 && `, ${pop.sites} under construction`}
      {(pop.ruins ?? 0) > 0 && `, ${pop.ruins} in ruins`}
      {" · "}Roles:{" "}
      {Object.entries(pop.roles ?? {}).length
        ? Object.entries(pop.roles ?? {})
            .map(([r, n]) => `${n} ${r}${n === 1 ? "" : "s"}`)
            .join(", ")
        : "none recognised yet"}
    </p>
  );
}

function governance(s: SettlementSummary, ticksPerDay: number): string {
  if (s.leader !== undefined) {
    const focus = s.priority ? `, focus: ${PRIORITY_NAMES[s.priority]}` : "";
    const by = s.form === "hereditary"
      ? `ruled for life by ${controller.describe(s.leader)}`
      : (s.council?.length ?? 0) > 0
        ? `led by a council of ${[s.leader, ...s.council!].map((c) => controller.describe(c)).join(", ")}`
        : `led by ${controller.describe(s.leader)}`;
    const heir = s.heir !== undefined ? `, heir ${controller.describe(s.heir)}` : "";
    return `; ${by}, trusted ${Math.round((s.acceptance ?? 0) * 100)}%${focus}${heir}`;
  }
  if (s.election_tick !== undefined) return `; choosing a leader on day ${Math.floor(s.election_tick / ticksPerDay)}`;
  return "";
}

/** Factions and standing with other places, in a short clause (M5f). */
function standing(s: SettlementSummary, all: SettlementSummary[]): string {
  const parts: string[] = [];
  if ((s.factions?.length ?? 0) > 1) parts.push(`${s.factions!.length} factions`);
  if (s.rules?.length) parts.push(`${s.rules.length} rule${s.rules.length === 1 ? "" : "s"}`);
  if (s.schools?.length) parts.push(`${s.schools.length} school${s.schools.length === 1 ? "" : "s"}`);
  if (s.exiled) parts.push(`${s.exiled} sent away`);
  if (s.federation !== undefined) parts.push(`in a federation`);
  for (const r of s.relations ?? []) {
    if (r.stance === "neutral") continue;
    const other = all.find((o) => o.id === r.other)?.name ?? "another place";
    const sore = (r.grievance ?? 0) >= 0.3 ? " (aggrieved)" : "";
    parts.push(r.at_war ? `at war with ${other}` : `${r.stance} with ${other}${sore}`);
  }
  return parts.length ? `; ${parts.join(", ")}` : "";
}
