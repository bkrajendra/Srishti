import type { DeathCause, HistoryEvent } from "../net/protocol";

const CAUSE: Record<DeathCause, string> = {
  old_age: "of old age",
  starvation: "of hunger",
  dehydration: "of thirst",
  illness: "of illness",
  predation: "killed by a wolf",
  hunted: "hunted",
  injury: "of injuries",
};

/** One-line, human-readable description of a history event. `who` names an entity id. */
export function narrate(e: HistoryEvent, who: (id: number) => string): string {
  switch (e.kind) {
    case "world_created":
      return `World created (seed ${e.seed}) with ${e.humans} humans and ${e.animals} animals`;
    case "resource_depleted":
      return `${who(e.entity)} was exhausted`;
    case "resource_replenished":
      return `${who(e.entity)} grew back`;
    case "born":
      if (e.name) {
        const parents = [e.mother, e.father].filter((p): p is number => p !== undefined).map(who).join(" and ");
        return `${e.name} was born${parents ? ` to ${parents}` : ""} (generation ${e.generation})`;
      }
      return `A ${e.species ?? "animal"} was born`;
    case "died": {
      const years = Math.floor(e.age_days / 365);
      const name = e.name ?? `A ${e.species ?? "creature"}`;
      const legacy = e.name && e.children.length ? `, leaving ${e.children.length} ${e.children.length === 1 ? "child" : "children"}` : "";
      return `${name} died ${CAUSE[e.cause]} at ${years}${legacy}`;
    }
    case "matured":
      return `${e.name} came of age`;
    case "pair_bonded":
      return `${who(e.a)} and ${who(e.b)} became partners`;
    case "hunted":
      return e.success ? `${who(e.hunter)} hunted a ${e.species}` : `${who(e.hunter)} was hurt hunting a ${e.species}`;
    case "intervened": {
      const i = e.intervention;
      const days = "days" in i ? ` for ${i.days} days` : "";
      return `Observer intervention: ${i.act.replace("_", " ")}${days}`;
    }
    case "intervention_mode_changed":
      return `Intervention mode raised from ${e.from} to ${e.to}; this world is now marked as influenced`;
  }
}

/** Events worth a prominent notice; everything else is routine. */
export function isNotable(e: HistoryEvent): boolean {
  if (e.kind === "born" || e.kind === "died") return e.name !== undefined;
  return e.kind !== "resource_depleted" && e.kind !== "resource_replenished";
}
