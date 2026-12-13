import { useId, useRef, type ReactNode } from "react";

/** Pill tabs with arrow-key movement (WAI-ARIA tabs pattern, automatic activation). */
export function Tabs<T extends string>({
  tabs,
  value,
  onChange,
  label,
  children,
}: {
  tabs: { id: T; label: string }[];
  value: T;
  onChange: (t: T) => void;
  label: string;
  children: ReactNode;
}) {
  const base = useId();
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const index = Math.max(0, tabs.findIndex((t) => t.id === value));
  const move = (to: number) => {
    const n = (to + tabs.length) % tabs.length;
    onChange(tabs[n]!.id);
    refs.current[n]?.focus();
  };
  return (
    <>
      <div
        role="tablist"
        aria-label={label}
        className="flex gap-1 rounded-full bg-black/20 p-1"
        onKeyDown={(e) => {
          if (e.key === "ArrowRight") move(index + 1);
          else if (e.key === "ArrowLeft") move(index - 1);
          else if (e.key === "Home") move(0);
          else if (e.key === "End") move(tabs.length - 1);
          else return;
          e.preventDefault();
        }}
      >
        {tabs.map((t, i) => {
          const on = t.id === value;
          return (
            <button
              key={t.id}
              ref={(el) => {
                refs.current[i] = el;
              }}
              role="tab"
              id={`${base}-tab-${t.id}`}
              aria-selected={on}
              aria-controls={`${base}-panel`}
              tabIndex={on ? 0 : -1}
              className={`flex-1 rounded-full px-3 py-1.5 text-sm transition-colors ${on ? "accent font-semibold" : "text-stone-200 hover:bg-white/10"}`}
              onClick={() => onChange(t.id)}
            >
              {t.label}
            </button>
          );
        })}
      </div>
      <div role="tabpanel" id={`${base}-panel`} aria-labelledby={`${base}-tab-${value}`} className="mt-3 space-y-4">
        {children}
      </div>
    </>
  );
}

/** A big-number tile, as in the inspector's header row. */
export function Stat({ label, value, hint }: { label: string; value: ReactNode; hint?: string }) {
  return (
    <div className="glass-chip flex flex-col items-center rounded-2xl px-2 py-2.5 text-center" title={hint}>
      <span className="text-lg font-semibold tabular-nums leading-tight">{value}</span>
      <span className="text-xs text-stone-300">{label}</span>
    </div>
  );
}
