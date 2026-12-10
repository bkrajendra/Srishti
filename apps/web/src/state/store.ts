import { create } from "zustand";
import type { EntityId, HistoryEvent, WorldStatus } from "../net/protocol";

export type ConnectionState =
  | { kind: "connecting"; attempt: number }
  | { kind: "connected"; since: number }
  | { kind: "disconnected"; attempt: number; retryInMs: number; reason: string };

export interface Notice {
  id: number;
  text: string;
  tick: number;
}

/** UI state only. Authoritative world state lives on the host; the 3D scene keeps its own copy of transforms. */
interface UiState {
  connection: ConnectionState;
  status: WorldStatus | null;
  selected: EntityId | null;
  follow: boolean;
  /** Human roster for quick selection: id and name, from the last snapshot. */
  humans: { id: EntityId; name: string }[];
  notices: Notice[];
  setConnection: (c: ConnectionState) => void;
  setStatus: (s: WorldStatus) => void;
  select: (id: EntityId | null) => void;
  setFollow: (f: boolean) => void;
  setHumans: (h: { id: EntityId; name: string }[]) => void;
  pushEvent: (e: HistoryEvent, text: string) => void;
}

const MAX_NOTICES = 30;

export const useUi = create<UiState>((set) => ({
  connection: { kind: "connecting", attempt: 0 },
  status: null,
  selected: null,
  follow: false,
  humans: [],
  notices: [],
  setConnection: (connection) => set({ connection }),
  setStatus: (status) => set({ status }),
  select: (selected) => set({ selected }),
  setFollow: (follow) => set({ follow }),
  setHumans: (humans) => set({ humans }),
  pushEvent: (e, text) =>
    set((s) => ({ notices: [{ id: e.seq, text, tick: e.tick }, ...s.notices].slice(0, MAX_NOTICES) })),
}));
