// Observer stream budget check (M6b): bytes per second an observer receives, by message
// type, with the whole map in view and then a small view; and that births, deaths and new
// animals arrive in frames instead of forcing a resync.
// Usage: node e2e/stream-bytes.cjs http://127.0.0.1:8080 [seconds] [max_bytes_per_s]
// The host must be running with no admin token (the check raises the mode to spawn animals).
const base = process.argv[2] ?? "http://127.0.0.1:8080";
const seconds = Number(process.argv[3] ?? 10);
const budget = Number(process.argv[4] ?? 0);
const fail = (msg) => {
  console.error(`FAIL: ${msg}`);
  process.exit(1);
};

function listen(view, seconds, during) {
  return new Promise((resolve) => {
    const ws = new WebSocket(base.replace(/^http/, "ws") + "/v1/world/stream");
    const by = {};
    let spawned = 0;
    let despawned = 0;
    let snapshots = 0;
    let started = 0;
    let snapshotBytes = 0;
    let keyFrame = 0;
    ws.onmessage = (ev) => {
      const text = typeof ev.data === "string" ? ev.data : "";
      const m = JSON.parse(text);
      if (m.type === "snapshot") {
        snapshots += 1;
        snapshotBytes = text.length;
        if (!started) {
          started = Date.now();
          if (view) ws.send(JSON.stringify({ type: "view", ...view }));
          during?.();
          setTimeout(() => ws.close(), seconds * 1000);
        }
        return; // the first snapshot is the cost of connecting, not of watching
      }
      by[m.type] = (by[m.type] ?? 0) + text.length;
      if (m.type === "frame") {
        if (m.full) keyFrame = Math.max(keyFrame, text.length);
        spawned += m.spawned?.length ?? 0;
        despawned += m.despawned?.length ?? 0;
      }
    };
    ws.onclose = () => {
      const secs = (Date.now() - started) / 1000;
      const total = Object.values(by).reduce((a, b) => a + b, 0);
      resolve({ perSecond: Math.round(total / secs), by, keyFrame, snapshotBytes, spawned, despawned, resyncs: snapshots - 1 });
    };
  });
}

(async () => {
  const status = await (await fetch(base + "/v1/world")).json();
  const terrain = await (await fetch(base + "/v1/world/terrain")).json();
  const [w, h] = [terrain.width, terrain.height];
  console.log(`world: ${status.humans} people, ${Object.values(status.animals).reduce((a, b) => a + b, 0)} animals, map ${w}x${h}`);
  const whole = await listen(null, seconds, async () => {
    // Spawning animals must reach the observer as a frame update.
    await fetch(base + "/v1/world/intervention-mode", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ mode: "nature" }) });
    const r = await fetch(base + "/v1/world/interventions", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ act: "spawn_animals", species: "deer", count: 3, x: w / 2, y: h / 2 }),
    });
    if (!r.ok) console.warn(`spawn_animals: ${r.status} ${await r.text()}`);
  });
  console.log("whole map:", JSON.stringify(whole));
  const small = await listen({ x0: 0, y0: 0, x1: 40, y1: 40 }, seconds);
  console.log("40x40 view:", JSON.stringify(small));
  if (whole.spawned < 3) fail(`expected the 3 new deer in frames, saw ${whole.spawned} spawned`);
  if (whole.resyncs > 0 || small.resyncs > 0) fail("the observer had to resync");
  if (small.perSecond >= whole.perSecond) fail("a small view should cost less than the whole map");
  if (budget && whole.perSecond > budget) fail(`${whole.perSecond} B/s over the ${budget} B/s budget`);
  console.log("ok");
})();
