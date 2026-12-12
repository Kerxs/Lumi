// A local preview of the worker without Cloudflare: node test/dev-server.js [port]
// Uses an in-memory database with a few made-up reports. Admin password: local-preview-password
import { createServer } from "node:http";

import worker from "../worker.js";
import { openD1 } from "../selfhost/d1.js";

const DB = openD1(":memory:");
const db = DB.raw;
const env = { ADMIN_TOKEN: "local-preview-password", DB };

if (process.argv.includes("--sample")) {
  const hex = (n) => n.toString(16).padStart(32, "0");
  for (let i = 1; i <= 40; i++) {
    const old = i > 24;                                     // 25–40: the old app (1.3.x, User-Agent XueXiTong-Plus)
    const body = {
      v: 1, kind: "run", id: hex(i), app: old ? (i % 2 ? "1.3.7" : "1.3.5") : i % 4 ? "1.0.1" : "1.0.0", os: i % 3 ? "Windows 11" : "Android 14", proc: "worker",
      counts: { runs: 1 + (i % 3), "video.ok": 6 + i, "video.fail": i % 3, "video.unconfirmed": i % 2, "workid.ok": 4, "workid.fail": i % 5 === 0 ? 1 : 0,
        "document.ok": 3, "captcha.seen": i % 4, "chapter.retry": i % 3, "chapters.done": 20 + i, "chapters.total": 30 + i,
        "net.requests": 400 + i * 10, "net.fail": i % 6, "net.timeout": i % 7 === 0 ? 1 : 0, "ai.requests": 5, "ai.questions": 22 },
      timings: { "task.video": [540000 * 6, 6], "task.workid": [42000 * 4, 4], "net.cx": [180 * 400, 400] },
      gauges: { "perf.mem_peak_mb": 150 + i * 3, "perf.cpu_s": 40 + i, "perf.run_s": 3600 + i * 60, "cfg.jobs": 1 + (i % 3) },
    };
    await worker.fetch(new Request("http://local/v1/report", { method: "POST", body: JSON.stringify(body),
      headers: { "user-agent": old ? "XueXiTong-Plus" : "Lumi" } }), env);
  }
  await worker.fetch(new Request("http://local/v1/report", { method: "POST", body: JSON.stringify({
    v: 1, kind: "crash", id: hex(3), app: "1.0.1", os: "Windows 11", proc: "worker", counts: { "worker.crash": 1 },
    crash: { type: "KeyError", message: "<文>", frames: ["src/run.rs:run:900", "src/scheduler.rs:120"] } }) }), env);
  // spread the sample over the last days so the trend chart has something to draw
  const days = [...Array(6)].map((_, k) => new Date(Date.now() - k * 86400000).toISOString().slice(0, 10));
  db.exec("UPDATE installs SET day = CASE " + days.map((d, k) => `WHEN rowid % 6 = ${k} THEN '${d}'`).join(" ") + " END");
  for (const d of days.slice(1)) db.exec(`INSERT OR IGNORE INTO metrics SELECT '${d}', product, app, os, key, kind, value * 0.8 FROM metrics WHERE day = '${days[0]}'`);
}

const port = Number(process.argv.find((a) => /^\d+$/.test(a))) || 8787;
createServer(async (req, res) => {
  const chunks = [];
  for await (const chunk of req) chunks.push(chunk);
  const request = new Request(`http://127.0.0.1:${port}${req.url}`, {
    method: req.method, headers: req.headers, body: ["GET", "HEAD"].includes(req.method) ? undefined : Buffer.concat(chunks),
  });
  const response = await worker.fetch(request, env);
  res.writeHead(response.status, Object.fromEntries(response.headers));
  res.end(Buffer.from(await response.arrayBuffer()));
}).listen(port, "127.0.0.1", () => console.log(`http://127.0.0.1:${port}  (管理密码 local-preview-password)`));
