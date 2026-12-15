// Records real host messages into apps/unity/Core.Tests/Fixtures.
//
//   cargo build --release -p srishti-host
//   node apps/unity/tools/record-fixtures.mjs [path to srishti-host]
//
// It always starts its own host on a new world (seed 42) in a temporary folder, because it
// pauses the world and runs it at full speed. Needs Node 22 or later; no packages.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** Simulated days before recording starts, so people have had time to build and meet. */
const WARM_UP_DAYS = 42;
const TICKS_PER_DAY = 1440;
const REPLAY_SPEED = 600;
const REPLAY_MIN_FRAMES = 45;
const REPLAY_MAX_MS = 120_000;
const EVENTS_MS = 150_000;

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, "../Core.Tests/Fixtures");
const exe = process.platform === "win32" ? "srishti-host.exe" : "srishti-host";
const host = resolve(process.argv[2] ?? join(here, "../../../target/release", exe));
if (!existsSync(host)) {
  console.error(`no host at ${host}; build it with: cargo build --release -p srishti-host`);
  process.exit(1);
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function until(what, ms, check) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const value = await check();
    if (value) return value;
    await sleep(50);
  }
  throw new Error(`timed out waiting for ${what}`);
}

const freePort = () =>
  new Promise((done, fail) => {
    const server = createServer();
    server.on("error", fail);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

/** One envelope per line, so a re-recording gives a readable diff. */
function save(name, messages) {
  const text = Array.isArray(messages) ? `[\n${messages.join(",\n")}\n]\n` : `${messages}\n`;
  writeFileSync(join(out, name), text);
  console.log(`${name}: ${(text.length / 1024).toFixed(0)} KB`);
}

const dir = mkdtempSync(join(tmpdir(), "srishti-fixtures-"));
const port = await freePort();
const base = `http://127.0.0.1:${port}`;
// Nothing of the developer's own setup may leak in: no config, database, models or keys.
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^SRISHTI_|_API_KEY$/i.test(k)));
env.SRISHTI_BIND = `127.0.0.1:${port}`;

const command = (...args) => {
  const run = spawnSync(host, args, { cwd: dir, env, encoding: "utf8" });
  if (run.status !== 0) throw new Error(`srishti-host ${args[0]} failed:\n${run.stderr}`);
};

let child;
let socket;
try {
  command("init", "--seed", "42", "--world-id", "fixture");
  command("advance", "--ticks", String(WARM_UP_DAYS * TICKS_PER_DAY));
  child = spawn(host, ["run"], { cwd: dir, env, stdio: "ignore" });
  await until("the host", 30_000, () => fetch(`${base}/ready`).then((r) => r.ok, () => false));

  const get = async (path) => {
    const r = await fetch(base + path);
    if (!r.ok) throw new Error(`GET ${path}: ${r.status}`);
    return r.text();
  };
  const post = async (path, body) => {
    const r = await fetch(base + path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body ?? {}),
    });
    if (!r.ok) throw new Error(`POST ${path}: ${r.status} ${await r.text()}`);
    return r.text();
  };

  await post("/v1/world/pause");

  /** Everything received, as { raw, msg }. */
  const log = [];
  socket = new WebSocket(`${base.replace("http", "ws")}/v1/world/stream`);
  socket.onmessage = (e) => log.push({ raw: e.data, msg: JSON.parse(e.data) });
  const send = (m) => socket.send(JSON.stringify(m));
  const count = (type) => log.filter((l) => l.msg.type === type).length;

  // Replay: a snapshot, every message while the world runs, then a fresh snapshot of the
  // paused world that the replayed frames must agree with.
  await until("the first snapshot", 10_000, () => count("snapshot") > 0);
  await post("/v1/world/speed", { multiplier: REPLAY_SPEED });
  await post("/v1/world/resume");
  const some = (field) => log.some((l) => l.msg.type === "frame" && l.msg[field]?.length);
  const runUntil = Date.now() + REPLAY_MAX_MS;
  while (Date.now() < runUntil) {
    if (count("frame") >= REPLAY_MIN_FRAMES && some("spawned") && some("despawned") && some("resources")) break;
    await sleep(100);
  }
  await post("/v1/world/pause");
  // A new view makes the next frame list every mover; resource levels follow within a second.
  send({ type: "view", x0: 0, y0: 0, x1: 10_000, y1: 10_000 });
  await sleep(2500);
  send({ type: "nonsense" });
  await until("an error reply", 5_000, () => count("error") > 0);
  send({ type: "resync" });
  await until("the second snapshot", 10_000, () => count("snapshot") > 1);

  const end = log.findIndex((l, i) => i > 0 && l.msg.type === "snapshot");
  const replay = log.slice(0, end + 1);
  for (const field of ["spawned", "despawned", "resources"]) {
    if (!replay.some((l) => l.msg.type === "frame" && l.msg[field]?.length)) throw new Error(`no frame has ${field}`);
  }

  // Events: the first of each kind seen while the world runs as fast as it can.
  const kinds = new Map();
  const note = (l) => {
    if (l.msg.type === "event" && !kinds.has(l.msg.event.kind)) kinds.set(l.msg.event.kind, l.raw);
  };
  replay.forEach(note);
  log.length = 0;
  socket.onmessage = (e) => note({ raw: e.data, msg: JSON.parse(e.data) });
  await post("/v1/world/intervention-mode", { mode: "deity" });
  await post("/v1/world/interventions", { act: "drought", days: 10 });
  await post("/v1/world/interventions", { act: "omen" });
  await post("/v1/world/speed", { multiplier: 1, max: true });
  await post("/v1/world/resume");
  await sleep(EVENTS_MS);
  await post("/v1/world/pause");

  const people = JSON.parse(await get("/v1/world/entities")).filter((e) => e.body.type === "human");
  const person = await get(`/v1/world/entities/${people[0].id}`);
  const calls = await get("/v1/world/llm-calls?limit=5");
  const callId = JSON.parse(calls).calls[0]?.id;

  mkdirSync(out, { recursive: true });
  save("replay.json", replay.map((l) => l.raw));
  save("events.json", [...kinds.keys()].sort().map((k) => kinds.get(k)));
  save("api-person.json", person);
  save("api-chronicle.json", await get("/v1/world/chronicle"));
  save("api-models.json", await get("/v1/cognition/models"));
  save("api-llm-calls.json", calls);
  if (callId !== undefined) save("api-llm-call.json", await get(`/v1/world/llm-calls/${callId}`));
  console.log(`${replay.filter((l) => l.msg.type === "frame").length} frames, ${kinds.size} event kinds`);
} finally {
  socket?.close();
  if (child) {
    child.kill();
    await Promise.race([new Promise((done) => child.once("exit", done)), sleep(5000)]);
  }
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
