-- 给 2026-12-12 之前建的库加 product 列（Lumi 课光 / 改名前的旧版分开统计）。
-- 已有数据按版本号判断：1.0.x–1.2.x 是 Lumi，其余（1.3.x、unknown）是旧版。
-- 自建服务器：selfhost/d1.js 发现 metrics 没有 product 列时，在一个事务里自动执行本文件。
-- Cloudflare D1：npx wrangler d1 execute <库名> --remote --file migrations/0001_product.sql（只执行一次）。
-- 这里不写 BEGIN / COMMIT：D1 不接受，自建服务器由 d1.js 包事务。

ALTER TABLE installs ADD COLUMN product TEXT NOT NULL DEFAULT 'xxtplus';
UPDATE installs SET product = 'lumi' WHERE app GLOB '1.[0-2].*';

ALTER TABLE crashes ADD COLUMN product TEXT NOT NULL DEFAULT 'xxtplus';
UPDATE crashes SET product = 'lumi' WHERE app GLOB '1.[0-2].*';

ALTER TABLE metrics RENAME TO metrics_old;
DROP INDEX IF EXISTS metrics_day;
CREATE TABLE metrics (
  day   TEXT NOT NULL,
  product TEXT NOT NULL DEFAULT 'xxtplus',
  app   TEXT NOT NULL,
  os    TEXT NOT NULL,
  key   TEXT NOT NULL,
  kind  TEXT NOT NULL,
  value REAL NOT NULL DEFAULT 0,
  PRIMARY KEY (day, product, app, os, key, kind)
);
INSERT INTO metrics (day, product, app, os, key, kind, value)
  SELECT day, CASE WHEN app GLOB '1.[0-2].*' THEN 'lumi' ELSE 'xxtplus' END, app, os, key, kind, value FROM metrics_old;
DROP TABLE metrics_old;
CREATE INDEX IF NOT EXISTS metrics_day ON metrics (day);
