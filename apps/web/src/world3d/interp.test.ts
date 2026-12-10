import { describe, expect, it } from "vitest";
import { FrameClock } from "./interp";

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

/** Mirror of the scene's per-mover logic on one axis. */
function simulate(positions: number[], frameMs: number, sampleAt: number) {
  const clock = new FrameClock(frameMs);
  let from = positions[0]!;
  let to = from;
  const drawn: number[] = [];
  positions.forEach((p, i) => {
    const now = 1000 + i * frameMs;
    const reached = clock.frame(now);
    from = lerp(from, to, reached);
    to = p;
    drawn.push(lerp(from, to, clock.alpha(now + frameMs * sampleAt)));
  });
  return drawn;
}

describe("FrameClock", () => {
  it("starts at the target before any frame", () => {
    expect(new FrameClock().alpha(5000)).toBe(1);
  });

  it("restarts each slide from where the mover is drawn, not from its first position", () => {
    // A walker moving one tile per frame. Halfway through each gap it must be drawn half a
    // tile behind its latest position, never back near the start.
    const drawn = simulate([0, 1, 2, 3, 4, 5], 250, 0.5);
    for (let i = 2; i < drawn.length; i++) {
      expect(drawn[i]).toBeGreaterThan(i - 1);
      expect(drawn[i]).toBeLessThanOrEqual(i);
    }
  });

  it("moves forward monotonically for a walker that never turns back", () => {
    const drawn = simulate([0, 1, 2, 3, 4, 5, 6, 7], 250, 0.25);
    for (let i = 1; i < drawn.length; i++) expect(drawn[i]).toBeGreaterThanOrEqual(drawn[i - 1]!);
  });

  it("adapts the interval to the observed frame gap", () => {
    const c = new FrameClock(250);
    for (let i = 0; i < 40; i++) c.frame(i * 500);
    expect(c.alpha(39 * 500 + 250)).toBeCloseTo(0.5, 1);
  });

  it("spans the tick interval when the host ticks slower than it sends frames", () => {
    // 1x: one tick per second, four frames per second. A slide lasts the whole second.
    const c = new FrameClock(250);
    c.setTickRate(1);
    c.frame(1000);
    expect(c.alpha(1250)).toBeCloseTo(0.25);
    expect(c.alpha(1500)).toBeCloseTo(0.5);
  });

  it("falls back to the frame gap when ticks are faster than frames or the clock is unbounded", () => {
    const c = new FrameClock(250);
    c.setTickRate(100);
    expect(c.interval()).toBe(250);
    c.setTickRate(null);
    expect(c.interval()).toBe(250);
  });

  it("reset shows the snapshot position until the next frame", () => {
    const c = new FrameClock();
    c.frame(100);
    c.reset();
    expect(c.alpha(150)).toBe(1);
  });
});
