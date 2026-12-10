/**
 * Timing for interpolating movers between host frames. Each frame gives absolute positions;
 * a mover is drawn sliding from where it was shown when the frame arrived to the new
 * position, over the expected time until positions next change.
 *
 * Positions only change when the world ticks. At low speeds the host ticks less often than
 * it publishes frames (1x is one tick per second, frames are 4 per second), so the slide
 * must span the tick interval, or a mover covers a whole tick's distance in one frame and
 * then stands still for the rest of the second.
 */
export class FrameClock {
  private lastAt = 0;
  /** Smoothed real time between frames that moved the world, in ms. */
  private gap: number;
  /** Real time per tick from the host's clock settings, in ms. 0 when unknown or unbounded. */
  private tickMs = 0;

  constructor(initialGapMs = 250) {
    this.gap = initialGapMs;
  }

  /** Expected duration of the current slide, in ms. */
  interval(): number {
    return Math.min(15_000, Math.max(this.gap, this.tickMs));
  }

  /** Progress through the current segment, 0..1. 1 when no frame has arrived yet. */
  alpha(now: number): number {
    if (!this.lastAt) return 1;
    return Math.min(1, (now - this.lastAt) / this.interval());
  }

  /**
   * Call once when a frame with a new tick arrives, before moving any mover. Returns the
   * progress the previous segment had reached, which is where each mover is drawn now: the
   * new segment must start there. Reading alpha after this call would always return 0 and
   * restart every mover from the start of its old segment.
   */
  frame(now: number): number {
    const reached = this.alpha(now);
    if (this.lastAt) {
      const gap = Math.min(2000, Math.max(30, now - this.lastAt));
      this.gap = this.gap * 0.8 + gap * 0.2;
    }
    this.lastAt = now;
    return reached;
  }

  /** Host clock: ticks per real second, or null when paused or at maximum speed. */
  setTickRate(ticksPerSecond: number | null): void {
    this.tickMs = ticksPerSecond && ticksPerSecond > 0 ? 1000 / ticksPerSecond : 0;
  }

  /** After a snapshot: show positions as they are until the next frame. */
  reset(): void {
    this.lastAt = 0;
  }
}

/**
 * Movers jumping further than this between two frames (tiles) are placed, not slid: at very
 * high speeds a straight slide would cut across water the host's path went around.
 */
export const MAX_SLIDE_TILES = 8;
