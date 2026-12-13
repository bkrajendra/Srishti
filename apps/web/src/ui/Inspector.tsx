import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { fetchEntity } from "../net/api";
import type { EntityId, HumanState, Needs, WorldStatus } from "../net/protocol";
import { useUi } from "../state/store";
import { controller } from "../world3d/controller";
import { ageYears, lifeStage, pct } from "./format";
import { Mind } from "./Mind";
import { Icon, type IconName } from "./shell/Icon";
import { Stat, Tabs } from "./shell/Tabs";
import { LlmCalls } from "./LlmCalls";
import { GOAL_NAMES, PRIORITY_NAMES, ROLE_NAMES, believes, holdsTo, knowsOf, recall, recipeName, someWords, warnedBy } from "./narrate";

type HumanTab = "overview" | "mind" | "life" | "skills";
const HUMAN_TABS: { id: HumanTab; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "mind", label: "Mind" },
  { id: "life", label: "Life" },
  { id: "skills", label: "Skills" },
];

/** Details for the selected entity, fetched on demand from the host, in a floating card with tabs. */
export function Inspector() {
  const selected = useUi((s) => s.selected);
  const status = useUi((s) => s.status);
  const follow = useUi((s) => s.follow);
  const setFollow = useUi((s) => s.setFollow);
  const select = useUi((s) => s.select);
  const [tab, setTab] = useState<HumanTab>("overview");

  const { data, error } = useQuery({
    queryKey: ["entity", selected],
    queryFn: () => fetchEntity(selected as number),
    enabled: selected !== null,
    refetchInterval: 1000,
    retry: false,
  });

  if (selected === null) return null;
  const close = () => select(null);
  if (error || !data || !status) {
    return (
      <Card title={`#${selected}`} subtitle={error ? "No longer in the world" : "Loading…"} icon="target" onClose={close}>
        <p className="text-sm text-stone-300">{error ? `#${selected} is no longer in the world (see the Chronicle).` : `Loading #${selected}…`}</p>
      </Card>
    );
  }

  const b = data.body;
  const rows: [string, string][] = [];
  let title = "";
  let subtitle = "";
  let icon: IconName = "target";
  const stats: [string, string][] = [];
  if (b.type === "human") {
    const age = ageYears(b.birth_tick, status.tick, status.ticks_per_day);
    title = b.name;
    icon = "people";
    subtitle = `${b.sex === "female" ? "Woman" : b.sex === "male" ? "Man" : "Person"} · ${lifeStage(age)}${data.human?.social?.roles.length ? ` · ${data.human.social.roles.map((r) => ROLE_NAMES[r]).join(", ")}` : ""}`;
    stats.push(["Age", `${age}`], ["Health", pct(data.human?.vitals.health ?? 0)], ["Generation", String(data.human?.life.generation ?? 0)]);
    rows.push(["Sex", b.sex], ["Age", `${age} years (${lifeStage(age)})`]);
  } else if (b.type === "animal") {
    title = b.species[0]!.toUpperCase() + b.species.slice(1);
    icon = "paw";
    const age = ageYears(b.birth_tick, status.tick, status.ticks_per_day);
    subtitle = `Animal · ${b.sex}${data.animal?.tame ? " · tamed" : ""}`;
    stats.push(["Age", `${age}`], ["Health", pct(data.animal?.vitals.health ?? 0)]);
    rows.push(["Sex", b.sex], ["Age", `${age} years`]);
    const tame = data.animal?.tame;
    if (tame) {
      rows.push([
        "Tameness",
        `${pct(tame.level)}${tame.pen !== undefined ? `, kept in pen ${controller.describe(tame.pen)}` : tame.keeper !== undefined ? `, fed by ${controller.describe(tame.keeper)}` : ""}`,
      ]);
    }
  } else if (b.type === "structure") {
    const name = recipeName(b.kind).replace(/^an? /, "");
    title = name[0]!.toUpperCase() + name.slice(1);
    icon = "home";
    const place = settlementOf(data.id, status);
    subtitle = `${b.complete ? (b.condition <= 0 && !b.crop ? "Ruin" : "Building") : "Under construction"}${place ? ` · ${place}` : ""}`;
    const materials = Object.entries(b.needed)
      .map(([k, n]) => `${b.delivered[k as keyof typeof b.delivered] ?? 0}/${n} ${k.replace("_", " ")}`)
      .join(", ");
    rows.push(
      [
        "State",
        !b.complete
          ? `under construction, ${pct(b.progress)} built`
          : b.condition <= 0 && !b.crop
            ? `a ruin; ${Object.entries(b.delivered).map(([k, n]) => `${n} ${k.replaceAll("_", " ")}`).join(", ") || "nothing"} left to salvage`
          : b.crop
            ? b.crop.ripe > 0
              ? `ripe, ${b.crop.ripe} berries to pick`
              : `growing, ${pct(b.crop.growth)} grown; last tended ${Math.floor((status.tick - b.crop.tended_tick) / status.ticks_per_day)} days ago`
            : b.pen_capacity
              ? `finished pen for ${b.pen_capacity} animals`
              : b.store_capacity
                ? `finished store, ${storedFood(b)} of ${b.store_capacity} food${b.stock?.pot ? `, ${b.stock.pot} fired pot${b.stock.pot === 1 ? "" : "s"}` : ""}`
                : b.kind === "workshop" || b.kind === "kiln"
                  ? `finished ${b.kind}: crafts here go faster and are watched by others`
                  : `finished, shelters ${b.capacity}`,
      ],
      ["Settlement", place ?? "none"],
      ["Materials", materials],
      ["Started by", controller.describe(b.founder)],
      ["Builders", b.builders.map((id) => controller.describe(id)).join(", ")],
      ...ledger(b),
    );
  } else {
    title = b.kind[0]!.toUpperCase() + b.kind.slice(1);
    icon = "leaf";
    subtitle = `Resource · ${b.depleted ? "exhausted" : "available"}`;
    stats.push(["Left", b.quantity.toFixed(1)], ["Capacity", String(b.capacity)]);
    rows.push(
      ["Quantity", `${b.quantity.toFixed(1)} / ${b.capacity}`],
      ["Regrowth", b.regen_per_day > 0 ? `${b.regen_per_day} per day` : "finite"],
      ["State", b.depleted ? "exhausted" : "available"],
    );
  }
  const activity = data.human?.activity ?? data.animal?.activity;
  if (activity) {
    const finished = activity.kind === "idle" && activity.timer === 0;
    rows.push(["Doing", finished ? "deciding what to do" : `${activity.kind}${activity.reason ? `: ${activity.reason}` : ""}`]);
  }
  rows.push(["Position", `${data.position.x.toFixed(1)}, ${data.position.y.toFixed(1)}`]);
  const living = data.human ?? data.animal;

  const overview = (
    <>
      {stats.length > 0 && (
        <div className={`grid gap-2 ${stats.length === 3 ? "grid-cols-3" : "grid-cols-2"}`}>
          {stats.map(([k, v]) => (
            <Stat key={k} label={k} value={v} />
          ))}
        </div>
      )}
      <Rows rows={rows} />
      {living && <Condition needs={living.needs} health={living.vitals.health} illness={living.vitals.illness} />}
      {data.locomotion && (
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" className="accent-[var(--accent)]" checked={follow} onChange={(e) => setFollow(e.target.checked)} /> Follow with camera
        </label>
      )}
    </>
  );

  return (
    <Card title={title} id={data.id} subtitle={subtitle} icon={icon} onClose={close}>
      {data.human ? (
        <Tabs tabs={HUMAN_TABS} value={tab} onChange={setTab} label={`About ${title}`}>
          {tab === "overview" && overview}
          {tab !== "overview" && <Person id={data.id} h={data.human} status={status} part={tab} />}
        </Tabs>
      ) : (
        <div className="space-y-4">{overview}</div>
      )}
    </Card>
  );
}

/** The inspector's floating card: icon, title, subtitle and a close button over scrolling content. */
export function Card({
  title,
  id,
  subtitle,
  icon,
  onClose,
  children,
  testid = "inspector-title",
}: {
  title: string;
  id?: number;
  subtitle: string;
  icon: IconName;
  onClose: () => void;
  children: React.ReactNode;
  testid?: string;
}) {
  return (
    <section aria-label="Inspector" className="glass shell-fade keep from-right shell-pop pointer-events-auto flex max-h-full w-[23rem] flex-col rounded-[1.75rem]">
      <header className="flex items-start gap-3 px-5 pt-4 pb-3">
        <span className="grid h-11 w-11 shrink-0 place-items-center rounded-2xl bg-[var(--accent)]/20 text-[var(--accent)]">
          <Icon name={icon} size={22} />
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-lg font-semibold leading-tight" data-testid={testid}>
            {title} {id !== undefined && <span className="text-xs font-normal text-stone-300">#{id}</span>}
          </h2>
          <p className="truncate text-xs text-stone-300 first-letter:uppercase">{subtitle}</p>
        </div>
        <button className="glass-chip grid h-9 w-9 shrink-0 place-items-center rounded-full" onClick={onClose} aria-label="Close inspector" title="Close (Esc)">
          <Icon name="close" size={16} />
        </button>
      </header>
      <div className="thin-scroll min-h-0 flex-1 overflow-y-auto px-5 pb-5">{children}</div>
    </section>
  );
}

export function Rows({ rows }: { rows: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-sm">
      {rows.map(([k, v]) => (
        <div key={k} className="contents">
          <dt className="text-stone-300">{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A labelled 0..1 bar. `bad` colours high values as a warning (needs), otherwise as good. */
export function Bar({ label, value, bad = false }: { label: string; value: number; bad?: boolean }) {
  const tone = bad ? (value > 0.7 ? "bg-rose-500" : value > 0.4 ? "bg-amber-400" : "bg-emerald-500") : "bg-sky-400";
  return (
    <div className="grid grid-cols-[5.5rem_1fr_2.5rem] items-center gap-2 text-xs" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={1} aria-valuenow={Number(value.toFixed(2))}>
      <span className="text-stone-300">{label}</span>
      <span className="h-1.5 rounded bg-white/15">
        <span className={`block h-1.5 rounded ${tone}`} style={{ width: pct(value) }} />
      </span>
      <span className="text-right tabular-nums text-stone-300">{pct(value)}</span>
    </div>
  );
}

function Condition({ needs, health, illness }: { needs: Needs; health: number; illness: number }) {
  return (
    <div className="space-y-1" data-testid="needs">
      <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-300">Condition</h3>
      <Bar label="Health" value={health} />
      {illness > 0 && <Bar label="Illness" value={illness} bad />}
      <Bar label="Hunger" value={needs.hunger} bad />
      <Bar label="Thirst" value={needs.thirst} bad />
      <Bar label="Fatigue" value={needs.fatigue} bad />
      <Bar label="Loneliness" value={needs.social} bad />
      <Bar label="Danger" value={needs.safety} bad />
    </div>
  );
}

function Person({ id, h, status, part }: { id: EntityId; h: HumanState; status: WorldStatus; part: "mind" | "life" | "skills" }) {
  const who = (id: EntityId) => controller.describe(id);
  const r = h.relations;
  const family: [string, string][] = [];
  if (r.mother !== null) family.push(["Mother", who(r.mother)]);
  if (r.father !== null) family.push(["Father", who(r.father)]);
  if (r.partner !== null) family.push(["Partner", who(r.partner)]);
  if (r.children.length) family.push(["Children", r.children.map(who).join(", ")]);
  family.push(["Generation", String(h.life.generation)]);
  if (h.life.pregnancy) {
    const days = Math.max(0, Math.ceil((h.life.pregnancy.due_tick - status.tick) / status.ticks_per_day));
    family.push(["Expecting", `in about ${days} days`]);
  }
  const friends = Object.entries(r.ties)
    .sort((a, b) => b[1].affinity - a[1].affinity)
    .slice(0, 3)
    .map(([id, t]) => `${who(Number(id))} (${t.affinity >= 0 ? "+" : ""}${t.affinity.toFixed(2)})`);
  if (friends.length) family.push(["Closest", friends.join(", ")]);
  const items = Object.entries(h.inventory.items).map(([k, n]) => `${n} ${k.replace("_", " ")}`);
  const known = Object.entries(h.knowledge ?? {}).sort((a, b) => a[0].localeCompare(b[0]));
  const s = h.life.stats;
  const e = h.emotions;
  const p = h.personality;
  if (part === "mind")
    return (
    <>
      {h.social && <Mind id={id} social={h.social} status={status} who={who} />}
      <div className="space-y-1">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-300">Feelings</h3>
        <Bar label="Joy" value={e.joy} />
        <Bar label="Sadness" value={e.sadness} />
        <Bar label="Fear" value={e.fear} />
        <Bar label="Anger" value={e.anger} />
        <Bar label="Affection" value={e.affection} />
      </div>
      <div className="space-y-1">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-300">Personality</h3>
        <Bar label="Curiosity" value={p.curiosity} />
        <Bar label="Courage" value={p.courage} />
        <Bar label="Empathy" value={p.empathy} />
        <Bar label="Aggression" value={p.aggression} />
        <Bar label="Patience" value={p.patience} />
        <Bar label="Sociability" value={p.sociability} />
      </div>
      <LlmCalls entity={id} />
    </>
    );
  if (part === "life")
    return (
    <>
      <div className="space-y-1" data-testid="family">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-300">Family and life</h3>
        <Rows
          rows={[
            ...family,
            ["Home", h.social?.home !== undefined ? `${controller.describe(h.social.home)}${homeIn(h.social.home, status)}` : "sleeps wherever night falls"],
            ...leads(id, status),
            ["Carrying", items.length ? items.join(", ") : "nothing"],
            ["Life so far", `${s.meals} meals, ${s.gathered} gathered, ${s.kills}/${s.hunts} hunts${s.warnings ? `, ${s.warnings} warnings called` : ""}${s.told ? `, ${s.told} places passed on` : ""}${s.trades ? `, ${s.trades} trades (${s.food_by_trade ?? 0} food got by trading)` : ""}${s.fights ? `, ${s.fights} fights` : ""}${s.defended ? `, ${s.defended} wolves faced` : ""}`],
            ["Knows of", knowsOf(h.social?.lore, who)],
            ["Says", someWords(h.social?.lexicon)],
            ...(() => {
              const w = warnedBy(h.social?.lore, status.tick, status.ticks_per_day / 24, who);
              return w ? ([["Alert", w]] as [string, string][]) : [];
            })(),
            ...(() => {
              const rows: [string, string][] = [];
              const b = believes(h.social?.beliefs);
              if (b) rows.push(["Believes in", b]);
              const n = holdsTo(h.social?.norms);
              if (n) rows.push(["Holds that", n]);
              if (h.social?.bound_for) rows.push(["Heading to", "a new place with their faction"]);
              if (h.social?.raid) rows.push(["Raiding", "another place's store"]);
              const g = h.social?.hosting;
              if (g && status.tick < g.until_tick) {
                const what = g.kind === "mourning" ? `a mourning${g.for_whom !== undefined ? ` for ${who(g.for_whom)}` : ""}` : `a rite for ${g.belief ?? "the unseen"}`;
                rows.push(["Gathering", `has called ${what}; ${g.attendees.length} came so far`]);
              }
              return rows;
            })(),
          ]}
        />
      </div>
      <div className="space-y-1" data-testid="social">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-300">Standing and memories</h3>
        {h.social && (
          <>
            <Bar label="Reputation" value={h.social.reputation} />
            <Rows
              rows={[
                ["Seen as", h.social.roles.length ? h.social.roles.map((r) => ROLE_NAMES[r]).join(", ") : "no particular role yet"],
                ["Wants to", h.social.goal ? `${GOAL_NAMES[h.social.goal.kind]} (${h.social.goal.why})` : "no settled aim"],
              ]}
            />
          </>
        )}
        {h.memory && h.memory.length > 0 && (
          <ul className="text-xs text-stone-300">
            {[...h.memory]
              .sort((a, b) => b.salience - a.salience)
              .slice(0, 5)
              .map((m) => (
                <li key={`${m.tick}-${m.kind}-${m.about ?? ""}`}>
                  Remembers {recall(m, who)} <span className="text-stone-300">(day {Math.floor(m.tick / status.ticks_per_day)})</span>
                </li>
              ))}
          </ul>
        )}
      </div>
    </>
    );
  return (
    <>
      <div className="space-y-1" data-testid="knowledge">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-stone-300">Skills and knowledge</h3>
        {h.skills && (
          <>
            <Bar label="Toolmaking" value={h.skills.toolmaking} />
            <Bar label="Brickmaking" value={h.skills.brickmaking} />
            <Bar label="Farming" value={h.skills.farming ?? 0} />
            <Bar label="Building" value={h.skills.building} />
          </>
        )}
        {known.length ? (
          <ul className="text-xs text-stone-300">
            {known.map(([id, k]) => (
              <li key={id}>
                {recipeName(id)}: <span className="text-amber-200">{k.state}</span> ({k.successes}/{k.attempts} tries)
                {k.conditions.length > 0 && <span className="text-stone-300"> believes it needs {k.conditions.join(" and ").replaceAll("_", " ")}</span>}
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-xs text-stone-300">Knows no crafts yet.</p>
        )}
      </div>
    </>
  );
}


function storedFood(b: { stock?: Partial<Record<string, number>> }): number {
  return (b.stock?.berries ?? 0) + (b.stock?.meat ?? 0);
}

/** Settlements are matched to buildings by the host; the summary carries no ids, so use distance. */
function settlementOf(id: EntityId, status: WorldStatus): string | undefined {
  const p = controller.positionOf(id);
  if (!p) return undefined;
  return status.population.settlements?.find((s) => Math.hypot(s.x - p.x, s.y - p.y) <= s.radius + 1)?.name;
}

function leads(id: EntityId, status: WorldStatus): [string, string][] {
  const s = status.population.settlements?.find((s) => s.leader === id);
  if (!s) return [];
  const focus = s.priority ? `; asked for ${PRIORITY_NAMES[s.priority]}` : "";
  return [["Leads", `${s.name}, trusted ${Math.round((s.acceptance ?? 0) * 100)}%${focus}`]];
}

function homeIn(id: EntityId, status: WorldStatus): string {
  const name = settlementOf(id, status);
  return name ? ` in ${name}` : "";
}

/** A store's ledger in a line each: who put most in and who took most out (M5e). */
function ledger(b: { given?: [EntityId, number][]; taken?: [EntityId, number][] }): [string, string][] {
  const top = (m: [EntityId, number][]) =>
    [...m]
      .sort((x, y) => y[1] - x[1])
      .slice(0, 3)
      .map(([id, n]) => `${controller.describe(id)} ${n}`)
      .join(", ");
  const rows: [string, string][] = [];
  if (b.given?.length) rows.push(["Put in most", top(b.given)]);
  if (b.taken?.length) rows.push(["Took out most", top(b.taken)]);
  return rows;
}
