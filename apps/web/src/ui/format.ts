export function clock(minuteOfDay: number): string {
  const h = Math.floor(minuteOfDay / 60);
  const m = minuteOfDay % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

export function ageYears(birthTick: number, nowTick: number, ticksPerDay: number): number {
  return Math.floor((nowTick - birthTick) / (ticksPerDay * 365));
}

export function speedLabel(speed: number, max: boolean): string {
  if (max) return "max speed";
  return `${speed >= 1 ? speed.toFixed(0) : speed.toFixed(2)}x`;
}

export function lifeStage(years: number): string {
  if (years < 3) return "infant";
  if (years < 12) return "child";
  if (years < 16) return "adolescent";
  if (years < 55) return "adult";
  return "elder";
}

export function pct(v: number): string {
  return `${Math.round(Math.min(1, Math.max(0, v)) * 100)}%`;
}

/** Rupees: paise precision from ₹1 up, more digits for the tiny cost of a single call. */
export function rupees(v: number): string {
  if (v === 0) return "₹0";
  if (Math.abs(v) < 0.0001) return "<₹0.0001";
  if (Math.abs(v) >= 1) return `₹${v.toLocaleString("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  return `₹${Number(v.toPrecision(2))}`;
}
