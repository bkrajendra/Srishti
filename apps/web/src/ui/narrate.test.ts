import { describe, expect, it } from "vitest";
import type { HistoryEvent, Lore } from "../net/protocol";
import { believes, goods, holdsTo, isNotable, knowsOf, narrate, recall, recipeName, someWords, warnedBy } from "./narrate";

const who = (id: number) => ["Asha", "Devan", "Mira"][id] ?? `#${id}`;

describe("narrate", () => {
  it("describes births with parents and generation", () => {
    const e: HistoryEvent = { seq: 1, tick: 5, kind: "born", entity: 2, name: "Mira", mother: 0, father: 1, generation: 1 };
    expect(narrate(e, who)).toBe("Mira was born to Asha and Devan (generation 1)");
    expect(isNotable(e)).toBe(true);
  });

  it("describes a death as a legacy line", () => {
    const e: HistoryEvent = {
      seq: 2, tick: 9, kind: "died", entity: 0, name: "Asha", age_days: 365 * 61 + 3, cause: "old_age",
      children: [2, 3], meals: 10, hunts: 0, kills: 0,
    };
    expect(narrate(e, who)).toBe("Asha died of old age at 61, leaving 2 children");
  });

  it("keeps animal births and resource churn out of the notices", () => {
    expect(isNotable({ seq: 3, tick: 1, kind: "born", entity: 9, species: "rabbit", generation: 2 })).toBe(false);
    expect(isNotable({ seq: 4, tick: 1, kind: "resource_depleted", entity: 9, resource: "berries" })).toBe(false);
  });
});

describe("narrate making things", () => {
  it("marks world-first discoveries as notable and names the recipe", () => {
    const e: HistoryEvent = { seq: 5, tick: 1, kind: "discovered", entity: 0, name: "Asha", recipe: "brick", first_in_world: true };
    expect(narrate(e, who)).toBe("Asha worked out how to make sun-dried bricks, a first for this world");
    expect(isNotable(e)).toBe(true);
    expect(isNotable({ ...e, first_in_world: false })).toBe(false);
  });

  it("describes teaching and finished buildings", () => {
    const taught: HistoryEvent = { seq: 6, tick: 1, kind: "taught", teacher: 0, learner: 1, recipe: "stone_tool", faithful: false };
    expect(narrate(taught, who)).toBe("Asha showed Devan how to make a stone tool, though not every detail");
    const built: HistoryEvent = { seq: 7, tick: 1, kind: "structure_completed", entity: 9, structure: "lean_to", builders: [0, 2] };
    expect(narrate(built, who)).toBe("A lean-to was finished by Asha, Mira");
  });
});

describe("narrate social life", () => {
  it("announces roles but keeps quarrels and goals out of the notices", () => {
    const role: HistoryEvent = { seq: 8, tick: 1, kind: "role_recognised", entity: 0, name: "Asha", role: "craftsperson" };
    expect(narrate(role, who)).toBe("Asha is now known as a craftsperson");
    expect(isNotable(role)).toBe(true);
    expect(isNotable({ seq: 9, tick: 1, kind: "quarrelled", a: 0, b: 1 })).toBe(false);
    expect(isNotable({ seq: 10, tick: 1, kind: "goal_adopted", entity: 0, goal: "explore", source: "routine" })).toBe(false);
  });

  it("recalls memories in plain words", () => {
    expect(recall({ tick: 1, kind: "bereaved", about: 1, salience: 0.8 }, who)).toBe("losing Devan");
    expect(recall({ tick: 1, kind: "discovered", detail: "brick", salience: 0.6 }, who)).toBe("first making sun-dried bricks");
  });
});

describe("deliberation narration", () => {
  const name = (id: number) => ["Asha", "Bodhi"][id] ?? `#${id}`;
  const base = { seq: 1, tick: 1, entity: 0, model: "scripted", prompt_version: 1, tokens_in: 0, tokens_out: 0, latency_ms: 2 } as const;
  it("tells an adopted choice with its reason, and keeps routine stock-taking quiet", () => {
    const e = { ...base, kind: "deliberated", trigger: "bereaved", goal: "be_with_people", target: 1, accepted: true, text: "I want Bodhi near." } as const;
    expect(narrate(e, name)).toBe("Asha resolved to be among people (Bodhi): “I want Bodhi near.”");
    expect(isNotable(e)).toBe(true);
    expect(isNotable({ ...e, trigger: "reconsider" })).toBe(false);
    expect(isNotable({ ...e, accepted: false })).toBe(false);
  });
  it("tells a refused proposal", () => {
    const e = { ...base, kind: "deliberated", trigger: "quarrel", accepted: false, text: "target is a stranger to them" } as const;
    expect(narrate(e, name)).toBe("Asha thought it over, but target is a stranger to them");
  });
});

describe("settlement narration", () => {
  it("names a new settlement and its end", () => {
    const f = { seq: 1, tick: 1, kind: "settlement_founded", settlement: 1, name: "Sarghar", x: 1, y: 2, residents: 9, structures: 4 } as const;
    expect(narrate(f, () => "")).toBe("9 people living around 4 buildings are now known as Sarghar");
    expect(isNotable(f)).toBe(true);
    const a = { seq: 2, tick: 2, kind: "settlement_abandoned", settlement: 1, name: "Sarghar", reason: "left empty" } as const;
    expect(narrate(a, () => "")).toBe("Sarghar left empty");
  });
});

describe("governance narration", () => {
  const who = (id: number) => ["", "Udde", "Kani", "Deni"][id] ?? "?";
  it("tells the proposal, the vote with every count, the priority and the end", () => {
    const p = { seq: 1, tick: 1, kind: "leadership_proposed", settlement: 1, name: "Sarghar", proposer: 1, pressure: 0.4, election_tick: 9, reason: "food runs short" } as const;
    expect(narrate(p, who)).toBe("Udde asked Sarghar to choose a leader, because food runs short");
    const v: HistoryEvent = {
      seq: 2,
      tick: 9,
      kind: "leader_elected",
      settlement: 1,
      name: "Sarghar",
      leader: 2,
      voters: 9,
      tally: [
        { candidate: 1, votes: 3 },
        { candidate: 2, votes: 4 },
        { candidate: 3, votes: 2 },
      ],
    };
    expect(narrate(v, who)).toBe("Sarghar chose Kani to lead (Kani 4, Udde 3, Deni 2 of 9 votes)");
    expect(isNotable(v)).toBe(true);
    const c = { seq: 3, tick: 10, kind: "priority_chosen", settlement: 1, name: "Sarghar", leader: 2, priority: "build_shelter", text: "We need roofs." } as const;
    expect(narrate(c, who)).toBe("Kani asked Sarghar to focus on building homes: “We need roofs.”");
    const e = { seq: 4, tick: 99, kind: "leadership_ended", settlement: 1, name: "Sarghar", leader: 2, reason: "lost support" } as const;
    expect(narrate(e, who)).toBe("Kani, leader of Sarghar, lost the trust of the people");
  });
});

describe("ecology narration", () => {
  it("tells of animals arriving", () => {
    const e = { seq: 1, tick: 1, kind: "animals_arrived", species: "wolf", count: 2, x: 0, y: 0 } as const;
    expect(narrate(e, () => "")).toBe("2 wolves wandered into the valley");
  });
});

describe("farming narration", () => {
  it("tells of harvests and fields going wild", () => {
    const h = { seq: 1, tick: 1, kind: "harvested", entity: 3, field: 9, amount: 12 } as const;
    expect(narrate(h, () => "Asha")).toBe("Asha picked 12 berries from a field");
    const w = { seq: 2, tick: 2, kind: "field_went_wild", field: 9, x: 1, y: 1 } as const;
    expect(narrate(w, () => "")).toBe("A field nobody tended went back to wild bushes");
  });
});

describe("herding narration", () => {
  it("tells of taming and slaughter", () => {
    const t = { seq: 1, tick: 1, kind: "tamed", entity: 3, animal: 9, species: "boar" } as const;
    expect(narrate(t, () => "Asha")).toBe("Asha fed a young boar until it lost its fear of people");
    const s = { seq: 2, tick: 2, kind: "slaughtered", entity: 3, animal: 9, species: "deer" } as const;
    expect(narrate(s, () => "Asha")).toBe("Asha killed a deer from the pen for meat");
    expect(isNotable(s)).toBe(false);
  });
});

describe("upkeep narration", () => {
  it("tells of ruins and their clearing", () => {
    const r = { seq: 1, tick: 1, kind: "structure_ruined", entity: 9, structure: "brick_hut" } as const;
    expect(narrate(r, () => "")).toBe("A brick hut nobody kept up fell to ruin");
    const c = { seq: 2, tick: 2, kind: "ruin_cleared", entity: 9, structure: "lean_to" } as const;
    expect(narrate(c, () => "")).toBe("The last of a lean-to was carried away");
  });
  it("names the new crafts", () => {
    expect(recipeName("stone_axe")).toBe("a stone axe");
    expect(recipeName("kiln")).toBe("a kiln");
  });
});

describe("property narration", () => {
  it("tells who took from a home and who saw", () => {
    const s: HistoryEvent = { seq: 1, tick: 1, kind: "stole", thief: 1, home: 9, amount: 4, noticed_by: [2] };
    const who = (id: number) => (id === 1 ? "Kaka" : "Vena");
    expect(narrate(s, who)).toBe("Kaka took 4 food from another household's home, and Vena saw it");
    expect(narrate({ ...s, noticed_by: undefined }, who)).toBe("Kaka took 4 food from another household's home, unseen");
    expect(recall({ tick: 1, kind: "robbed", about: 1, salience: 0.7 }, who)).toBe("Kaka taking food from their home");
  });
});

describe("what people know of places (M5c)", () => {
  const who = (id: number) => `#${id}`;
  const at = { x: 1, y: 2 };
  it("counts places seen and heard, and who told them", () => {
    expect(knowsOf(undefined, who)).toBe("no food places in mind");
    const lore: Lore[] = [
      { topic: "food", pos: at, seen_tick: 1, hops: 0, confidence: 1 },
      { topic: "food", pos: at, seen_tick: 1, heard_from: 7, hops: 3, confidence: 0.6 },
      { topic: "danger", pos: at, seen_tick: 1, hops: 0, confidence: 1 },
    ];
    expect(knowsOf(lore, who)).toBe("2 food places, 1 heard from #7 (up to 3 tellings away)");
  });
  it("names who gave a fresh warning, and forgets an old one", () => {
    const lore: Lore[] = [{ topic: "danger", pos: at, seen_tick: 100, heard_from: 4, hops: 1, confidence: 0.8 }];
    expect(warnedBy(lore, 120, 60, who)).toBe("warned of a wolf by #4");
    expect(warnedBy(lore, 200, 60, who)).toBeUndefined();
  });
});

describe("words (M5c part 2)", () => {
  it("shows a few everyday words in a fixed order", () => {
    expect(someWords(undefined)).toBe("no words yet");
    expect(someWords({ water: "mika", wolf: "tesu", clay: "bodo", berries: "kalo" }, 3)).toBe("wolf: tesu, water: mika, berries: kalo");
  });

  it("tells of beliefs, rites, norms and care (M5d)", () => {
    const formed: HistoryEvent = { seq: 1, tick: 1, kind: "belief_formed", entity: 0, name: "Tesu", cause: "sickness" };
    expect(narrate(formed, who)).toBe("Asha came to believe in Tesu, who sends sickness");
    const rite: HistoryEvent = { seq: 2, tick: 2, kind: "ritual_held", host: 0, ritual: "rite", belief: "Tesu", attendees: [1, 2] };
    expect(narrate(rite, who)).toBe("Asha held a rite for Tesu; 2 came");
    expect(isNotable(rite)).toBe(true);
    const mourning: HistoryEvent = { seq: 3, tick: 3, kind: "ritual_held", host: 1, ritual: "mourning", for_whom: 2, attendees: [] };
    expect(narrate(mourning, who)).toBe("Devan gathered people to mourn Mira; nobody came");
    expect(isNotable(mourning)).toBe(false);
    const broken: HistoryEvent = { seq: 4, tick: 4, kind: "norm_broken", entity: 1, norm: "leave_others_stores", seen_by: [0] };
    expect(narrate(broken, who)).toBe('Devan went against "another home\'s store is theirs", and Asha saw it');
    const cared: HistoryEvent = { seq: 5, tick: 5, kind: "cared", carer: 2, patient: 0 };
    expect(narrate(cared, who)).toBe("Mira sat with Asha through a sickness");
    expect(isNotable(cared)).toBe(false);
    expect(recall({ tick: 1, kind: "gathered", about: 0, detail: "Tesu", salience: 0.5 }, who)).toBe("a rite for Tesu");
  });

  it("lists beliefs strongest first and norms that are held", () => {
    expect(believes(undefined)).toBeUndefined();
    expect(
      believes({
        Tesu: { cause: "sickness", strength: 0.3, since_tick: 0 },
        Mora: { cause: "predator", strength: 0.9, since_tick: 0 },
      }),
    ).toBe("Mora, who sends the wolves (strong); Tesu, who sends sickness (faint)");
    expect(holdsTo({ share_with_kin: 0.5, leave_others_stores: 0.1 })).toBe("food is shared with one's own");
    expect(holdsTo({})).toBeUndefined();
  });

  it("tells of trade (M5e)", () => {
    const swap: HistoryEvent = { seq: 1, tick: 1, kind: "exchanged", a: 0, b: 1, gave: "stone_tool", gave_n: 1, got: "berries", got_n: 4 };
    expect(narrate(swap, who)).toBe("Asha swapped a stone tool with Devan for 4 berries");
    expect(isNotable(swap)).toBe(false);
    const money: HistoryEvent = { seq: 2, tick: 2, kind: "money_emerged", good: "pot" };
    expect(narrate(money, who)).toBe("People now take pots mostly to pass on: it has become money");
    expect(isNotable(money)).toBe(true);
    expect(goods("brick", 1)).toBe("a brick");
    expect(goods("clay", 1)).toBe("1 clay");
  });

  it("tells of factions and relations between places (M5f)", () => {
    const left: HistoryEvent = { seq: 1, tick: 1, kind: "faction_left", settlement: 1, name: "Kanpur", members: [0, 1, 2], head: 0, x: 1, y: 2, reason: "the two groups no longer trust each other" };
    expect(narrate(left, who)).toBe("Asha and 2 others left Kanpur to start a new place: the two groups no longer trust each other");
    const st: HistoryEvent = { seq: 2, tick: 2, kind: "stance_changed", a: 1, b: 2, a_name: "Kanpur", b_name: "Talgaon", stance: "allied" };
    expect(narrate(st, who)).toBe("Kanpur and Talgaon are now close allies");
  });

  it("tells of fights, wolves driven off, raids and war (M5f)", () => {
    const killed: HistoryEvent = { seq: 1, tick: 1, kind: "fought", a: 0, b: 1, cause: "grudge", hurt: [1], killed: 1, x: 0, y: 0 };
    expect(narrate(killed, who)).toBe("Asha and Devan came to blows (bad blood between them), and Devan died of it");
    const hurt: HistoryEvent = { seq: 2, tick: 2, kind: "fought", a: 2, b: 0, cause: "raid", hurt: [0], x: 0, y: 0 };
    expect(narrate(hurt, who)).toBe("Mira and Asha came to blows (defending the store against raiders); Asha hurt");
    const drove: HistoryEvent = { seq: 3, tick: 3, kind: "drove_off", animal: 9, species: "wolf", prey: 2, defenders: [0, 1], wounded: true, x: 0, y: 0 };
    expect(narrate(drove, who)).toBe("Asha and Devan drove off a wolf going for Mira, wounding it");
    const raid: HistoryEvent = { seq: 4, tick: 4, kind: "raided", from: 2, target: 1, from_name: "Talgaon", target_name: "Kanpur", raiders: [0, 1], store: 7 };
    expect(narrate(raid, who)).toBe("2 from Talgaon set out to take food from Kanpur");
    const war: HistoryEvent = { seq: 5, tick: 5, kind: "war_began", a: 1, b: 2, a_name: "Kanpur", b_name: "Talgaon", raids: 3 };
    expect(narrate(war, who)).toBe("Kanpur and Talgaon are at war after 3 raids in a year");
  });

  it("tells of successions and forms of government (M5g)", () => {
    const succ: HistoryEvent = { seq: 1, tick: 1, kind: "succeeded", settlement: 1, name: "Kanpur", from: 0, to: 1, reason: "the office passes in the family" };
    expect(narrate(succ, who)).toBe("Devan took over from Asha in Kanpur: the office passes in the family");
    const form: HistoryEvent = { seq: 2, tick: 2, kind: "governance_changed", settlement: 1, name: "Kanpur", form: "council", reason: "no one carried the vote" };
    expect(narrate(form, who)).toBe("Kanpur is led by a council: no one carried the vote");
  });

  it("tells of rules, hearings, schools and federations (M5g)", () => {
    const h: HistoryEvent = { seq: 1, tick: 1, kind: "hearing_held", settlement: 1, name: "Kanpur", accused: 1, judge: 0, norm: "leave_others_stores", verdict: "compensation", returned: 3 };
    expect(narrate(h, who)).toContain("Asha heard how Devan went against");
    expect(narrate(h, who)).toContain("give back 3 food");
    const f: HistoryEvent = { seq: 2, tick: 2, kind: "federation_formed", members: [1, 2], names: ["Kanpur", "Talgaon"] };
    expect(narrate(f, who)).toBe("Kanpur, Talgaon are now a federation of allies");
  });

  it("tells of dreams and omens (M5i)", () => {
    const r: HistoryEvent = { seq: 1, tick: 1, kind: "revealed", entity: 0, name: "Asha", vision: false, revelation: { type: "goal", goal: "explore" }, believed: false, why: "put a dream down to nothing" };
    expect(narrate(r, who)).toBe("Asha had a dream urging them to explore, and put a dream down to nothing");
    const o: HistoryEvent = { seq: 2, tick: 2, kind: "omen_seen", during: "drought", saw: 9, moved: 4 };
    expect(narrate(o, who)).toBe("A sign in the sky during the drought: 9 saw it, and it moved 4");
  });

  it("tells of a changed population limit (M6a)", () => {
    const l: HistoryEvent = { seq: 1, tick: 1, kind: "population_limit_changed", humans: [200, 500], animals: [80, 80] };
    expect(narrate(l, who)).toBe("Population limit changed: people from 200 to 500");
  });

  it("tells of experiments and records (M5h)", () => {
    const i: HistoryEvent = { seq: 1, tick: 1, kind: "insight", entity: 0, name: "Asha", recipe: "copper", tried: ["wood", "ore"] };
    expect(narrate(i, who)).toBe("Asha tried wood with ore and thought of making copper from ore");
    const s: HistoryEvent = { seq: 2, tick: 2, kind: "studied", entity: 1, name: "Devan", recipe: "tally", records: 9, recovered: true };
    expect(narrate(s, who)).toBe("Devan learned a tally stick from the records, a craft nobody living knew");
    expect(goods("cart", 2)).toBe("2 carts");
  });
});
