import type { CallOutcome, CallsPage, EntityRecord, HistoryEvent, Intervention, InterventionMode, LlmCall, ModelsResponse, RuntimeState } from "./protocol";

import { appUrl } from "./base";

const TOKEN_KEY = "srishti.adminToken";

export function getToken(): string {
  return localStorage.getItem(TOKEN_KEY) ?? "";
}

export function setToken(token: string): void {
  if (token) localStorage.setItem(TOKEN_KEY, token);
  else localStorage.removeItem(TOKEN_KEY);
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

async function request<T>(method: "GET" | "POST", path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const token = getToken();
  if (method === "POST" && token) headers["Authorization"] = `Bearer ${token}`;
  const res = await fetch(appUrl(path), { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  if (!res.ok) {
    let msg = res.statusText;
    try {
      msg = ((await res.json()) as { error?: string }).error ?? msg;
    } catch {
      /* non-JSON error body */
    }
    throw new ApiError(res.status, msg);
  }
  return (await res.json()) as T;
}

/** Clock controls. They are commands to the host; the browser never advances time itself. */
export const control = {
  pause: () => request<RuntimeState>("POST", "/v1/world/pause"),
  resume: () => request<RuntimeState>("POST", "/v1/world/resume"),
  speed: (multiplier: number) => request<RuntimeState>("POST", "/v1/world/speed", { multiplier }),
  maxSpeed: () => request<RuntimeState>("POST", "/v1/world/speed", { max: true }),
  step: (ticks: number) => request<RuntimeState>("POST", "/v1/world/step", { ticks }),
  checkpoint: () => request<RuntimeState>("POST", "/v1/world/checkpoint"),
};

export const fetchEntity = (id: number) => request<EntityRecord>("GET", `/v1/world/entities/${id}`);
export const fetchChronicle = () => request<HistoryEvent[]>("GET", "/v1/world/chronicle");
export const fetchModels = () => request<ModelsResponse>("GET", "/v1/cognition/models");

/** The model call audit log, newest first: the world's, or one person's when `entity` is set. */
export function fetchCalls(opts: { entity?: number; outcome?: CallOutcome; before?: number; limit?: number }) {
  const q = new URLSearchParams();
  if (opts.outcome) q.set("outcome", opts.outcome);
  if (opts.before !== undefined) q.set("before", String(opts.before));
  q.set("limit", String(opts.limit ?? 20));
  const base = opts.entity !== undefined ? `/v1/agents/${opts.entity}/llm-calls` : "/v1/world/llm-calls";
  return request<CallsPage>("GET", `${base}?${q}`);
}

/** One call with its prompt and reply text. */
export const fetchCall = (id: number) => request<LlmCall>("GET", `/v1/world/llm-calls/${id}`);

/** Choose which model thinks for a person; null returns them to the world default. */
export const assignModel = (id: number, model: string | null) =>
  request<{ ok: boolean }>("POST", `/v1/agents/${id}/model`, { model });

/** Set the monthly ₹ cap on priced models (0 = no cap), or null to use the host's configured cap. */
export const setPopulationLimits = (limits: { max_humans?: number; max_animals?: number }) =>
  request<{ ok: boolean }>("POST", "/v1/world/population-limits", limits);

export const setSpendCap = (monthly_cap_inr: number | null) =>
  request<{ ok: boolean }>("POST", "/v1/cognition/spend-cap", { monthly_cap_inr });

/** Observer acts that change the world. Refused by the host unless the world's mode allows them. */
export const acts = {
  intervene: (i: Intervention) => request<{ ok: boolean }>("POST", "/v1/world/interventions", i),
  raiseMode: (mode: InterventionMode) => request<{ ok: boolean }>("POST", "/v1/world/intervention-mode", { mode }),
};
