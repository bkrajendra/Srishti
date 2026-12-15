/**
 * Drives the loading screen in index.html. Each step is marked done (or failed, which still
 * counts as settled) as the observer comes up; once all are settled and one frame with
 * them has been drawn, the screen fades out and is removed.
 */
export type BootStep = "app" | "connect" | "land" | "people" | "animals";

const ORDER: readonly BootStep[] = ["app", "connect", "land", "people", "animals"];
/** Share of the bar each step fills; people and animals are the big downloads. */
const WEIGHT: Record<BootStep, number> = { app: 15, connect: 10, land: 20, people: 35, animals: 20 };
const SLOW_MS = 25_000;

const settled = new Set<BootStep>();
let finished = false;
let waitForFrame: ((done: () => void) => void) | null = null;
let slowTimer: ReturnType<typeof setTimeout> | null = null;

const root = (): HTMLElement | null => document.getElementById("boot");

function render(): void {
  const el = root();
  if (!el) return;
  let pct = 0;
  for (const step of ORDER) {
    if (settled.has(step)) pct += WEIGHT[step];
    // Unsettled steps are all in flight at once (models download while the stream connects).
    else el.querySelector(`li[data-step="${step}"]`)?.classList.add("active");
  }
  const fill = el.querySelector<HTMLElement>(".fill");
  if (fill) fill.style.width = `${Math.max(4, pct)}%`;
}

export function bootStep(step: BootStep, outcome: "done" | "failed" = "done"): void {
  if (finished || settled.has(step)) return;
  settled.add(step);
  const li = root()?.querySelector<HTMLElement>(`li[data-step="${step}"]`);
  if (li) {
    li.classList.remove("active");
    li.classList.add(outcome);
    if (outcome === "failed") li.textContent += " (simple shapes for now)";
  }
  render();
  if (settled.size === ORDER.length) {
    if (waitForFrame) waitForFrame(finish);
    else finish();
  }
}

/** Shown under the steps, e.g. while the connection retries. Empty clears it. */
export function bootNote(text: string): void {
  if (finished) return;
  const note = root()?.querySelector<HTMLElement>(".note");
  if (note && !note.querySelector("button")) note.textContent = text;
}

/** Lets the scene delay the fade until it has drawn a frame with everything in place. */
export function bootFrameGate(gate: (done: () => void) => void): void {
  waitForFrame = gate;
}

export function bootStarted(): void {
  if (slowTimer || finished) return;
  slowTimer = setTimeout(() => {
    const note = root()?.querySelector<HTMLElement>(".note");
    if (finished || !note) return;
    note.textContent = "This is taking longer than usual.";
    const skip = document.createElement("button");
    skip.type = "button";
    skip.textContent = "Show the world now";
    skip.addEventListener("click", finish);
    note.append(skip);
  }, SLOW_MS);
  render();
}

export function bootFinished(): boolean {
  return finished;
}

function finish(): void {
  if (finished) return;
  finished = true;
  if (slowTimer) clearTimeout(slowTimer);
  const el = root();
  if (!el) return;
  el.classList.add("done");
  el.setAttribute("aria-busy", "false");
  setTimeout(() => el.remove(), 700);
}
