import { useEffect } from "react";
import { Shell } from "../ui/shell/Shell";
import { controller } from "../world3d/controller";
import { WorldView } from "../world3d/WorldView";

export function App() {
  useEffect(() => {
    controller.start();
    return () => controller.stop();
  }, []);

  return (
    <Shell>
      <main className="absolute inset-0">
        <WorldView />
      </main>
    </Shell>
  );
}
