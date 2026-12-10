import type { DeathCause, HistoryEvent } from "../net/protocol";

/** Readable names for recipe ids (the host's recipe book is the source of truth). */
const RECIPES: Record<string, string> = {
  stone_tool: "a stone tool",
  brick: "sun-dried bricks",
  lean_to: "a lean-to",
  brick_hut: "a brick hut",
};

export function recipeName(id: string): string {
  return RECIPES[id] ?? id.replaceAll("_", " ");
}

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
    case "discovered":
      return e.first_in_world
        ? `${e.name} worked out how to make ${recipeName(e.recipe)}, a first for this world`
        : `${e.name} made ${recipeName(e.recipe)} for the first time`;
    case "taught":
      return `${who(e.teacher)} showed ${who(e.learner)} how to make ${recipeName(e.recipe)}${e.faithful ? "" : ", though not every detail"}`;
    case "knowledge_lost":
      return `Nobody left alive knows how to make ${recipeName(e.recipe)}`;
    case "structure_started":
      return `${who(e.founder)} started building ${recipeName(e.structure)}`;
    case "structure_completed":
      return `${recipeName(e.structure).replace(/^a /, "A ")} was finished by ${e.builders.map(who).join(", ")}`;
  }
}

/** Events worth a prominent notice; everything else is routine. */
export function isNotable(e: HistoryEvent): boolean {
  if (e.kind === "born" || e.kind === "died") return e.name !== undefined;
  if (e.kind === "discovered") return e.first_in_world;
  return e.kind !== "resource_depleted" && e.kind !== "resource_replenished";
}
