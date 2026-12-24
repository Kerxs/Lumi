// node --test test/   (Node 22.5+: uses the built-in node:sqlite as a stand-in for D1)
import assert from "node:assert/strict";
import { test } from "node:test";

import worker, { clean, prune } from "../worker.js";
import { openD1 } from "../selfhost/d1.js";

/** The part of the D1 API the worker uses, on an in-memory SQLite database (selfhost/d1.js). */
const fakeD1 = () => openD1(":memory:");

const ID = "0123456789abcdef0123456789abcdef";
const report = (extra = {}) => ({
  v: 1, kind: "run", id: ID, app: "1.0.0", os: "Windows 11", proc: "worker", day: "2026-11-10",
  counts: { runs: 1, "video.ok": 4, "video.fail": 1, "captcha.seen": 2 },
  timings: { "task.video": [600000, 5] }, gauges: { "perf.mem_peak_mb": 180.5 }, ...extra,
});
const env = () => ({ DB: fakeD1(), ADMIN_TOKEN: "a-long-admin-password" });
const post = (e, body, headers = {}) => worker.fetch(new Request("https://t.example/v1/report", {
  method: "POST", body: typeof body === "string" ? body : JSON.stringify(body), headers,
}), e);
const get = (e, path, token) => worker.fetch(new Request("https://t.example" + path, {
  headers: token ? { authorization: "Bearer " + token } : {},
}), e);

test("a valid report is stored as aggregates", async () => {
  const e = env();
  assert.equal((await post(e, report())).status, 200);
  assert.equal((await post(e, report({ id: "f".repeat(32), os: "Android 14" }))).status, 200);
  const rows = e.DB.raw.prepare("SELECT key, kind, SUM(value) AS v FROM metrics GROUP BY key, kind").all();
  const value = (key, kind) => rows.find((r) => r.key === key && r.kind === kind)?.v;
  assert.equal(value("video.ok", "count"), 8);
  assert.equal(value("task.video", "ms"), 1200000);
  assert.equal(value("task.video", "n"), 10);
  assert.equal(value("perf.mem_peak_mb", "gn"), 2);
  assert.equal(e.DB.raw.prepare("SELECT COUNT(*) AS n FROM installs").get().n, 2);
});

test("nothing but the whitelisted fields gets in", async () => {
  const bad = [
    report({ username: "13800138000" }),                          // an extra field
    report({ counts: { "高等数学": 1 } }),                          // a name that is not a category
    report({ counts: { "video.13800138000": 1 } }),
    report({ counts: { "video.ok": "many" } }),
    report({ counts: { "video.ok": -1 } }),
    report({ id: "not-an-id" }),
    report({ v: 2 }),
    report({ kind: "debug" }),
    report({ timings: { "task.video": [1, 0] } }),
    report({ crash: { type: "ValueError", message: "x", frames: ["C:\\Users\\zhangsan\\a.py:f:1"] } }),
    report({ crash: { type: "Value Error; DROP", message: "x", frames: [] } }),
    [report()], "not json", "null",
  ];
  const e = env();
  for (const body of bad) assert.equal((await post(e, body)).status, 400, JSON.stringify(body).slice(0, 80));
  assert.equal(e.DB.raw.prepare("SELECT COUNT(*) AS n FROM metrics").get().n, 0);
  assert.equal(clean(report({ app: "<script>", os: "x".repeat(99) })).app, "unknown");   // odd labels are replaced
});

test("a body that is too large is refused", async () => {
  assert.equal((await post(env(), "x".repeat(20000))).status, 413);
});

test("the client's IP address is never stored", async () => {
  const e = env();
  await post(e, report(), { "cf-connecting-ip": "203.0.113.77", "x-forwarded-for": "203.0.113.77" });
  const dump = ["installs", "metrics", "crashes", "rate"]
    .map((t) => JSON.stringify(e.DB.raw.prepare(`SELECT * FROM ${t}`).all())).join("");
  assert.ok(!dump.includes("203.0.113"));
});

test("an install that sends too often is limited", async () => {
  const e = env();
  let last;
  for (let i = 0; i < 31; i++) last = await post(e, report());
  assert.equal(last.status, 429);
  assert.equal(e.DB.raw.prepare("SELECT SUM(value) AS v FROM metrics WHERE key = 'runs'").get().v, 30);
});

test("crashes are kept with type and code location only", async () => {
  const e = env();
  const crash = { type: "KeyError", message: "<文> <n>", frames: ["src/chaoxing.rs:study_video:1234", "src/run.rs:run:900"] };
  assert.equal((await post(e, report({ kind: "crash", counts: { "worker.crash": 1 }, timings: {}, gauges: {}, crash }))).status, 200);
  const row = e.DB.raw.prepare("SELECT * FROM crashes").get();
  assert.equal(row.type, "KeyError");
  assert.deepEqual(JSON.parse(row.frames), crash.frames);
});

test("panic locations without a function name are accepted (file:line)", async () => {
  const e = env();
  const crash = { type: "panic", message: "<文>", frames: ["src/scheduler.rs:120"] };
  assert.equal((await post(e, report({ kind: "crash", counts: { "worker.crash": 1 }, timings: {}, gauges: {}, crash }))).status, 200);
  assert.deepEqual(JSON.parse(e.DB.raw.prepare("SELECT frames FROM crashes").get().frames), crash.frames);
  const bad = { type: "panic", message: "", frames: ["C:\\Users\\张三\\a.rs:1"] };
  assert.notEqual((await post(e, report({ kind: "crash", counts: { "worker.crash": 1 }, timings: {}, gauges: {}, crash: bad }))).status, 200);
});

test("crashes inside a library are kept (its folder name has a dash)", async () => {
  const e = env();
  const crash = { type: "panic", message: "x", frames: ["src/index.crates.io-1949cf8c6b5b557f/i-slint-core-1.19.1/graphics/image.rs:88"] };
  const sent = report({ kind: "crash", proc: "gui", os: "macOS 26", counts: { "app.crash": 1 }, timings: {}, gauges: {}, crash });
  assert.equal((await post(e, sent)).status, 200);
  const d = await (await get(e, "/api/summary", "a-long-admin-password")).json();
  assert.deepEqual(d.crashes.map((c) => [c.os, c.proc, c.n]), [["macOS 26", "gui", 1]]);
});

test("test builds are listed under their own version", async () => {
  assert.equal(clean(report({ app: "1.2.0-Beta4" })).app, "1.2.0-Beta4");
  assert.equal(clean(report({ app: "1.2.0" })).app, "1.2.0");
  for (const app of ["1.2.0-张三", "1.2.0-Beta", "1.2.0-Beta4 x", "1.2.0-user@example.com", ""]) {
    assert.equal(clean(report({ app })).app, "unknown", app);
  }
  const e = env();
  await post(e, report({ app: "1.2.0-Beta4" }));
  assert.equal(e.DB.raw.prepare("SELECT product FROM installs").get().product, "lumi");
});

test("the reasons of failed quizzes and homework are only fixed names", async () => {
  const e = env();
  const counts = { "workid.err_fetch.http403": 5, "workid.err_submit.param": 2, "homework.err_fetch.closed": 1 };
  assert.equal((await post(e, report({ counts }))).status, 200);
  assert.equal(clean(report({ counts: { "workid.err_submit.作答次数已用完": 1 } })), null);
});

test("the dashboard data needs the admin password", async () => {
  const e = env();
  await post(e, report());
  assert.equal((await get(e, "/api/summary")).status, 401);
  assert.equal((await get(e, "/api/summary", "wrong-password-here")).status, 401);
  assert.equal((await get(e, "/api/export.csv", "wrong")).status, 401);
  const ok = await get(e, "/api/summary", "a-long-admin-password");
  assert.equal(ok.status, 200);
  const data = await ok.json();
  assert.equal(data.active, 1);
  assert.equal(data.totals.find((r) => r.key === "video.ok").value, 4);
  assert.deepEqual(data.versions, [{ name: "1.0.0", installs: 1 }]);
  const csv = await (await get(e, "/api/export.csv", "a-long-admin-password")).text();
  assert.match(csv, /^day,product,app,os,key,kind,value\n/);
});

test("no password configured means the data stays closed", async () => {
  const e = { DB: fakeD1(), ADMIN_TOKEN: "" };
  assert.equal((await get(e, "/api/summary", "")).status, 401);
  assert.equal((await get(e, "/api/summary", "anything")).status, 401);
  assert.equal((await get({ DB: fakeD1(), ADMIN_TOKEN: "short" }, "/api/summary", "short")).status, 401);
});

test("filters by version and platform", async () => {
  const e = env();
  await post(e, report());
  await post(e, report({ id: "a".repeat(32), app: "1.0.1", os: "Android 14" }));
  const data = await (await get(e, "/api/summary?app=1.0.1&os=Android%2014", "a-long-admin-password")).json();
  assert.equal(data.active, 1);
  assert.equal(data.totals.find((r) => r.key === "video.ok").value, 4);
  const injected = await get(e, "/api/summary?app=1.0.0'%20OR%201=1--", "a-long-admin-password");
  assert.equal((await injected.json()).active, 0);              // bound as a value, not SQL
});

test("data older than the retention period is deleted", async () => {
  const e = env();
  await post(e, report());
  e.DB.raw.exec("UPDATE metrics SET day = '2020-01-01'; UPDATE installs SET day = '2020-01-01'");
  await post(e, report({ id: "b".repeat(32) }));
  await prune(e);
  assert.equal(e.DB.raw.prepare("SELECT COUNT(*) AS n FROM installs").get().n, 1);
  assert.equal(e.DB.raw.prepare("SELECT COUNT(*) AS n FROM metrics WHERE day = '2020-01-01'").get().n, 0);
});

test("the dashboard page holds no data and other paths are 404", async () => {
  const e = env();
  const page = await get(e, "/");
  assert.equal(page.status, 200);
  assert.match(await page.text(), /匿名统计/);
  assert.equal((await get(e, "/v1/report")).status, 405);
  assert.equal((await get(e, "/admin")).status, 404);
});

test("the password works with spaces around it and with any characters", async () => {
  const withRaw = (token, header) => worker.fetch(new Request("https://t.example/api/summary", {
    headers: { authorization: header } }), { DB: fakeD1(), ADMIN_TOKEN: token });
  // a secret saved with a trailing newline / spaces still matches what is typed
  assert.equal((await withRaw("a-long-admin-password\n", "Bearer a-long-admin-password")).status, 200);
  assert.equal((await withRaw("a-long-admin-password", "Bearer u:" + encodeURIComponent("  a-long-admin-password "))).status, 200);
  // Chinese (or any non-Latin-1) passwords: the page sends them percent-encoded
  const zh = "超星统计后台管理密码二〇二六";
  assert.equal((await withRaw(zh, "Bearer u:" + encodeURIComponent(zh))).status, 200);
  assert.equal((await withRaw(zh, "Bearer u:" + encodeURIComponent(zh + "x"))).status, 401);
  assert.equal((await withRaw(zh, "Bearer u:%E0%A4%A")).status, 401);      // broken encoding
  // still at least 12 characters
  assert.equal((await withRaw("short-pass1", "Bearer short-pass1")).status, 401);
});

// The app (rust/crates/xxt-core/src/telemetry.rs) and the server must allow the same groups: one
// unknown name makes the server drop the whole report.
test("key groups match the app's", async () => {
  const { readFileSync } = await import("node:fs");
  const rust = readFileSync(new URL("../../../rust/crates/xxt-core/src/telemetry.rs", import.meta.url), "utf8");
  const js = readFileSync(new URL("../worker.js", import.meta.url), "utf8");
  const groups = (text) => (text.match(/\^\((runs\|[a-z|]+)\)/) || [])[1]?.split("|").sort();
  assert.ok(groups(rust)?.length > 10);
  assert.deepEqual(groups(js), groups(rust));
});

test("Lumi and the old app are counted apart, by User-Agent", async () => {
  const e = env();
  const lumi = { "user-agent": "Lumi" }, old = { "user-agent": "XueXiTong-Plus" };
  // same day, version and system: still two products (the old app reports a 1.3.x, but the agent decides)
  assert.equal((await post(e, report(), lumi)).status, 200);
  assert.equal((await post(e, report({ id: "e".repeat(32) }), old)).status, 200);
  assert.equal((await post(e, report({ id: "d".repeat(32), app: "1.3.5", kind: "crash", counts: { "worker.crash": 1 },
    crash: { type: "KeyError", message: "x", frames: ["src/run.rs:9"] } }), old)).status, 200);
  const T = "a-long-admin-password";
  const sum = async (q) => (await get(e, "/api/summary" + q, T)).json();
  const count = (d, key) => d.totals.filter((r) => r.key === key && r.kind === "count").reduce((a, r) => a + r.value, 0);

  const l = await sum("?product=lumi"), x = await sum("?product=xxtplus"), all = await sum("");
  assert.equal(l.active, 1); assert.equal(x.active, 2); assert.equal(all.active, 3);
  assert.equal(count(l, "video.ok"), 4); assert.equal(count(x, "video.ok"), 4); assert.equal(count(all, "video.ok"), 8);
  assert.equal(l.crashes.length, 0); assert.equal(x.crashes.length, 1);
  assert.deepEqual(l.versions.map((v) => v.name), ["1.0.0"]);
  assert.ok(all.options.some((o) => o.product === "xxtplus" && o.app === "1.3.5"));
  // an unknown product value is ignored: both
  assert.equal((await sum("?product=" + encodeURIComponent("evil'--"))).active, 3);
  const csv = await (await get(e, "/api/export.csv?product=lumi", T)).text();
  assert.ok(csv.split("\n").slice(1).every((line) => line.split(",")[1] === "lumi"));
});

test("without a User-Agent the version decides the product", async () => {
  const e = env();
  await post(e, report({ app: "1.0.1" }));
  await post(e, report({ id: "e".repeat(32), app: "1.3.7" }));
  const rows = e.DB.raw.prepare("SELECT app, product FROM installs ORDER BY app").all().map((r) => `${r.app}=${r.product}`);
  assert.deepEqual(rows, ["1.0.1=lumi", "1.3.7=xxtplus"]);
});
