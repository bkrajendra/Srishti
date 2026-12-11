import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { fetchCall, fetchCalls } from "../net/api";
import type { CallOutcome, EntityId, LlmCall } from "../net/protocol";
import { useUi } from "../state/store";
import { controller } from "../world3d/controller";
import { rupees } from "./format";
import { GOAL_NAMES, TRIGGER_NAMES } from "./narrate";

const OUTCOMES: CallOutcome[] = ["accepted", "rejected", "unparsable", "timeout", "error", "skipped"];

const OUTCOME_STYLE: Record<CallOutcome, string> = {
  accepted: "text-emerald-300",
  rejected: "text-amber-300",
  unparsable: "text-orange-300",
  timeout: "text-red-300",
  error: "text-red-300",
  skipped: "text-stone-400",
};

/**
 * The model call audit log: every time someone stopped to think, which model answered, what
 * it cost and what came of it. With `entity`, one person's calls; otherwise the world's.
 */
export function LlmCalls({ entity }: { entity?: EntityId }) {
  const ticksPerDay = useUi((s) => s.status?.ticks_per_day ?? 1440);
  const [outcome, setOutcome] = useState<CallOutcome | "">("");
  const [open, setOpen] = useState<number | null>(null);
  const q = useInfiniteQuery({
    queryKey: ["llm-calls", entity ?? "world", outcome],
    queryFn: ({ pageParam }) => fetchCalls({ entity, outcome: outcome || undefined, before: pageParam, limit: 20 }),
    initialPageParam: undefined as number | undefined,
    getNextPageParam: (last) => last.next_before,
    refetchInterval: 10_000,
    retry: false,
  });
  const calls = q.data?.pages.flatMap((p) => p.calls) ?? [];
  const day = (tick: number) => Math.floor(tick / ticksPerDay);
  const tokens = calls.reduce((n, c) => n + c.tokens_in + c.tokens_out, 0);
  const cost = calls.reduce((n, c) => n + (c.cost_inr ?? 0), 0);

  return (
    <section aria-label="LLM calls" className="space-y-1" data-testid={entity === undefined ? "world-llm-calls" : "llm-calls"}>
      <div className="flex items-center justify-between gap-2">
        <h3 className={entity === undefined ? "text-sm font-semibold text-stone-300" : "text-xs font-semibold uppercase tracking-wide text-stone-500"}>
          LLM calls{entity === undefined ? " (world)" : ""}
        </h3>
        <select
          aria-label="Filter by outcome"
          className="rounded bg-stone-800 px-1 py-0.5 text-xs text-stone-200"
          value={outcome}
          onChange={(e) => setOutcome(e.target.value as CallOutcome | "")}
        >
          <option value="">all outcomes</option>
          {OUTCOMES.map((o) => (
            <option key={o} value={o}>
              {o}
            </option>
          ))}
        </select>
      </div>
      {q.isError && <p className="text-xs text-red-300">Could not load the audit log.</p>}
      {q.isSuccess && calls.length === 0 && <p className="text-xs text-stone-500">No calls recorded{outcome ? ` with outcome ${outcome}` : ""}.</p>}
      {calls.length > 0 && (
        <p className="text-xs text-stone-500">
          {calls.length} shown, {tokens} tokens{cost > 0 && `, ${rupees(cost)}`}
        </p>
      )}
      <ul className="max-h-64 space-y-1 overflow-y-auto text-xs">
        {calls.map((c) => (
          <li key={c.id} className="rounded bg-stone-800/60 px-2 py-1" data-testid="llm-call">
            <button className="w-full text-left" aria-expanded={open === c.id} onClick={() => setOpen(open === c.id ? null : c.id)}>
              <span className="text-stone-500">day {day(c.tick)}</span>
              {entity === undefined && <> · {controller.describe(c.entity)}</>} · {TRIGGER_NAMES[c.trigger]} ·{" "}
              <span className="text-stone-300">{c.model}</span>
              {c.fallback_from && <span className="text-sky-300"> (fallback for {c.fallback_from})</span>} · <span className={OUTCOME_STYLE[c.outcome]}>{c.outcome}</span>
              <span className="text-stone-500">
                {" "}
                · {c.tokens_in}/{c.tokens_out} tok · {c.latency_ms} ms
                {c.cost_inr !== undefined && c.cost_inr > 0 && ` · ${rupees(c.cost_inr)}`}
                {c.attempts !== undefined && c.attempts > 1 && " · retried"}
                {c.finish_reason && c.finish_reason !== "stop" && ` · finish ${c.finish_reason}`}
              </span>
              <span className="block text-stone-400">{summary(c)}</span>
            </button>
            {open === c.id && <CallDetail id={c.id} />}
          </li>
        ))}
      </ul>
      {q.hasNextPage && (
        <button className="rounded bg-stone-800 px-2 py-0.5 text-xs hover:bg-stone-700" disabled={q.isFetchingNextPage} onClick={() => void q.fetchNextPage()}>
          {q.isFetchingNextPage ? "Loading…" : "Older calls"}
        </button>
      )}
    </section>
  );
}

function summary(c: LlmCall): string {
  if (c.outcome === "accepted" && c.goal) {
    const target = c.target !== undefined ? ` (${controller.describe(c.target)})` : "";
    return `${c.trigger === "lead" ? "settlement focus" : "goal"}: ${GOAL_NAMES[c.goal]}${target}. “${c.detail}”`;
  }
  return c.detail;
}

function CallDetail({ id }: { id: number }) {
  const { data, isError } = useQuery({ queryKey: ["llm-call", id], queryFn: () => fetchCall(id), staleTime: Infinity, retry: false });
  if (isError) return <p className="text-red-300">Could not load this call.</p>;
  if (!data) return <p className="text-stone-500">Loading…</p>;
  const when = new Date(data.wall_ms).toLocaleString();
  return (
    <div className="mt-1 space-y-1" data-testid="llm-call-detail">
      <p className="text-stone-500">
        {when} · {data.provider}/{data.model_name || data.model} · prompt v{data.prompt_version} · asked at tick {data.tick}
        {data.applied_tick !== undefined && `, applied at ${data.applied_tick}`}
        {data.finish_reason && ` · finish_reason ${data.finish_reason}`}
        {data.attempts !== undefined && data.attempts > 1 && ` · ${data.attempts} attempts`}
        {data.answered_by && ` · answered by ${data.answered_by}`}
        {data.fallback_from && ` · fallback for ${data.fallback_from}`}
        {data.cost_inr !== undefined && data.cost_inr > 0 && ` · cost ${rupees(data.cost_inr)}`}
      </p>
      {data.from_reasoning && <p className="text-amber-300">The reply text was empty; the answer was read from the model's reasoning.</p>}
      {data.redacted && !data.user_prompt && <p className="text-stone-500">Text not kept: this host records metadata only.</p>}
      {data.redacted && data.user_prompt && <p className="text-stone-500">Text was cut to the host's size limit.</p>}
      {data.system_prompt && <Text label="System prompt" text={data.system_prompt} />}
      {data.user_prompt && <Text label="Prompt" text={data.user_prompt} />}
      {data.first_response !== undefined && <Text label="First reply (unreadable, retried)" text={data.first_response || "(empty)"} />}
      {data.response !== undefined && (
        <Text label="Reply" text={data.response || `(empty: the model returned no answer text${data.finish_reason ? `, finish_reason ${data.finish_reason}` : ""})`} />
      )}
      {data.reasoning && <Text label="Reasoning (model's thinking, not its answer)" text={data.reasoning} />}
      {data.raw_response && <Text label="Raw provider response" text={data.raw_response} />}
    </div>
  );
}

function Text({ label, text }: { label: string; text: string }) {
  return (
    <details>
      <summary className="cursor-pointer text-stone-400">{label}</summary>
      <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded bg-stone-950 p-1 text-[11px] text-stone-300">{text}</pre>
    </details>
  );
}
