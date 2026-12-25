#!/usr/bin/env node
// RAINYDIVE License Admin CLI
// Reads RAINYDIVE_ADMIN_KEY and RAINYDIVE_LICENSE_URL from environment variables (never hardcoded).
// Usage:
//   export RAINYDIVE_ADMIN_KEY="..."
//   export RAINYDIVE_LICENSE_URL="https://rainydive-license-api.ssboroostore.workers.dev"
//   node license-server/admin-cli.mjs health
//   node license-server/admin-cli.mjs create --name "Бат" --email "bat@example.com" --plan pro --devices 2 --days 365
//   node license-server/admin-cli.mjs create --name "VIP" --lifetime
//   node license-server/admin-cli.mjs list
//   node license-server/admin-cli.mjs revoke RAINY-XXXX-XXXX-XXXX
//   node license-server/admin-cli.mjs unrevoke RAINY-XXXX-XXXX-XXXX

const BASE_URL = (process.env.RAINYDIVE_LICENSE_URL || "https://rainydive-license-api.ssboroostore.workers.dev").replace(/\/+$/, "");
const ADMIN_KEY = process.env.RAINYDIVE_ADMIN_KEY || "";

function parseArgs(argv) {
  const args = { _: [] };
  for (let i = 0; i < argv.length; i++) {
    const token = argv[i];
    if (token.startsWith("--")) {
      const key = token.slice(2);
      const next = argv[i + 1];
      if (!next || next.startsWith("--")) {
        args[key] = true;
      } else {
        args[key] = next;
        i++;
      }
    } else {
      args._.push(token);
    }
  }
  return args;
}

async function api(method, path, body, auth = true) {
  const headers = { "Content-Type": "application/json" };
  if (auth) {
    if (!ADMIN_KEY) {
      console.error("Алдаа: RAINYDIVE_ADMIN_KEY орчны хувьсагч тохируулаагүй байна.");
      process.exit(1);
    }
    headers["X-Admin-Key"] = ADMIN_KEY;
  }
  const res = await fetch(`${BASE_URL}${path}`, {
    method,
    headers,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const data = await res.json().catch(() => ({ ok: false, status: res.status }));
  if (!res.ok) {
    console.error(`HTTP ${res.status}:`, JSON.stringify(data, null, 2));
    process.exit(1);
  }
  return data;
}

const args = parseArgs(process.argv.slice(2));
const cmd = args._[0];

if (!cmd || cmd === "help" || cmd === "--help") {
  console.log(`RAINYDIVE License Admin CLI
Сервер: ${BASE_URL}

Командууд:
  health                                         Серверийн төлөв шалгах
  create [--name N] [--email E] [--plan pro]     Шинэ лицензийн түлхүүр үүсгэх
         [--devices 1] [--days 365 | --lifetime] [--notes "..."]
  list                                           Бүх лицензүүдийг харах
  revoke <RAINY-XXXX-XXXX-XXXX>                  Лиценз цуцлах
  unrevoke <RAINY-XXXX-XXXX-XXXX>                Цуцалсан лиценз сэргээх
`);
  process.exit(0);
}

if (cmd === "health") {
  const out = await api("GET", "/health", undefined, false);
  console.log(JSON.stringify(out, null, 2));
} else if (cmd === "create") {
  const payload = {
    customer_name: args.name || null,
    customer_email: args.email || null,
    plan: args.plan || "pro",
    max_devices: args.devices ? Number(args.devices) : 1,
    days: args.lifetime ? null : (args.days ? Number(args.days) : null),
    notes: args.notes || null,
  };
  const out = await api("POST", "/v1/admin/licenses", payload);
  console.log(JSON.stringify(out, null, 2));
} else if (cmd === "list") {
  const out = await api("GET", "/v1/admin/licenses");
  console.log(JSON.stringify(out, null, 2));
} else if (cmd === "revoke" || cmd === "unrevoke") {
  const key = args._[1];
  if (!key) {
    console.error("Түлхүүрээ оруулна уу: RAINY-XXXX-XXXX-XXXX");
    process.exit(1);
  }
  const out = await api("POST", "/v1/admin/licenses/revoke", {
    license_key: key,
    revoked: cmd === "revoke",
  });
  console.log(JSON.stringify(out, null, 2));
} else {
  console.error(`Танихгүй команд: ${cmd}`);
  process.exit(1);
}
