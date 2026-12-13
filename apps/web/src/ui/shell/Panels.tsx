import { useMemo, useState } from "react";
import type { DeathCause } from "../../net/protocol";
import { setToken, getToken } from "../../net/api";
import { useUi, type PanelId } from "../../state/store";
import { controller } from "../../world3d/controller";
import { Chronicle } from "../Chronicle";
import { EventFeed } from "../EventFeed";
import { Interventions } from "../Interventions";
import { Limits } from "../Limits";
import { LlmCalls } from "../LlmCalls";
import { recipeName } from "../narrate";
import { Spend } from "../Spend";
import { WorldSound } from "../WorldSound";
import { Icon, type IconName } from "./Icon";
import { shellSettings, useShellSettings } from "./presence";
import { Stat, Tabs } from "./Tabs";

/** A row in a flyout: icon, label, value; a button when it leads somewhere. */
function Row({ icon, label, value, to }: { icon: IconName; label: string; value: React.ReactNode; to?: PanelId }) {
  const setPanel = useUi((s) => s.setPanel);
  const inner = (
    <>
      <Icon name={icon} size={18} className="shrink-0 text-stone-200" />
      <span className="flex-1 text-left">{label}</span>
      <span className="tabular-nums text-stone-200">{value}</span>
      {to && <Icon name="chevron" size={16} className="text-stone-300" />}
    </>
  );
  const cls = "flex w-full items-center gap-3 rounded-xl px-2.5 py-2 text-sm";
  return to ? (
    <button className={`${cls} hover:bg-white/10`} onClick={() => setPanel(to)}>
      {inner}
    </button>
  ) : (
    <div className={cls}>{inner}</div>
  );
}

const SectionTitle = ({ children }: { children: React.ReactNode }) => (
  <h3 className="px-2.5 pt-2 text-xs font-semibold uppercase tracking-wider text-stone-300">{children}</h3>
);

export function OverviewPanel() {
  const status = useUi((s) => s.status);
  if (!status) return null;
  const pop = status.population;
  const animals = Object.values(status.animals).reduce((a, b) => a + b, 0);
  const buildings = Object.values(pop.structures ?? {}).reduce((a, b) => a + b, 0);
  const found = pop.discoveries ?? [];
  const holders = pop.knowledge ?? {};
  const roles = Object.entries(pop.roles ?? {});
  return (
    <div className="space-y-1">
      <Row icon="people" label="Population" value={status.humans} to="people" />
      <Row icon="paw" label="Animals" value={animals} to="nature" />
      <Row icon="settlement" label="Settlements" value={pop.settlements?.length ?? 0} to="settlements" />
      <Row icon="home" label="Buildings" value={buildings} to="settlements" />
      <Row icon="scroll" label="Generation" value={pop.max_generation} />
      <div className="space-y-1 px-2.5 pt-2 text-xs text-stone-200" data-testid="world-knowledge">
        <p>
          <span className="font-semibold text-stone-50">Know-how: </span>
          {found.length ? found.map((r) => `${recipeName(r).replace(/^an? /, "")} (${holders[r] ?? 0} can)`).join(", ") : "nothing discovered yet"}
        </p>
        <p>
          <span className="font-semibold text-stone-50">Buildings: </span>
          {Object.entries(pop.structures ?? {})
            .map(([k, n]) => `${n} × ${recipeName(k).replace(/^an? /, "")}`)
            .join(", ") || "none"}
          {(pop.sites ?? 0) > 0 && `, ${pop.sites} under construction`}
          {(pop.ruins ?? 0) > 0 && `, ${pop.ruins} in ruins`}
        </p>
        <p>
          <span className="font-semibold text-stone-50">Roles: </span>
          {roles.length ? roles.map(([r, n]) => `${n} ${r}${n === 1 ? "" : "s"}`).join(", ") : "none recognised yet"}
        </p>
        {pop.trade && pop.trade.exchanges > 0 && (
          <p data-testid="trade">
            <span className="font-semibold text-stone-50">Trade: </span>
            {pop.trade.exchanges} swaps
            {pop.trade.markets > 0 && ` · ${pop.trade.markets} meeting place${pop.trade.markets === 1 ? "" : "s"}`}
            {pop.trade.money && ` · ${pop.trade.money.replace(/_/g, " ")} used as money`}
          </p>
        )}
      </div>
    </div>
  );
}

export function PeoplePanel() {
  const humans = useUi((s) => s.humans);
  const selected = useUi((s) => s.selected);
  const select = useUi((s) => s.select);
  const status = useUi((s) => s.status);
  const [q, setQ] = useState("");
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return needle ? humans.filter((h) => h.name.toLowerCase().includes(needle)) : humans;
  }, [humans, q]);
  if (!status) return null;
  const pop = status.population;
  const stages = ["infant", "child", "adolescent", "adult", "elder"]
    .filter((k) => pop.stages[k])
    .map((k) => `${pop.stages[k]} ${k}${pop.stages[k] === 1 ? "" : k === "child" ? "ren" : "s"}`)
    .join(", ");
  return (
    <section aria-label="Population" className="space-y-3">
      <div className="grid grid-cols-3 gap-2">
        <Stat label="Living" value={status.humans} />
        <Stat label="Born" value={pop.totals.human_births} />
        <Stat label="Died" value={pop.totals.human_deaths} />
      </div>
      <p className="px-1 text-xs text-stone-200" data-testid="population">
        {stages || "nobody"}
        {pop.pregnancies > 0 && ` · ${pop.pregnancies} expecting`} · {pop.totals.human_births} born, {pop.totals.human_deaths} died · generation {pop.max_generation}
      </p>
      <input
        type="search"
        className="glass-chip w-full rounded-full px-4 py-2 text-sm placeholder:text-stone-300"
        placeholder={`Find among ${humans.length} people`}
        aria-label="Find a person"
        value={q}
        onChange={(e) => setQ(e.target.value)}
      />
      <ul className="grid grid-cols-2 gap-1.5">
        {shown.map((h) => (
          <li key={h.id}>
            <button
              className={`w-full truncate rounded-full px-3 py-1.5 text-left text-sm ${selected === h.id ? "accent font-semibold" : "glass-chip"}`}
              aria-pressed={selected === h.id}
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
      {shown.length === 0 && <p className="text-sm text-stone-300">Nobody by that name.</p>}
    </section>
  );
}

export function SettlementsPanel() {
  const status = useUi((s) => s.status);
  const current = useUi((s) => s.settlement);
  const selectSettlement = useUi((s) => s.selectSettlement);
  if (!status) return null;
  const list = status.population.settlements ?? [];
  const day = (t: number) => Math.floor(t / status.ticks_per_day) + 1;
  return (
    <section aria-label="Settlements" className="space-y-2" data-testid="settlements">
      {list.length === 0 ? (
        <p className="px-1 text-sm text-stone-200">Settlements: none yet. People need homes and a place to come back to.</p>
      ) : (
        <ul className="space-y-1.5">
          {list.map((s) => (
            <li key={s.id}>
              <button
                className={`w-full rounded-2xl px-3.5 py-2.5 text-left ${current === s.id ? "accent" : "glass-chip"}`}
                aria-pressed={current === s.id}
                onClick={() => {
                  selectSettlement(s.id);
                  controller.view()?.lookAt(s.x, s.y);
                }}
              >
                <span className="block font-semibold">{s.name}</span>
                <span className={`block text-xs ${current === s.id ? "" : "text-stone-200"}`}>
                  {s.residents} living · {s.structures} buildings · {s.stored_food} food · since day {day(s.founded_tick)}
                  {s.relations?.some((r) => r.at_war) && " · at war"}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

const CAUSES: Record<DeathCause, string> = {
  old_age: "Old age",
  starvation: "Hunger",
  dehydration: "Thirst",
  illness: "Illness",
  predation: "Predators",
  hunted: "Hunted",
  injury: "Injury",
  violence: "Violence",
};

export function NaturePanel() {
  const status = useUi((s) => s.status);
  if (!status) return null;
  const pop = status.population;
  const animals = Object.entries(status.animals).sort((a, b) => b[1] - a[1]);
  const resources = Object.entries(status.resources).filter(([, n]) => n > 0).sort((a, b) => b[1] - a[1]);
  const deaths = Object.entries(pop.totals.deaths_by_cause).filter(([, n]) => (n ?? 0) > 0) as [DeathCause, number][];
  return (
    <div className="space-y-1">
      <SectionTitle>Animals</SectionTitle>
      {animals.length ? animals.map(([k, n]) => <Row key={k} icon="paw" label={k[0]!.toUpperCase() + k.slice(1)} value={n} />) : <p className="px-2.5 text-sm text-stone-300">None left.</p>}
      <p className="px-2.5 text-xs text-stone-300">
        {pop.totals.animal_births} born, {pop.totals.animal_deaths} died
      </p>
      <SectionTitle>Land</SectionTitle>
      {resources.map(([k, n]) => (
        <Row key={k} icon="leaf" label={recipeName(k)[0]!.toUpperCase() + recipeName(k).slice(1)} value={n} />
      ))}
      {deaths.length > 0 && (
        <>
          <SectionTitle>How people died</SectionTitle>
          {deaths.map(([k, n]) => (
            <Row key={k} icon="moon" label={CAUSES[k] ?? k} value={n} />
          ))}
        </>
      )}
    </div>
  );
}

export function HistoryPanel() {
  const [tab, setTab] = useState<"events" | "chronicle">("events");
  return (
    <Tabs
      tabs={[
        { id: "events", label: "Live events" },
        { id: "chronicle", label: "Chronicle" },
      ]}
      value={tab}
      onChange={setTab}
      label="History"
    >
      {tab === "events" ? <EventFeed /> : <Chronicle />}
    </Tabs>
  );
}

export function MindsPanel() {
  const c = useUi((s) => s.status?.cognition);
  return (
    <div className="space-y-4">
      {c?.enabled ? (
        <div className="grid grid-cols-3 gap-2">
          <Stat label="Thinking" value={c.in_flight} />
          <Stat label="Waiting" value={c.waiting} />
          <Stat label="Choices" value={c.accepted.toLocaleString("en-IN")} />
        </div>
      ) : (
        <p className="text-sm text-stone-200">Model minds are off; people decide by built-in rules.</p>
      )}
      {c?.enabled && (
        <p className="text-xs text-stone-200">
          Default model {c.default_model} · {c.rejected} refused, {c.failed} failed, {c.skipped} skipped · {c.tokens_today.toLocaleString("en-IN")} tokens today
          {(c.daily_ceiling ?? 0) > 0 && ` · deliberations ${c.thoughts_today ?? 0} of ${c.daily_ceiling}`}
        </p>
      )}
      <Spend />
      <LlmCalls />
    </div>
  );
}

export function SettingsPanel() {
  const { autoHide, idleSecs } = useShellSettings();
  const [token, setTokenInput] = useState(getToken());
  const [saved, setSaved] = useState(false);
  return (
    <div className="space-y-5">
      <WorldSound />
      <section aria-label="Panels" className="space-y-2 text-sm">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-300">Panels</h2>
        <label className="flex items-center gap-2">
          <input type="checkbox" className="accent-[var(--accent)]" checked={autoHide} onChange={(e) => shellSettings.update({ autoHide: e.target.checked })} data-testid="auto-hide" />
          Fade panels when I look at the world
        </label>
        <label className={`flex items-center gap-2 ${autoHide ? "" : "opacity-50"}`}>
          After
          <select
            className="glass-chip rounded-lg px-2 py-1"
            disabled={!autoHide}
            value={idleSecs}
            onChange={(e) => shellSettings.update({ idleSecs: Number(e.target.value) })}
            aria-label="Seconds before panels fade"
          >
            {[2, 4, 8, 15, 30].map((n) => (
              <option key={n} value={n} className="bg-stone-900">
                {n} s
              </option>
            ))}
          </select>
          still; all fade when the pointer leaves the window.
        </label>
        <p className="text-xs text-stone-300">Keys: Space pauses, Esc closes, 1 to 7 open the rail panels, H shows or hides panels.</p>
      </section>
      <section aria-label="Admin" className="space-y-2 text-sm">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-300">Admin token</h2>
        <form
          className="flex gap-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            setToken(token);
            setSaved(true);
          }}
        >
          <input
            type="password"
            className="glass-chip min-w-0 flex-1 rounded-full px-3 py-1.5"
            placeholder="Needed for clock and world changes"
            aria-label="Admin token"
            value={token}
            onChange={(e) => {
              setTokenInput(e.target.value);
              setSaved(false);
            }}
          />
          <button className="accent rounded-full px-4 py-1.5 font-semibold" type="submit">
            Use
          </button>
        </form>
        {saved && (
          <p className="text-xs text-emerald-300" role="status">
            Saved in this browser.
          </p>
        )}
      </section>
      <Limits />
      <Interventions />
    </div>
  );
}
