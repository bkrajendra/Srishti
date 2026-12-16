// End-to-end check of the browser observer against a real host.
// Usage: node e2e/observer.e2e.cjs http://127.0.0.1:8080 [screenshot.png]
// Also works under a prefix: node e2e/observer.e2e.cjs http://127.0.0.1:8080/live (host with base_path).
// The host must be running with web_dir pointing at apps/web/dist and no admin token.
const { chromium } = require("playwright");

const base = process.argv[2] ?? "http://127.0.0.1:8080";
const shot = process.argv[3];
const fail = (msg) => {
  console.error(`FAIL: ${msg}`);
  process.exit(1);
};
const api = async (method, path, body) => {
  const res = await fetch(base + path, {
    method,
    headers: body ? { "content-type": "application/json" } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  if (!res.ok) fail(`${method} ${path}: ${res.status}`);
  return res.json();
};
const tick = async () => (await api("GET", "/v1/world")).tick;

(async () => {
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 1400, height: 860 }, deviceScaleFactor: 1 });
let page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));

await api("POST", "/v1/world/resume");
await api("POST", "/v1/world/speed", { multiplier: 10 });

await page.goto(base);
await page.getByTestId("connection").filter({ hasText: "Viewer connected" }).waitFor({ timeout: 15000 });
await page.getByTestId("world-state").filter({ hasText: "running" }).waitFor();
await page.waitForFunction(() => (window.__srishti?.counts().human ?? 0) > 0, null, { timeout: 15000 });
// The loading screen goes once the land, people and animals are drawn.
await page.locator("#boot").waitFor({ state: "detached", timeout: 30000 });
console.log("loading screen dismissed");
const counts = await page.evaluate(() => window.__srishti.counts());
const world = await api("GET", "/v1/world");
if (counts.human !== world.humans) fail(`rendered ${counts.human} humans, host has ${world.humans}`);
console.log("rendered instances:", JSON.stringify(counts));

// Live viewer count: this tab is one; a second stream client shows up and leaves again.
const watching = (n) => page.locator(`[data-testid="watching"][data-count="${n}"]`);
await watching(1).waitFor({ timeout: 5000 });
const extra = new WebSocket(base.replace(/^http/, "ws") + "/v1/world/stream");
await new Promise((ok, no) => ((extra.onopen = ok), (extra.onerror = no)));
await watching(2).waitFor({ timeout: 5000 });
extra.close();
await watching(1).waitFor({ timeout: 5000 });
console.log("viewer count follows connections");

// Background music: served by the host, starts after a gesture, volume persists per browser.
const mp3 = await fetch(base + "/audio/music/playlist.json").then((r) => r.json());
const firstTrack = await fetch(`${base}/audio/music/${mp3.tracks[0].file}`, { headers: { range: "bytes=0-1023" } });
if (firstTrack.status !== 206) fail(`music track range request returned ${firstTrack.status}`);
await page.getByTestId("connection").click();
await page.waitForFunction(() => window.__srishtiMusic.state().status === "playing" && window.__srishtiMusic.state().time > 0, null, { timeout: 10000 });
// Panels live in the left rail; each opens one flyout (the shell, ui/shell).
const rail = (name) => page.getByRole("navigation", { name: "Panels" }).getByRole("button", { name, exact: true });
const openPanel = async (name) => {
  if ((await rail(name).getAttribute("aria-expanded")) !== "true") await rail(name).click();
};
const tab = (name) => page.getByRole("tab", { name, exact: true }).click();
await openPanel("Settings");
await page.getByTestId("music-volume").fill("45");
const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("srishti.sound.v1")));
if (saved.volume !== 0.45 || !saved.playing) fail(`sound settings not saved: ${JSON.stringify(saved)}`);
await page.getByTestId("music-toggle").click();
await page.waitForFunction(() => window.__srishtiMusic.state().status === "stopped");
await page.getByTestId("music-toggle").click();
await page.waitForFunction(() => window.__srishtiMusic.state().status === "playing");
console.log("music:", JSON.stringify(await page.evaluate(() => window.__srishtiMusic.state())));

// Select a person from the roster; the inspector loads their record from the host.
await openPanel("People");
const firstPerson = page.getByRole("region", { name: "Population" }).getByRole("button").first();
const name = (await firstPerson.textContent()).trim();
await firstPerson.click();
await page.getByTestId("inspector-title").filter({ hasText: name }).waitFor();
console.log("inspector shows", name);
// M1: the inspector shows inner state and the roster shows the population breakdown.
await page.getByTestId("needs").getByRole("meter", { name: "Thirst" }).waitFor();
await tab("Life");
await page.getByTestId("family").filter({ hasText: "Generation" }).waitFor();
const pop = await page.getByTestId("population").textContent();
if (!/adult/.test(pop)) fail(`population line lacks stages: ${pop}`);
console.log("population:", pop.trim());

// M2: skills and knowledge in the inspector, and the world's know-how in the roster.
await tab("Skills");
await page.getByTestId("knowledge").getByRole("meter", { name: "Toolmaking" }).waitFor();
await openPanel("World overview");
const know = await page.getByTestId("world-knowledge").textContent();
if (!/Know-how/.test(know) || !/Buildings/.test(know)) fail(`world knowledge line missing: ${know}`);
console.log("knowledge:", know.trim());

// M3a: standing and memories in the inspector, and the world chronicle.
await tab("Life");
await page.getByTestId("social").getByRole("meter", { name: "Reputation" }).waitFor();
await openPanel("History");
await tab("Chronicle");
await page.getByTestId("chronicle").filter({ hasText: "World created" }).waitFor({ timeout: 15000 });
console.log("chronicle shows the world's creation");

// Model call audit: the world log and the selected person's calls are shown (possibly empty
// this early at 1x).
await openPanel("Minds and spend");
await page.getByTestId("world-llm-calls").waitFor({ timeout: 15000 });
await tab("Mind");
await page.getByTestId("llm-calls").waitFor({ timeout: 15000 });
console.log("LLM call audit sections shown");
// M3b: the inspector shows the person's mind and who thinks for them; status shows minds.
await page.getByTestId("mind").waitFor();
await page.getByTestId("model-select").locator("option[value=scripted]").waitFor({ state: "attached" });
await page.getByTestId("cognition").filter({ hasText: "Minds:" }).waitFor({ timeout: 15000 });
console.log("mind and model selector shown");
// M4a: the settlements flyout lists settlements (none yet in a new world).
await openPanel("Settlements");
await page.getByTestId("settlements").waitFor();
// Escape closes the flyout first, then the inspector.
await page.keyboard.press("Escape");
await page.locator("#flyout").waitFor({ state: "detached" });
await openPanel("People");
await page.waitForTimeout(1500);
if (shot) await page.screenshot({ path: shot });

// Movers glide forward between frames. A mover must never be drawn jumping back to an old
// position (the interpolation once restarted every slide from the snapshot position).
await api("POST", "/v1/world/speed", { multiplier: 1 });
await page.waitForTimeout(2000);
{
  const samples = await page.evaluate(async () => {
    const out = [];
    for (let i = 0; i < 80; i++) {
      out.push(window.__srishti.moverPositions());
      await new Promise((r) => setTimeout(r, 50));
    }
    return out;
  });
  let worst = 0;
  for (let i = 1; i < samples.length; i++) {
    for (const [id, [x, y]] of Object.entries(samples[i])) {
      const prev = samples[i - 1][id];
      if (prev) worst = Math.max(worst, Math.hypot(x - prev[0], y - prev[1]));
    }
  }
  // At 1x the fastest animal covers 1.4 tiles per second.
  if (worst > 0.5) fail(`a mover jumped ${worst.toFixed(2)} tiles in 50 ms at 1x`);
  console.log(`largest drawn step in 50 ms at 1x: ${worst.toFixed(3)} tiles`);
}
await api("POST", "/v1/world/speed", { multiplier: 10 });

// Select by clicking a figure on the map (picking once missed everything away from the origin).
await api("POST", "/v1/world/pause");
// Clear the flyout and the inspector so they cannot cover the figure being clicked.
await page.keyboard.press("Escape");
await page.keyboard.press("Escape");
await page.getByTestId("inspector-title").waitFor({ state: "detached" });
{
  const people = (await api("GET", "/v1/world/entities")).filter((e) => e.body.type === "human");
  const box = await page.locator("canvas[data-world]").boundingBox();
  let picked = null;
  for (const person of people.slice(0, 4)) {
    await page.evaluate((id) => window.__srishti.focus(id), person.id);
    await page.waitForTimeout(400);
    const pt = await page.evaluate((id) => window.__srishti.screenPoint(id), person.id);
    if (!pt) continue;
    await page.mouse.click(box.x + pt[0], box.y + pt[1]);
    const ok = await page
      .getByTestId("inspector-title")
      .filter({ hasText: person.body.name })
      .waitFor({ timeout: 2000 })
      .then(() => true, () => false);
    if (ok) {
      picked = person.body.name;
      break;
    }
  }
  if (!picked) fail("clicking a person on the map did not select them");
  console.log("map click selects", picked);
}
await api("POST", "/v1/world/resume");

// Pause through the UI: a command to the host, reflected back in status.
await page.getByRole("button", { name: "Pause" }).click();
await page.getByTestId("world-state").filter({ hasText: "paused" }).waitFor();
const pausedAt = await tick();
await page.waitForTimeout(800);
if ((await tick()) !== pausedAt) fail("tick moved while paused");
await page.getByRole("button", { name: "Step 1 h" }).click();
await page.waitForFunction(async (t) => (await (await fetch("v1/world")).json()).tick === t + 60, pausedAt);
await page.getByRole("button", { name: "Resume" }).click();
await page.getByTestId("world-state").filter({ hasText: "running" }).waitFor();

// Closing every viewer must not stop or reset the world.
await page.close();
const closedAt = await tick();
await new Promise((r) => setTimeout(r, 1500));
const reopenedAt = await tick();
if (!(reopenedAt > closedAt)) fail(`world did not advance with no viewer (${closedAt} -> ${reopenedAt})`);
page = await context.newPage();
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(base);
await page.getByTestId("connection").filter({ hasText: "Viewer connected" }).waitFor();
const shownText = await page.getByTestId("world-tick").textContent();
// "1,093 · 4 ticks/s": digits before the separator, grouping commas dropped.
const shown = Number(shownText.split("·")[0].replace(/[^0-9]/g, ""));
if (!(shown >= reopenedAt)) fail(`new viewer shows tick ${shown}, expected >= ${reopenedAt} (no reset)`);

// Reload while running: same world, still advancing.
await page.reload();
await page.getByTestId("connection").filter({ hasText: "Viewer connected" }).waitFor();
if (!((await tick()) > reopenedAt)) fail("world did not keep running across reload");

if (errors.length) fail(`page errors: ${errors.join("; ")}`);
console.log(`PASS: paused at ${pausedAt}, closed at ${closedAt}, advanced to ${reopenedAt} with no viewer`);
await browser.close();
})().catch((e) => fail(e.stack ?? String(e)));
