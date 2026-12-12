import { useEffect } from "react";
import { Chronicle } from "../ui/Chronicle";
import { Controls } from "../ui/Controls";
import { EventFeed } from "../ui/EventFeed";
import { Inspector } from "../ui/Inspector";
import { Interventions } from "../ui/Interventions";
import { LlmCalls } from "../ui/LlmCalls";
import { Notices } from "../ui/Notices";
import { Roster } from "../ui/Roster";
import { Spend } from "../ui/Spend";
import { Limits } from "../ui/Limits";
import { StatusBar } from "../ui/StatusBar";
import { WorldSound } from "../ui/WorldSound";
import { controller } from "../world3d/controller";
import { WorldView } from "../world3d/WorldView";

export function App() {
  useEffect(() => {
    controller.start();
    return () => controller.stop();
  }, []);

  return (
    <div className="flex h-full flex-col">
      <StatusBar />
      <div className="relative flex min-h-0 flex-1">
        <main className="relative min-w-0 flex-1">
          <WorldView />
          <Notices />
        </main>
        <aside className="w-80 shrink-0 space-y-5 overflow-y-auto border-l border-stone-800 bg-stone-900/95 p-4">
          <Controls />
          <WorldSound />
          <Inspector />
          <Roster />
          <EventFeed />
          <Chronicle />
          <Spend />
          <Limits />
          <LlmCalls />
          <Interventions />
        </aside>
      </div>
    </div>
  );
}
