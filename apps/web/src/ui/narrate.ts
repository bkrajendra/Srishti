import type { Belief, Cause, DeathCause, FightCause, GovernanceForm, ResourceKind, Stance, GoalKind, HistoryEvent, Lore, MemoryItem, Norm, Role, Trigger } from "../net/protocol";

export const ROLE_NAMES: Record<Role, string> = {
  gatherer: "gatherer",
  hunter: "hunter",
  craftsperson: "craftsperson",
  builder: "builder",
  teacher: "teacher",
  researcher: "researcher",
  farmer: "farmer",
  healer: "healer",
  ritual_leader: "keeper of rites",
};

export const GOAL_NAMES: Record<GoalKind, string> = {
  provide_family: "provide for the family",
  master_craft: "get better at making things",
  build_shelter: "build and keep up shelter",
  teach_others: "teach others",
  be_with_people: "be among people",
  explore: "explore",
  honour_belief: "keep the rites",
};

/** A goal as a whole settlement's focus. */
export const PRIORITY_NAMES: Record<GoalKind, string> = {
  provide_family: "filling the stores",
  master_craft: "getting better at crafts",
  build_shelter: "building homes",
  teach_others: "teaching skills",
  be_with_people: "time together",
  explore: "ranging further",
  honour_belief: "the rites",
};

/** What a belief explains, as a phrase: "Tesu, who sends sickness". */
export const CAUSE_NAMES: Record<Cause, string> = {
  drought: "who holds back the rain and the fruit",
  sickness: "who sends sickness",
  death: "who takes the dead",
  predator: "who sends the wolves",
};

const STANCE_NAMES: Record<Stance, string> = {
  hostile: "are now hostile to each other",
  wary: "now keep a wary distance",
  neutral: "are on ordinary terms again",
  friendly: "are now on friendly terms",
  allied: "are now close allies",
};

export const NORM_NAMES: Record<Norm, string> = {
  share_with_kin: "food is shared with one's own",
  leave_others_stores: "another home's store is theirs",
};

const ENDED: Record<string, string> = {
  "term ended": "came to the end of their term",
  "lost support": "lost the trust of the people",
  died: "died in office",
  "moved away": "moved away",
};

export const TRIGGER_NAMES: Record<Trigger, string> = {
  lead: "newly chosen to lead",
  bereaved: "grieving",
  quarrel: "after a quarrel",
  discovered: "after a discovery",
  reconsider: "taking stock",
};

/** One line for a personal memory. */
export function recall(m: MemoryItem, who: (id: number) => string): string {
  const a = m.about !== undefined ? who(m.about) : "someone";
  const d = m.detail ? recipeName(m.detail) : "";
  switch (m.kind) {
    case "child_born":
      return `the birth of ${a}`;
    case "bereaved":
      return `losing ${a}`;
    case "partnered":
      return `pairing with ${a}`;
    case "discovered":
      return `first making ${d}`;
    case "was_taught":
      return `${a} teaching them ${d}`;
    case "taught":
      return `teaching ${a} ${d}`;
    case "built":
      return `finishing ${d}`;
    case "quarrel":
      return `a quarrel with ${a}`;
    case "injured":
      return "being hurt on a hunt";
    case "hunted_well":
      return "a good hunt";
    case "was_helped":
      return `${a} sharing with them`;
    case "robbed":
      return `${a} taking food from their home`;
    case "gathered":
      return m.detail ? `a rite for ${m.detail}` : `mourning ${a}`;
    case "fought":
      return `coming to blows with ${a}`;
    case "saw_killing":
      return `seeing ${a} killed`;
    case "drove_off":
      return `driving off a wolf with ${a}`;
  }
}

/** Readable names for recipe ids (the host's recipe book is the source of truth). */
const RECIPES: Record<string, string> = {
  stone_tool: "a stone tool",
  brick: "sun-dried bricks",
  lean_to: "a lean-to",
  brick_hut: "a brick hut",
  store_pit: "a storage pit",
  field: "a planted field",
  pen: "an animal pen",
  palisade: "a palisade",
  cord: "cord",
  stone_axe: "a stone axe",
  digging_stick: "a digging stick",
  workshop: "a workshop",
  kiln: "a kiln",
  pot: "fired pots",
  copper: "copper from ore",
  copper_axe: "a copper axe",
  wheel: "a wheel",
  cart: "a cart",
  tally: "a tally stick",
  records: "a record house",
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
  violence: "killed by another person",
};

const FORM_NAMES: Record<GovernanceForm, string> = {
  none: "has no one in office",
  chief: "is led by one chosen leader",
  council: "is led by a council",
  hereditary: "is now ruled by one family, for life",
};

const FIGHT_CAUSES: Record<FightCause, string> = {
  quarrel: "a quarrel went too far",
  grudge: "bad blood between them",
  theft: "caught taking food",
  raid: "defending the store against raiders",
};

/** One-line, human-readable description of a history event. `who` names an entity id. */
const HERD_NAMES: Record<string, string> = { deer: "deer", boar: "boar", rabbit: "rabbits", wolf: "wolves" };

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
      if (i.act === "message") return `Observer intervention: a message to ${who(i.entity)}`;
      if (i.act === "omen") return "Observer intervention: an omen";
      const days = "days" in i ? ` for ${i.days} days` : "";
      return `Observer intervention: ${i.act.replace("_", " ")}${days}`;
    }
    case "revealed": {
      const what = e.revelation.type === "goal"
        ? `urging them to ${GOAL_NAMES[e.revelation.goal]}`
        : `about ${e.revelation.cause === "drought" ? "the failing land" : e.revelation.cause}`;
      return `${e.name} had ${e.vision ? "a vision" : "a dream"} ${what}, and ${e.why}`;
    }
    case "omen_seen":
      return `A sign in the sky during the ${e.during === "drought" ? "drought" : "time of plenty"}: ${e.saw} saw it, and it moved ${e.moved}`;
    case "population_limit_changed": {
      const parts: string[] = [];
      if (e.humans[0] !== e.humans[1]) parts.push(`people from ${e.humans[0]} to ${e.humans[1]}`);
      if (e.animals[0] !== e.animals[1]) parts.push(`animals from ${e.animals[0]} to ${e.animals[1]}`);
      return `Population limit changed: ${parts.join(", ")}`;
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
    case "insight":
      return `${e.name} tried ${e.tried.map((k) => goods(k, 2).replace(/^2 /, "")).join(" with ")} and thought of making ${recipeName(e.recipe)}`;
    case "recorded":
      return `${e.name} marked how to make ${recipeName(e.recipe)} into the records`;
    case "studied":
      return e.recovered
        ? `${e.name} learned ${recipeName(e.recipe)} from the records, a craft nobody living knew`
        : `${e.name} learned ${recipeName(e.recipe)} from the records`;
    case "structure_started":
      return `${who(e.founder)} started building ${recipeName(e.structure)}`;
    case "structure_completed":
      return `${recipeName(e.structure).replace(/^a /, "A ")} was finished by ${e.builders.map(who).join(", ")}`;
    case "quarrelled":
      return `${who(e.a)} and ${who(e.b)} quarrelled`;
    case "shared":
      return `${who(e.giver)} shared with ${who(e.receiver)}`;
    case "role_recognised":
      return `${e.name} is now known as a ${ROLE_NAMES[e.role]}`;
    case "role_lost":
      return `${e.name} is no longer seen as a ${ROLE_NAMES[e.role]}`;
    case "goal_adopted":
      return `${who(e.entity)} now wants to ${GOAL_NAMES[e.goal]}`;
    case "deliberated":
      return e.accepted
        ? `${who(e.entity)} resolved to ${GOAL_NAMES[e.goal ?? "be_with_people"]}${e.target !== undefined ? ` (${who(e.target)})` : ""}: “${e.text}”`
        : `${who(e.entity)} thought it over, but ${e.text}`;
    case "harvested":
      return `${who(e.entity)} picked ${e.amount} berries from a field`;
    case "tamed":
      return `${who(e.entity)} fed a young ${e.species} until it lost its fear of people`;
    case "slaughtered":
      return `${who(e.entity)} killed a ${e.species} from the pen for meat`;
    case "field_went_wild":
      return "A field nobody tended went back to wild bushes";
    case "structure_ruined":
      return `${recipeName(e.structure).replace(/^a /, "A ").replace(/^an /, "An ")} nobody kept up fell to ruin`;
    case "stole": {
      const seen = e.noticed_by ?? [];
      const by = seen.length > 0 ? `, and ${seen.map(who).join(" and ")} saw it` : ", unseen";
      return `${who(e.thief)} took ${e.amount} food from another household's home${by}`;
    }
    case "belief_formed":
      return `${who(e.entity)} came to believe in ${e.name}, ${CAUSE_NAMES[e.cause]}`;
    case "ritual_held": {
      const came = e.attendees.length;
      const people = came === 0 ? "nobody came" : `${came} came`;
      return e.ritual === "mourning"
        ? `${who(e.host)} gathered people to mourn ${e.for_whom !== undefined ? who(e.for_whom) : "the dead"}; ${people}`
        : `${who(e.host)} held a rite for ${e.belief ?? "the unseen"}; ${people}`;
    }
    case "norm_broken":
      return `${who(e.entity)} went against "${NORM_NAMES[e.norm]}", and ${e.seen_by.map(who).join(" and ")} saw it`;
    case "exchanged":
      return `${who(e.a)} swapped ${goods(e.gave, e.gave_n)} with ${who(e.b)} for ${goods(e.got, e.got_n)}`;
    case "market_recognised":
      return `So much trading happens in one spot that it has become a meeting place (${e.exchanges} swaps in two months)`;
    case "money_emerged":
      return `People now take ${goods(e.good, 2).replace(/^2 /, "")} mostly to pass on: it has become money`;
    case "faction_left":
      return `${who(e.head)} and ${e.members.length - 1} others left ${e.name} to start a new place: ${e.reason}`;
    case "stance_changed":
      return `${e.a_name} and ${e.b_name} ${STANCE_NAMES[e.stance]}`;
    case "fought": {
      const how = e.killed !== undefined
        ? `, and ${who(e.killed)} died of it`
        : (e.hurt?.length ?? 0) > 0 ? `; ${e.hurt!.map(who).join(" and ")} hurt` : "";
      return `${who(e.a)} and ${who(e.b)} came to blows (${FIGHT_CAUSES[e.cause]})${how}`;
    }
    case "drove_off":
      return `${e.defenders.map(who).join(" and ")} drove off a ${e.species} going for ${who(e.prey)}${e.wounded ? ", wounding it" : ""}`;
    case "raided":
      return `${e.raiders.length} from ${e.from_name} set out to take food from ${e.target_name}`;
    case "rule_declared":
      return `${who(e.by)} declared "${NORM_NAMES[e.norm]}" a rule of ${e.name}`;
    case "hearing_held": {
      const what = e.verdict === "exile"
        ? "and sent them away from the place"
        : e.verdict === "compensation"
          ? `and had them give back ${e.returned ?? 0} food`
          : "and let them off with a warning";
      return `${who(e.judge)} heard how ${who(e.accused)} went against "${NORM_NAMES[e.norm]}", ${what}`;
    }
    case "school_founded":
      return `${who(e.teacher)} teaches ${e.pupils} pupils so regularly in ${e.name} that it is known as a school`;
    case "school_passed":
      return `${who(e.to)} took over the school in ${e.name} from ${who(e.from)}`;
    case "federation_formed":
      return `${e.names.join(", ")} are now a federation of allies`;
    case "succeeded":
      return `${who(e.to)} took over from ${who(e.from)} in ${e.name}: ${e.reason}`;
    case "governance_changed":
      return `${e.name} ${FORM_NAMES[e.form]}: ${e.reason}`;
    case "war_began":
      return `${e.a_name} and ${e.b_name} are at war after ${e.raids} raids in a year`;
    case "peace_made":
      return `A year without raids: ${e.a_name} and ${e.b_name} are at peace`;
    case "cared":
      return `${who(e.carer)} sat with ${who(e.patient)} through a sickness`;
    case "ruin_cleared":
      return `The last of ${recipeName(e.structure)} was carried away`;
    case "animals_arrived":
      return e.count === 1
        ? `A ${e.species} wandered into the valley`
        : `${e.count} ${HERD_NAMES[e.species] ?? e.species} wandered into the valley`;
    case "settlement_founded":
      return `${e.residents} people living around ${e.structures} buildings are now known as ${e.name}`;
    case "settlement_abandoned":
      return `${e.name} ${e.reason}`;
    case "leadership_proposed":
      return `${who(e.proposer)} asked ${e.name} to choose a leader, because ${e.reason}`;
    case "leader_elected": {
      const votes = [...e.tally]
        .sort((a, b) => b.votes - a.votes)
        .map((t) => `${who(t.candidate)} ${t.votes}`)
        .join(", ");
      return `${e.name} chose ${who(e.leader)} to lead (${votes} of ${e.voters} votes)`;
    }
    case "leadership_ended":
      return `${who(e.leader)}, leader of ${e.name}, ${ENDED[e.reason] ?? e.reason}`;
    case "priority_chosen":
      return `${who(e.leader)} asked ${e.name} to focus on ${PRIORITY_NAMES[e.priority]}: “${e.text}”`;
    case "model_assigned":
      return `${who(e.entity)} now thinks with ${e.model ?? "the world default"}`;
  }
}

/** Events worth a prominent notice; everything else is routine. */
export function isNotable(e: HistoryEvent): boolean {
  if (e.kind === "born" || e.kind === "died") return e.name !== undefined;
  if (e.kind === "discovered") return e.first_in_world;
  if (e.kind === "cared" || e.kind === "exchanged") return false;
  // Scuffles are common; only a killing is part of the story (M5f).
  if (e.kind === "fought") return e.killed !== undefined;
  if (e.kind === "ritual_held") return e.attendees.length > 0;
  if (e.kind === "quarrelled" || e.kind === "shared" || e.kind === "goal_adopted" || e.kind === "harvested" || e.kind === "slaughtered") return false;
  // A considered choice after a death, a quarrel or a discovery is part of the story.
  // A leader's choice is told by priority_chosen.
  if (e.kind === "deliberated") return e.accepted && e.trigger !== "reconsider" && e.trigger !== "lead";
  if (e.kind === "model_assigned") return false;
  return e.kind !== "resource_depleted" && e.kind !== "resource_replenished";
}

/** What someone knows of places, in a line: food places seen and heard of (M5c). */
export function knowsOf(lore: Lore[] | undefined, who: (id: number) => string): string {
  const food = (lore ?? []).filter((l) => l.topic === "food");
  if (food.length === 0) return "no food places in mind";
  const heard = food.filter((l) => l.heard_from !== undefined);
  let line = `${food.length} food place${food.length === 1 ? "" : "s"}`;
  if (heard.length > 0) {
    const tellers = [...new Set(heard.map((l) => l.heard_from as number))].slice(0, 2).map(who);
    const far = Math.max(...heard.map((l) => l.hops));
    line += `, ${heard.length} heard from ${tellers.join(" and ")}${far > 1 ? ` (up to ${far} tellings away)` : ""}`;
  }
  return line;
}

/** A warning about a predator this person heard lately, if any. */
export function warnedBy(lore: Lore[] | undefined, now: number, ttl: number, who: (id: number) => string): string | undefined {
  const w = (lore ?? [])
    .filter((l) => l.topic === "danger" && l.heard_from !== undefined && now < l.seen_tick + ttl)
    .sort((a, b) => b.seen_tick - a.seen_tick)[0];
  return w ? `warned of a wolf by ${who(w.heard_from as number)}` : undefined;
}

/** A few of someone's words, for the inspector: "wolf: tesu, water: mika, berries: kalo". */
export function someWords(lexicon: Record<string, string> | undefined, n = 4): string {
  const order = ["wolf", "water", "berries", "fire", "mother", "stone", "deer"];
  const words = order.filter((c) => lexicon?.[c]).slice(0, n).map((c) => `${c}: ${lexicon![c]}`);
  return words.length ? words.join(", ") : "no words yet";
}

/** Someone's beliefs, strongest first: "Tesu, who sends sickness (strong)". */
export function believes(beliefs: Record<string, Belief> | undefined): string | undefined {
  const all = Object.entries(beliefs ?? {}).sort((a, b) => b[1].strength - a[1].strength);
  if (all.length === 0) return undefined;
  const how = (s: number) => (s >= 0.7 ? "strong" : s >= 0.35 ? "firm" : "faint");
  return all.map(([name, b]) => `${name}, ${CAUSE_NAMES[b.cause]} (${how(b.strength)})`).join("; ");
}

/** Norms held at least moderately, in words. */
export function holdsTo(norms: Partial<Record<Norm, number>> | undefined): string | undefined {
  const held = (Object.entries(norms ?? {}) as [Norm, number][]).filter(([, v]) => v >= 0.2);
  return held.length ? held.map(([n]) => NORM_NAMES[n]).join("; ") : undefined;
}

const GOODS: Partial<Record<ResourceKind, [string, string]>> = {
  berries: ["berries", "berries"],
  meat: ["meat", "meat"],
  wood: ["wood", "wood"],
  stone: ["stone", "stone"],
  clay: ["clay", "clay"],
  fibre: ["fibre", "fibre"],
  brick: ["brick", "bricks"],
  stone_tool: ["stone tool", "stone tools"],
  cord: ["cord", "cords"],
  stone_axe: ["stone axe", "stone axes"],
  digging_stick: ["digging stick", "digging sticks"],
  pot: ["pot", "pots"],
  ore: ["ore", "ore"],
  copper: ["copper", "copper"],
  copper_axe: ["copper axe", "copper axes"],
  wheel: ["wheel", "wheels"],
  cart: ["cart", "carts"],
  tally_stick: ["tally stick", "tally sticks"],
};

/** "3 berries", "a stone tool", "2 pots". */
export function goods(kind: ResourceKind, n: number): string {
  const [one, many] = GOODS[kind] ?? [kind, kind];
  if (n === 1) return one === many ? `1 ${one}` : `a ${one}`;
  return `${n} ${many}`;
}
