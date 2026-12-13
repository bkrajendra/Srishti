import { create } from "zustand";
import type { EntityId, HistoryEvent, WorldStatus } from "../net/protocol";
import type { Alert } from "../ui/alerts";

export type ConnectionState =
  | { kind: "connecting"; attempt: number }
  | { kind: "connected"; since: number }
  | { kind: "disconnected"; attempt: number; retryInMs: number; reason: string };

/** A live notice on screen: a toast at the bottom left or the centred banner. */
export interface ShownAlert extends Alert {
  id: number;
  /** performance.now() when it appeared. */
  at: number;
}

/** Toasts kept in memory; the viewer's setting decides how many of the newest are shown. */
export const MAX_TOASTS_KEPT = 5;
/** Banners waiting behind the one on screen; more than this become toasts. */
export const MAX_BANNERS_QUEUED = 2;

export interface Notice {
  id: number;
  text: string;
  tick: number;
}

/** Flyouts opened from the left rail; one at a time. */
export type PanelId = "overview" | "people" | "settlements" | "nature" | "history" | "minds" | "settings";

/** UI state only. Authoritative world state lives on the host; the 3D scene keeps its own copy of transforms. */
interface UiState {
  connection: ConnectionState;
  status: WorldStatus | null;
  selected: EntityId | null;
  /** A settlement shown in the inspector card, by settlement id; exclusive with `selected`. */
  settlement: number | null;
  /** The rail flyout on screen, if any. */
  panel: PanelId | null;
  follow: boolean;
  /** Human roster for quick selection: id and name, from the last snapshot. */
  humans: { id: EntityId; name: string }[];
  notices: Notice[];
  toasts: ShownAlert[];
  /** The banner on screen first, then any waiting. */
  banners: ShownAlert[];
  setConnection: (c: ConnectionState) => void;
  setStatus: (s: WorldStatus) => void;
  select: (id: EntityId | null) => void;
  selectSettlement: (id: number | null) => void;
  /** Opens a flyout, or closes it when it is already open. */
  togglePanel: (p: PanelId) => void;
  setPanel: (p: PanelId | null) => void;
  setFollow: (f: boolean) => void;
  setHumans: (h: { id: EntityId; name: string }[]) => void;
  pushEvent: (e: HistoryEvent, text: string) => void;
  /** Shows an alert; returns false when a banner had to fall back to a toast. */
  pushAlert: (a: Alert) => boolean;
  dismissToast: (id: number) => void;
  dismissBanner: (id: number) => void;
}

let alertSeq = 0;

const MAX_NOTICES = 30;

export const useUi = create<UiState>((set) => ({
  connection: { kind: "connecting", attempt: 0 },
  status: null,
  selected: null,
  settlement: null,
  panel: null,
  follow: false,
  humans: [],
  notices: [],
  toasts: [],
  banners: [],
  setConnection: (connection) => set({ connection }),
  setStatus: (status) => set({ status }),
  select: (selected) => set(selected === null ? { selected } : { selected, settlement: null }),
  selectSettlement: (settlement) => set(settlement === null ? { settlement } : { settlement, selected: null, follow: false }),
  togglePanel: (p) => set((s) => ({ panel: s.panel === p ? null : p })),
  setPanel: (panel) => set({ panel }),
  setFollow: (follow) => set({ follow }),
  setHumans: (humans) => set({ humans }),
  pushEvent: (e, text) =>
    set((s) => ({ notices: [{ id: e.seq, text, tick: e.tick }, ...s.notices].slice(0, MAX_NOTICES) })),
  pushAlert: (a) => {
    const shown: ShownAlert = { ...a, id: ++alertSeq, at: performance.now() };
    let asBanner = a.banner;
    set((s) => {
      if (asBanner && s.banners.length <= MAX_BANNERS_QUEUED) return { banners: [...s.banners, shown] };
      asBanner = false;
      return { toasts: [...s.toasts, { ...shown, banner: false }].slice(-MAX_TOASTS_KEPT) };
    });
    return asBanner === a.banner;
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
  dismissBanner: (id) => set((s) => ({ banners: s.banners.filter((b) => b.id !== id) })),
}));
