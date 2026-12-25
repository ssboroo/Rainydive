-- RAINYDIVE Online License Server (Cloudflare D1)
CREATE TABLE IF NOT EXISTS trials (
  machine_hash TEXT PRIMARY KEY,
  started_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  app_version TEXT,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS licenses (
  license_key TEXT PRIMARY KEY,
  customer_name TEXT,
  customer_email TEXT,
  plan TEXT NOT NULL DEFAULT 'pro',
  max_devices INTEGER NOT NULL DEFAULT 1,
  expires_at INTEGER,
  revoked INTEGER NOT NULL DEFAULT 0,
  notes TEXT,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS activations (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  license_key TEXT NOT NULL,
  machine_hash TEXT NOT NULL,
  device_label TEXT,
  activated_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  UNIQUE(license_key, machine_hash)
);

CREATE INDEX IF NOT EXISTS idx_activations_key ON activations(license_key);
CREATE INDEX IF NOT EXISTS idx_activations_machine ON activations(machine_hash);
