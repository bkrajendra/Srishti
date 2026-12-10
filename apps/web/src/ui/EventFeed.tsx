import { useUi } from "../state/store";

export function EventFeed() {
  const notices = useUi((s) => s.notices);
  return (
    <section aria-label="Recent events" className="space-y-1">
      <h2 className="text-sm font-semibold text-stone-300">Events</h2>
      {notices.length === 0 ? (
        <p className="text-xs text-stone-500">Nothing notable yet.</p>
      ) : (
        <ul className="max-h-48 space-y-0.5 overflow-y-auto text-xs" aria-live="polite">
          {notices.map((n) => (
            <li key={n.id} className="text-stone-300">
              <span className="text-stone-500">t{n.tick.toLocaleString("en-IN")}</span> {n.text}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
