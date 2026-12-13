import { useState } from "react";
import type { SettlementSummary, WorldStatus } from "../../net/protocol";
import { useUi } from "../../state/store";
import { controller } from "../../world3d/controller";
import { Card, Rows } from "../Inspector";
import { NORM_NAMES, PRIORITY_NAMES, recipeName } from "../narrate";
import { Stat, Tabs } from "./Tabs";

type Tab = "overview" | "people" | "buildings" | "stock";
const TABS: { id: Tab; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "people", label: "People" },
  { id: "buildings", label: "Buildings" },
  { id: "stock", label: "Stock" },
];

/** The inspector card for a settlement, from the status summary and the buildings this viewer knows. */
export function SettlementCard() {
  const id = useUi((s) => s.settlement);
  const status = useUi((s) => s.status);
  const selectSettlement = useUi((s) => s.selectSettlement);
  const [tab, setTab] = useState<Tab>("overview");
  if (id === null || !status) return null;
  const all = status.population.settlements ?? [];
  const s = all.find((x) => x.id === id);
  const close = () => selectSettlement(null);
  if (!s) {
    return (
      <Card title="Settlement" subtitle="No longer standing" icon="settlement" onClose={close} testid="settlement-title">
        <p className="text-sm text-stone-300">This place has been abandoned or has merged (see the Chronicle).</p>
      </Card>
    );
  }
  const day = (t: number) => Math.floor(t / status.ticks_per_day) + 1;
  const buildings = controller.structuresNear(s.x, s.y, s.radius + 1);

  return (
    <Card title={s.name} subtitle={`Settlement · since day ${day(s.founded_tick)}`} icon="settlement" onClose={close} testid="settlement-title">
      <Tabs tabs={TABS} value={tab} onChange={setTab} label={`About ${s.name}`}>
        {tab === "overview" && <Overview s={s} all={all} status={status} />}
        {tab === "people" && <People s={s} />}
        {tab === "buildings" && <Buildings list={buildings} />}
        {tab === "stock" && <Stock s={s} status={status} buildings={buildings} />}
      </Tabs>
    </Card>
  );
}

function Overview({ s, all, status }: { s: SettlementSummary; all: SettlementSummary[]; status: WorldStatus }) {
  const pop = status.population;
  const rows: [string, string][] = [];
  rows.push(["Led by", leaderLine(s, status.ticks_per_day)]);
  if (s.priority) rows.push(["Focus", PRIORITY_NAMES[s.priority]]);
  if (pop.discoveries?.length) rows.push(["Know-how", pop.discoveries.map((r) => recipeName(r).replace(/^an? /, "")).join(", ")]);
  const roles = Object.entries(pop.roles ?? {});
  if (roles.length) rows.push(["Roles (world)", roles.map(([r, n]) => `${n} ${r}${n === 1 ? "" : "s"}`).join(", ")]);
  if (s.rules?.length) rows.push(["Rules", s.rules.map((r) => NORM_NAMES[r]).join("; ")]);
  if ((s.factions?.length ?? 0) > 1) rows.push(["Factions", s.factions!.join(", ")]);
  if (s.pressure !== undefined) rows.push(["Pressure", `${Math.round(s.pressure * 100)}%`]);
  if (s.exiled) rows.push(["Sent away", String(s.exiled)]);
  if (s.federation !== undefined) rows.push(["Federation", "yes"]);
  for (const r of s.relations ?? []) {
    if (r.stance === "neutral" && !r.at_war) continue;
    const other = all.find((o) => o.id === r.other)?.name ?? "another place";
    rows.push([other, r.at_war ? "at war" : `${r.stance}${(r.grievance ?? 0) >= 0.3 ? ", aggrieved" : ""}${r.raids ? `, ${r.raids} raids` : ""}`]);
  }
  return (
    <>
      <div className="grid grid-cols-3 gap-2">
        <Stat label="People" value={s.residents} />
        <Stat label="Buildings" value={s.structures} />
        <Stat label="Food" value={s.stored_food} hint="Food in its stores" />
      </div>
      <Rows rows={rows} />
    </>
  );
}

function leaderLine(s: SettlementSummary, ticksPerDay: number): string {
  if (s.leader === undefined) {
    return s.election_tick !== undefined ? `nobody yet; choosing on day ${Math.floor(s.election_tick / ticksPerDay) + 1}` : "nobody yet";
  }
  const who = controller.describe(s.leader);
  const trust = `trusted ${Math.round((s.acceptance ?? 0) * 100)}%`;
  if (s.form === "hereditary") return `${who}, for life (${trust})`;
  if ((s.council?.length ?? 0) > 0) return `${who} and a council of ${s.council!.length} (${trust})`;
  return `${who} (${trust})`;
}

function Person({ id, role }: { id: number; role: string }) {
  const select = useUi((s) => s.select);
  return (
    <li>
      <button
        className="glass-chip flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-sm"
        onClick={() => {
          select(id);
          controller.focus(id);
        }}
      >
        <span>{controller.describe(id)}</span>
        <span className="text-xs text-stone-300">{role}</span>
      </button>
    </li>
  );
}

function People({ s }: { s: SettlementSummary }) {
  const people: { id: number; role: string }[] = [];
  if (s.leader !== undefined) people.push({ id: s.leader, role: s.form === "hereditary" ? "ruler" : "leader" });
  for (const c of s.council ?? []) people.push({ id: c, role: "council" });
  if (s.heir !== undefined) people.push({ id: s.heir, role: "heir" });
  for (const t of s.schools ?? []) people.push({ id: t, role: "teacher" });
  return (
    <>
      <p className="text-sm text-stone-200">
        {s.residents} {s.residents === 1 ? "person lives" : "people live"} here.
      </p>
      {people.length ? (
        <ul className="space-y-1.5">
          {people.map((p) => (
            <Person key={`${p.id}-${p.role}`} id={p.id} role={p.role} />
          ))}
        </ul>
      ) : (
        <p className="text-sm text-stone-300">Nobody holds an office yet. Pick a resident from People in the left rail.</p>
      )}
    </>
  );
}

function Buildings({ list }: { list: { id: number; kind: string }[] }) {
  const select = useUi((s) => s.select);
  if (!list.length) return <p className="text-sm text-stone-300">No buildings known here yet.</p>;
  const counts = new Map<string, number>();
  for (const b of list) counts.set(b.kind, (counts.get(b.kind) ?? 0) + 1);
  return (
    <>
      <p className="text-sm text-stone-200">
        {[...counts].map(([k, n]) => `${n} × ${recipeName(k).replace(/^an? /, "")}`).join(", ")}
      </p>
      <ul className="space-y-1.5">
        {list.map((b) => (
          <li key={b.id}>
            <button
              className="glass-chip flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-sm"
              onClick={() => {
                select(b.id);
                controller.focus(b.id);
              }}
            >
              <span className="first-letter:uppercase">{recipeName(b.kind).replace(/^an? /, "")}</span>
              <span className="text-xs text-stone-300">#{b.id}</span>
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

function Stock({ s, status, buildings }: { s: SettlementSummary; status: WorldStatus; buildings: { id: number; kind: string }[] }) {
  const select = useUi((st) => st.select);
  const stores = buildings.filter((b) => b.kind === "store_pit");
  const trade = status.population.trade;
  return (
    <>
      <div className="grid grid-cols-2 gap-2">
        <Stat label="Food stored" value={s.stored_food} />
        <Stat label="Stores" value={stores.length} />
      </div>
      {trade && trade.exchanges > 0 && (
        <p className="text-sm text-stone-200">
          Across the world: {trade.exchanges} swaps{trade.markets > 0 && `, ${trade.markets} meeting place${trade.markets === 1 ? "" : "s"} for trade`}
          {trade.money && `, ${trade.money.replace(/_/g, " ")} used as money`}.
        </p>
      )}
      {stores.length > 0 && (
        <ul className="space-y-1.5">
          {stores.map((b) => (
            <li key={b.id}>
              <button className="glass-chip w-full rounded-xl px-3 py-2 text-left text-sm" onClick={() => select(b.id)}>
                Open store #{b.id} to see what it holds
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
