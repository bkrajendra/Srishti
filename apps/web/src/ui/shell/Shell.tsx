import { useEffect, useRef, useState } from "react";
import { music } from "../../audio/music";
import { control } from "../../net/api";
import { useUi, type PanelId } from "../../state/store";
import { Inspector } from "../Inspector";
import { Notices } from "../Notices";
import { Icon, type IconName } from "./Icon";
import { Minimap } from "./Minimap";
import { HistoryPanel, MindsPanel, NaturePanel, OverviewPanel, PeoplePanel, SettingsPanel, SettlementsPanel } from "./Panels";
import { PlaybackBar, runAdmin } from "./PlaybackBar";
import { usePresence } from "./presence";
import { SettlementCard } from "./Settlement";
import { ToolCluster } from "./ToolCluster";
import { HostNotice, SystemPill, WorldPill } from "./TopBar";

const RAIL: { id: PanelId; icon: IconName; title: string; body: () => React.ReactNode }[] = [
  { id: "overview", icon: "home", title: "World overview", body: () => <OverviewPanel /> },
  { id: "people", icon: "people", title: "People", body: () => <PeoplePanel /> },
  { id: "settlements", icon: "settlement", title: "Settlements", body: () => <SettlementsPanel /> },
  { id: "nature", icon: "paw", title: "Animals and land", body: () => <NaturePanel /> },
  { id: "history", icon: "book", title: "History", body: () => <HistoryPanel /> },
  { id: "minds", icon: "chart", title: "Minds and spend", body: () => <MindsPanel /> },
  { id: "settings", icon: "sliders", title: "Settings", body: () => <SettingsPanel /> },
];

/** True when a key press belongs to a form field rather than to the shell. */
function typing(t: EventTarget | null): boolean {
  const el = t as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "SELECT" || el.tagName === "TEXTAREA" || el.isContentEditable);
}

/**
 * Floating glass panels over the full-screen world. The left rail opens one flyout at a time;
 * the inspector card appears on the right only when something is selected. Ambient panels fade
 * while the viewer watches the world and come back on any movement (see presence.ts).
 */
export function Shell({ children }: { children: React.ReactNode }) {
  const panel = useUi((s) => s.panel);
  const togglePanel = useUi((s) => s.togglePanel);
  const setPanel = useUi((s) => s.setPanel);
  const presence = usePresence();
  const [zen, setZen] = useState(false);
  const flyoutRef = useRef<HTMLElement>(null);
  const openedByKey = useRef(false);

  useEffect(() => music.init(), []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey || typing(e.target)) return;
      const ui = useUi.getState();
      if (e.key === "Escape") {
        if (ui.panel) ui.setPanel(null);
        else if (ui.selected !== null) ui.select(null);
        else if (ui.settlement !== null) ui.selectSettlement(null);
        else return;
      } else if (e.key === " " && !(e.target instanceof HTMLButtonElement)) {
        const s = ui.status;
        if (!s) return;
        void runAdmin(s.paused ? control.resume : control.pause);
      } else if (/^[1-7]$/.test(e.key)) {
        openedByKey.current = true;
        ui.togglePanel(RAIL[Number(e.key) - 1]!.id);
      } else if (e.key === "h" || e.key === "H") {
        setZen((z) => !z);
      } else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // A tap on the world (not a drag of the camera) closes the open flyout.
  useEffect(() => {
    let down: { x: number; y: number } | null = null;
    const onDown = (e: PointerEvent) => {
      down = e.target instanceof HTMLCanvasElement && e.target.dataset.world !== undefined ? { x: e.clientX, y: e.clientY } : null;
    };
    const onUp = (e: PointerEvent) => {
      if (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 6) useUi.getState().setPanel(null);
      down = null;
    };
    window.addEventListener("pointerdown", onDown);
    window.addEventListener("pointerup", onUp);
    return () => {
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("pointerup", onUp);
    };
  }, []);

  // Keyboard users land in the flyout they opened.
  useEffect(() => {
    if (panel && openedByKey.current) flyoutRef.current?.focus();
    openedByKey.current = false;
  }, [panel]);

  const open = RAIL.find((r) => r.id === panel);
  const asleep = zen || presence !== "awake";
  const away = zen || presence === "away";

  return (
    <div className={`relative h-full w-full overflow-hidden ${asleep ? "shell-asleep" : ""} ${away ? "shell-away" : ""}`}>
      {children}
      <div className="pointer-events-none absolute inset-0 text-stone-50">
        <div className="absolute inset-x-4 top-4 flex items-start justify-between gap-4">
          <WorldPill />
          <SystemPill />
        </div>
        <div className="absolute inset-x-0 top-20">
          <HostNotice />
        </div>

        <nav
          aria-label="Panels"
          className="glass shell-fade from-left pointer-events-auto absolute top-24 left-4 flex flex-col gap-1.5 rounded-full p-2"
          onKeyDown={(e) => {
            if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
            const items = [...e.currentTarget.querySelectorAll("button")];
            const i = items.indexOf(document.activeElement as HTMLButtonElement);
            items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
            e.preventDefault();
          }}
        >
          {RAIL.map((r, i) => {
            const on = panel === r.id;
            return (
              <button
                key={r.id}
                className={`grid h-12 w-12 place-items-center rounded-full transition-colors ${on ? "accent shadow-md shadow-black/20" : "text-stone-100 hover:bg-white/12"}`}
                aria-label={r.title}
                aria-expanded={on}
                aria-controls="flyout"
                title={`${r.title} (${i + 1})`}
                onClick={(e) => {
                  openedByKey.current = e.detail === 0;
                  togglePanel(r.id);
                }}
              >
                <Icon name={r.icon} size={22} />
              </button>
            );
          })}
        </nav>

        {open && (
          <section
            id="flyout"
            ref={flyoutRef}
            tabIndex={-1}
            aria-label={open.title}
            key={open.id}
            className="glass shell-fade keep from-left shell-pop pointer-events-auto absolute top-24 left-[5.75rem] flex max-h-[calc(100%-6rem-7.5rem)] w-[22rem] flex-col rounded-[1.75rem] outline-none"
          >
            <header className="flex items-center gap-3 px-5 pt-4 pb-2">
              <Icon name={open.icon} size={20} className="text-[var(--accent)]" />
              <h2 className="flex-1 text-base font-semibold">{open.title}</h2>
              <button className="glass-chip grid h-8 w-8 place-items-center rounded-full" onClick={() => setPanel(null)} aria-label={`Close ${open.title}`} title="Close (Esc)">
                <Icon name="close" size={15} />
              </button>
            </header>
            <div className="thin-scroll min-h-0 flex-1 overflow-y-auto px-3 pb-4">{open.body()}</div>
          </section>
        )}

        <div className="absolute top-24 right-4 bottom-4 flex flex-col items-end gap-3">
          <div className="flex min-h-0 flex-1 flex-col items-end">
            <Inspector />
            <SettlementCard />
          </div>
          <Minimap />
        </div>

        <div className="absolute bottom-4 left-4 flex items-end gap-3">
          <PlaybackBar />
          <ToolCluster />
        </div>
        <Notices />
      </div>
    </div>
  );
}
