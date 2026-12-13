import { useQuery } from "@tanstack/react-query";
import { fetchEntity } from "../../net/api";
import { useUi } from "../../state/store";
import { controller } from "../../world3d/controller";
import { Icon, type IconName } from "./Icon";
import { shellSettings, useShellSettings } from "./presence";

/** Bottom centre: camera tools for the selection, and the panel auto-hide switch. */
export function ToolCluster() {
  const selected = useUi((s) => s.selected);
  const settlement = useUi((s) => s.settlement);
  const follow = useUi((s) => s.follow);
  const setFollow = useUi((s) => s.setFollow);
  const status = useUi((s) => s.status);
  const { autoHide } = useShellSettings();
  // Shares the inspector's query, so it adds no requests.
  const { data } = useQuery({ queryKey: ["entity", selected], queryFn: () => fetchEntity(selected as number), enabled: selected !== null, refetchInterval: 1000, retry: false });
  const canFollow = selected !== null && !!data?.locomotion;
  const place = settlement !== null ? status?.population.settlements?.find((s) => s.id === settlement) : undefined;

  const centre = () => {
    if (selected !== null) controller.focus(selected);
    else if (place) controller.view()?.lookAt(place.x, place.y);
  };

  return (
    <div role="toolbar" aria-label="View tools" className="glass shell-fade from-bottom pointer-events-auto flex items-center gap-1.5 rounded-full p-2">
      <Tool icon="focus" label="Centre on selection" onClick={centre} disabled={selected === null && !place} />
      <Tool icon="follow" label="Follow with camera" pressed={follow} onClick={() => setFollow(!follow)} disabled={!canFollow} />
      <Tool icon="reset" label="Whole world" onClick={() => { setFollow(false); controller.view()?.resetView(); }} />
      <span className="mx-0.5 h-6 w-px bg-white/20" aria-hidden />
      <Tool
        icon={autoHide ? "eyeOff" : "eye"}
        label={autoHide ? "Panels fade when idle (click to keep them)" : "Panels always shown (click to let them fade)"}
        pressed={autoHide}
        onClick={() => shellSettings.update({ autoHide: !autoHide })}
      />
    </div>
  );
}

function Tool({ icon, label, onClick, pressed, disabled }: { icon: IconName; label: string; onClick: () => void; pressed?: boolean; disabled?: boolean }) {
  return (
    <button
      className={`grid h-11 w-11 place-items-center rounded-full transition-colors disabled:opacity-35 ${pressed ? "accent" : "glass-chip"}`}
      onClick={onClick}
      aria-label={label}
      title={label}
      aria-pressed={pressed}
      disabled={disabled}
    >
      <Icon name={icon} size={20} />
    </button>
  );
}
