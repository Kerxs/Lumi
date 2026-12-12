// The self-hosted server (selfhost/server.js): same worker.js behind Node's HTTP server, a file
// database that keeps its data across restarts, a bound on request size.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { start } from "../selfhost/server.js";

const report = {
  v: 1, kind: "run", id: "0123456789abcdef0123456789abcdef", app: "1.0.0", os: "Windows 11", proc: "worker",
  counts: { runs: 1, "live.ok": 1, "workid.retry": 2 }, timings: {}, gauges: {},
};
const TOKEN = "a-long-admin-password";

async function server(dir) {
  return start({ PLAIN_HTTP: "1", PORT: "0", DB_PATH: join(dir, "t.db"), ADMIN_TOKEN: TOKEN, QUIET: "1" });
}

test("reports are stored in the file database and kept across restarts", async () => {
  const dir = mkdtempSync(join(tmpdir(), "xxtplus-selfhost-"));
  try {
    let s = await server(dir);
    const base = `http://127.0.0.1:${s.port}`;
    const sent = await fetch(`${base}/v1/report`, { method: "POST", body: JSON.stringify(report) });
    assert.equal(sent.status, 200);
    assert.equal((await fetch(`${base}/api/summary`, { headers: { authorization: "Bearer wrong-password-x" } })).status, 401);
    assert.equal((await fetch(`${base}/`)).status, 200);
    await s.close();

    s = await server(dir);                                   // restarted: the data is still there
    const summary = await fetch(`http://127.0.0.1:${s.port}/api/summary`, { headers: { authorization: `Bearer ${TOKEN}` } });
    assert.equal(summary.status, 200);
    const body = await summary.json();
    assert.match(JSON.stringify(body), /live\.ok/);
    await s.close();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("an oversized request is refused before it fills memory", async () => {
  const dir = mkdtempSync(join(tmpdir(), "xxtplus-selfhost-"));
  try {
    const s = await server(dir);
    const big = "x".repeat(70 * 1024);
    const res = await fetch(`http://127.0.0.1:${s.port}/v1/report`, { method: "POST", body: big }).catch(() => null);
    assert.ok(res === null || res.status === 413);           // refused (or the connection cut)
    await s.close();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a database from before the product column is migrated once, without losing anything", async () => {
  const { DatabaseSync } = await import("node:sqlite");
  const { openD1 } = await import("../selfhost/d1.js");
  const dir = mkdtempSync(join(tmpdir(), "xxtplus-selfhost-"));
  const path = join(dir, "old.db");
  try {
    const old = new DatabaseSync(path);                     // the schema as it was before
    old.exec(`CREATE TABLE installs (day TEXT NOT NULL, install TEXT NOT NULL, app TEXT NOT NULL, os TEXT NOT NULL, reports INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (day, install));
      CREATE TABLE metrics (day TEXT NOT NULL, app TEXT NOT NULL, os TEXT NOT NULL, key TEXT NOT NULL, kind TEXT NOT NULL, value REAL NOT NULL DEFAULT 0, PRIMARY KEY (day, app, os, key, kind));
      CREATE INDEX metrics_day ON metrics (day);
      CREATE TABLE crashes (id INTEGER PRIMARY KEY AUTOINCREMENT, day TEXT NOT NULL, app TEXT NOT NULL, os TEXT NOT NULL, proc TEXT NOT NULL, type TEXT NOT NULL, message TEXT NOT NULL, frames TEXT NOT NULL);
      CREATE TABLE rate (install TEXT NOT NULL, hour TEXT NOT NULL, n INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (install, hour));
      INSERT INTO installs VALUES ('2026-12-01','a','1.0.1','Windows 11',2), ('2026-12-01','b','1.3.5','Windows 10',1), ('2026-12-01','c','unknown','Windows 10',1);
      INSERT INTO metrics VALUES ('2026-12-01','1.0.1','Windows 11','runs','count',2), ('2026-12-01','1.3.5','Windows 10','runs','count',5), ('2026-12-01','1.3.5','Windows 10','task.video','ms',900);
      INSERT INTO crashes (day, app, os, proc, type, message, frames) VALUES ('2026-12-01','1.3.5','Windows 10','worker','KeyError','x','[]');`);
    old.close();

    let db = openD1(path);
    const q = (sql) => db.raw.prepare(sql).all();
    assert.deepEqual(q("SELECT install, product FROM installs ORDER BY install").map((r) => r.install + r.product), ["alumi", "bxxtplus", "cxxtplus"]);
    assert.deepEqual(q("SELECT app, key, kind, value, product FROM metrics ORDER BY app, key").map((r) => Object.values(r).join("|")),
      ["1.0.1|runs|count|2|lumi", "1.3.5|runs|count|5|xxtplus", "1.3.5|task.video|ms|900|xxtplus"]);
    assert.equal(q("SELECT product FROM crashes")[0].product, "xxtplus");
    assert.ok(q("PRAGMA index_list(metrics)").some((i) => i.name === "metrics_day"));
    db.raw.exec("INSERT INTO metrics (day, product, app, os, key, kind, value) VALUES ('2026-12-01','lumi','1.0.1','Windows 11','runs','count',1) ON CONFLICT (day, product, app, os, key, kind) DO UPDATE SET value = value + excluded.value");
    db.close();

    db = openD1(path);                                      // opened again: nothing is migrated twice
    assert.equal(db.raw.prepare("SELECT value FROM metrics WHERE app = '1.0.1'").get().value, 3);
    assert.equal(db.raw.prepare("SELECT COUNT(*) AS n FROM metrics").get().n, 3);
    db.close();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
