// RAINYDIVE Online License Server — Cloudflare Worker + D1
// Signed with Ed25519 (WebCrypto) so desktop clients can verify offline.

const TRIAL_DURATION_SECONDS = 72 * 3600; // Strictly 3 days (72 hours)
const OFFLINE_GRACE_SECONDS = 14 * 24 * 3600; // 14 days offline grace for active licenses
const KEY_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

// 16-byte PKCS#8 DER header for a 32-byte raw Ed25519 private key seed (RFC 8410)
const ED25519_PKCS8_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06,
  0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);

let cachedSigningKey = null;
let cachedSigningHex = null;

function nowUnix() {
  return Math.floor(Date.now() / 1000);
}

function hexToBytes(hex) {
  const clean = (hex || "").trim();
  if (clean.length % 2 !== 0) throw new Error("Invalid hex length");
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

function bytesToHex(bytes) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

async function getSigningKey(env) {
  const hex = (env.SIGNING_PRIVATE_KEY_HEX || "").trim();
  if (hex.length !== 64) {
    throw new Error("SIGNING_PRIVATE_KEY_HEX is missing or invalid");
  }
  if (cachedSigningKey && cachedSigningHex === hex) {
    return cachedSigningKey;
  }
  const seed = hexToBytes(hex);
  const pkcs8 = new Uint8Array(ED25519_PKCS8_PREFIX.length + seed.length);
  pkcs8.set(ED25519_PKCS8_PREFIX, 0);
  pkcs8.set(seed, ED25519_PKCS8_PREFIX.length);
  const key = await crypto.subtle.importKey(
    "pkcs8",
    pkcs8,
    { name: "Ed25519" },
    false,
    ["sign"]
  );
  cachedSigningKey = key;
  cachedSigningHex = hex;
  return key;
}

async function signPayload(env, tokenObj) {
  const payload = JSON.stringify(tokenObj);
  const key = await getSigningKey(env);
  const sigBuf = await crypto.subtle.sign(
    "Ed25519",
    key,
    new TextEncoder().encode(payload)
  );
  const signature = bytesToHex(new Uint8Array(sigBuf));
  return { ok: true, payload, signature, token: tokenObj };
}

function jsonResponse(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "GET, POST, DELETE, OPTIONS",
      "Access-Control-Allow-Headers": "Content-Type, X-Admin-Key",
    },
  });
}

function validateMachineHash(hash) {
  if (typeof hash !== "string") return null;
  const clean = hash.trim().toLowerCase();
  if (!/^[a-f0-9]{16,128}$/.test(clean)) return null;
  return clean;
}

function normalizeLicenseKey(key) {
  if (typeof key !== "string") return null;
  const clean = key.trim().toUpperCase();
  if (!/^RAINY-[A-Z0-9]{4}-[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(clean)) return null;
  return clean;
}

function generateLicenseKey() {
  const bytes = new Uint8Array(12);
  crypto.getRandomValues(bytes);
  let chars = "";
  for (let i = 0; i < 12; i++) {
    chars += KEY_ALPHABET[bytes[i] % KEY_ALPHABET.length];
  }
  return `RAINY-${chars.slice(0, 4)}-${chars.slice(4, 8)}-${chars.slice(8, 12)}`;
}

async function verifyAdminKey(request, env) {
  const expected = env.ADMIN_API_KEY || "";
  const provided = request.headers.get("X-Admin-Key") || "";
  if (!expected || !provided) return false;
  const enc = new TextEncoder();
  const [h1, h2] = await Promise.all([
    crypto.subtle.digest("SHA-256", enc.encode(expected)),
    crypto.subtle.digest("SHA-256", enc.encode(provided)),
  ]);
  const a = new Uint8Array(h1);
  const b = new Uint8Array(h2);
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
  return diff === 0;
}

async function parseJsonBody(request) {
  try {
    return await request.json();
  } catch {
    return null;
  }
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") {
      return new Response(null, {
        status: 204,
        headers: {
          "Access-Control-Allow-Origin": "*",
          "Access-Control-Allow-Methods": "GET, POST, DELETE, OPTIONS",
          "Access-Control-Allow-Headers": "Content-Type, X-Admin-Key",
        },
      });
    }

    const url = new URL(request.url);
    const path = url.pathname.replace(/\/+$/, "") || "/";

    try {
      // GET /health
      if (request.method === "GET" && path === "/health") {
        return jsonResponse({
          ok: true,
          service: "rainydive-license-api",
          time: nowUnix(),
        });
      }

      // POST /v1/trial/start
      if (request.method === "POST" && path === "/v1/trial/start") {
        const body = await parseJsonBody(request);
        const machineHash = validateMachineHash(body?.machine_hash);
        if (!machineHash) {
          return jsonResponse(
            { ok: false, error_code: "INVALID_MACHINE", message: "Төхөөрөмжийн танигч буруу байна." },
            400
          );
        }
        const appVersion = typeof body?.app_version === "string" ? body.app_version.slice(0, 32) : null;
        const now = nowUnix();

        let trial = await env.DB.prepare(
          "SELECT machine_hash, started_at, expires_at FROM trials WHERE machine_hash = ?"
        ).bind(machineHash).first();

        if (!trial) {
          const expiresAt = now + TRIAL_DURATION_SECONDS;
          await env.DB.prepare(
            "INSERT OR IGNORE INTO trials (machine_hash, started_at, expires_at, app_version, created_at) VALUES (?, ?, ?, ?, ?)"
          ).bind(machineHash, now, expiresAt, appVersion, now).run();

          trial = await env.DB.prepare(
            "SELECT machine_hash, started_at, expires_at FROM trials WHERE machine_hash = ?"
          ).bind(machineHash).first();
        }

        const remaining = Math.max(0, trial.expires_at - now);
        const status = remaining > 0 ? "trial" : "expired";
        const tokenObj = {
          version: 1,
          status,
          machine_hash: machineHash,
          license_key: null,
          plan: "trial",
          customer_name: null,
          started_at: trial.started_at,
          expires_at: trial.expires_at,
          offline_grace_until: trial.expires_at,
          remaining_seconds: remaining,
          server_time: now,
        };
        return jsonResponse(await signPayload(env, tokenObj));
      }

      // POST /v1/license/activate
      if (request.method === "POST" && path === "/v1/license/activate") {
        const body = await parseJsonBody(request);
        const licenseKey = normalizeLicenseKey(body?.license_key);
        const machineHash = validateMachineHash(body?.machine_hash);
        const deviceLabel = typeof body?.device_label === "string" ? body.device_label.slice(0, 64) : null;

        if (!licenseKey) {
          return jsonResponse(
            { ok: false, error_code: "INVALID_KEY", message: "Лицензийн түлхүүрийн формат буруу байна (RAINY-XXXX-XXXX-XXXX)." },
            400
          );
        }
        if (!machineHash) {
          return jsonResponse(
            { ok: false, error_code: "INVALID_MACHINE", message: "Төхөөрөмжийн танигч буруу байна." },
            400
          );
        }

        const now = nowUnix();
        const lic = await env.DB.prepare(
          "SELECT * FROM licenses WHERE license_key = ?"
        ).bind(licenseKey).first();

        if (!lic) {
          return jsonResponse(
            { ok: false, error_code: "NOT_FOUND", message: "Лицензийн түлхүүр олдсонгүй." },
            404
          );
        }
        if (lic.revoked) {
          return jsonResponse(
            { ok: false, error_code: "REVOKED", message: "Энэ лицензийн түлхүүр цуцлагдсан байна." },
            403
          );
        }
        if (lic.expires_at !== null && now >= lic.expires_at) {
          return jsonResponse(
            { ok: false, error_code: "EXPIRED", message: "Энэ лицензийн хугацаа дууссан байна." },
            403
          );
        }

        const existing = await env.DB.prepare(
          "SELECT id FROM activations WHERE license_key = ? AND machine_hash = ?"
        ).bind(licenseKey, machineHash).first();

        if (existing) {
          await env.DB.prepare(
            "UPDATE activations SET last_seen_at = ?, device_label = COALESCE(?, device_label) WHERE id = ?"
          ).bind(now, deviceLabel, existing.id).run();
        } else {
          const countRow = await env.DB.prepare(
            "SELECT COUNT(*) AS cnt FROM activations WHERE license_key = ?"
          ).bind(licenseKey).first();
          const currentCount = Number(countRow?.cnt || 0);
          if (currentCount >= lic.max_devices) {
            return jsonResponse(
              {
                ok: false,
                error_code: "MAX_DEVICES",
                message: `Энэ лиценз хамгийн ихдээ ${lic.max_devices} төхөөрөмж дээр идэвхжих хязгаартай.`,
              },
              403
            );
          }
          await env.DB.prepare(
            "INSERT INTO activations (license_key, machine_hash, device_label, activated_at, last_seen_at) VALUES (?, ?, ?, ?, ?)"
          ).bind(licenseKey, machineHash, deviceLabel, now, now).run();
        }

        const graceUntil = lic.expires_at !== null
          ? Math.min(now + OFFLINE_GRACE_SECONDS, lic.expires_at)
          : now + OFFLINE_GRACE_SECONDS;
        const remaining = lic.expires_at !== null ? Math.max(0, lic.expires_at - now) : null;

        const tokenObj = {
          version: 1,
          status: "active",
          machine_hash: machineHash,
          license_key: licenseKey,
          plan: lic.plan || "pro",
          customer_name: lic.customer_name || null,
          started_at: lic.created_at,
          expires_at: lic.expires_at,
          offline_grace_until: graceUntil,
          remaining_seconds: remaining,
          server_time: now,
        };
        return jsonResponse(await signPayload(env, tokenObj));
      }

      // POST /v1/license/verify
      if (request.method === "POST" && path === "/v1/license/verify") {
        const body = await parseJsonBody(request);
        const licenseKey = normalizeLicenseKey(body?.license_key);
        const machineHash = validateMachineHash(body?.machine_hash);

        if (!licenseKey || !machineHash) {
          return jsonResponse(
            { ok: false, error_code: "INVALID_REQUEST", message: "Түлхүүр эсвэл төхөөрөмжийн мэдээлэл дутуу байна." },
            400
          );
        }

        const now = nowUnix();
        const lic = await env.DB.prepare(
          "SELECT * FROM licenses WHERE license_key = ?"
        ).bind(licenseKey).first();

        if (!lic || lic.revoked) {
          const tokenObj = {
            version: 1,
            status: "revoked",
            machine_hash: machineHash,
            license_key: licenseKey,
            plan: lic?.plan || "pro",
            customer_name: lic?.customer_name || null,
            started_at: lic?.created_at || now,
            expires_at: lic?.expires_at ?? null,
            offline_grace_until: 0,
            remaining_seconds: 0,
            server_time: now,
          };
          return jsonResponse(await signPayload(env, tokenObj));
        }

        const act = await env.DB.prepare(
          "SELECT id FROM activations WHERE license_key = ? AND machine_hash = ?"
        ).bind(licenseKey, machineHash).first();

        if (!act) {
          return jsonResponse(
            { ok: false, error_code: "NOT_ACTIVATED", message: "Энэ төхөөрөмж дээр лиценз идэвхжээгүй байна." },
            403
          );
        }

        await env.DB.prepare(
          "UPDATE activations SET last_seen_at = ? WHERE id = ?"
        ).bind(now, act.id).run();

        if (lic.expires_at !== null && now >= lic.expires_at) {
          const tokenObj = {
            version: 1,
            status: "expired",
            machine_hash: machineHash,
            license_key: licenseKey,
            plan: lic.plan || "pro",
            customer_name: lic.customer_name || null,
            started_at: lic.created_at,
            expires_at: lic.expires_at,
            offline_grace_until: 0,
            remaining_seconds: 0,
            server_time: now,
          };
          return jsonResponse(await signPayload(env, tokenObj));
        }

        const graceUntil = lic.expires_at !== null
          ? Math.min(now + OFFLINE_GRACE_SECONDS, lic.expires_at)
          : now + OFFLINE_GRACE_SECONDS;
        const remaining = lic.expires_at !== null ? Math.max(0, lic.expires_at - now) : null;

        const tokenObj = {
          version: 1,
          status: "active",
          machine_hash: machineHash,
          license_key: licenseKey,
          plan: lic.plan || "pro",
          customer_name: lic.customer_name || null,
          started_at: lic.created_at,
          expires_at: lic.expires_at,
          offline_grace_until: graceUntil,
          remaining_seconds: remaining,
          server_time: now,
        };
        return jsonResponse(await signPayload(env, tokenObj));
      }

      // Admin endpoints
      if (path.startsWith("/v1/admin/")) {
        if (!(await verifyAdminKey(request, env))) {
          return jsonResponse({ ok: false, error_code: "UNAUTHORIZED", message: "Admin эрх баталгаажсангүй." }, 401);
        }

        // POST /v1/admin/licenses
        if (request.method === "POST" && path === "/v1/admin/licenses") {
          const body = (await parseJsonBody(request)) || {};
          const now = nowUnix();
          const customerName = typeof body.customer_name === "string" ? body.customer_name.trim().slice(0, 120) : null;
          const customerEmail = typeof body.customer_email === "string" ? body.customer_email.trim().slice(0, 160) : null;
          const plan = typeof body.plan === "string" && body.plan.trim() ? body.plan.trim().slice(0, 32) : "pro";
          const maxDevices = Number.isInteger(body.max_devices) && body.max_devices >= 1 && body.max_devices <= 100
            ? body.max_devices
            : 1;
          const days = body.days === null || body.days === undefined ? null : Number(body.days);
          const expiresAt = days !== null && Number.isFinite(days) && days > 0
            ? now + Math.floor(days * 86400)
            : null;
          const notes = typeof body.notes === "string" ? body.notes.slice(0, 500) : null;

          let licenseKey = null;
          for (let attempt = 0; attempt < 5; attempt++) {
            const candidate = generateLicenseKey();
            const exists = await env.DB.prepare("SELECT 1 FROM licenses WHERE license_key = ?").bind(candidate).first();
            if (!exists) {
              licenseKey = candidate;
              break;
            }
          }
          if (!licenseKey) {
            return jsonResponse({ ok: false, error_code: "KEYGEN_FAILED", message: "Түлхүүр үүсгэж чадсангүй." }, 500);
          }

          await env.DB.prepare(
            "INSERT INTO licenses (license_key, customer_name, customer_email, plan, max_devices, expires_at, revoked, notes, created_at) VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?)"
          ).bind(licenseKey, customerName, customerEmail, plan, maxDevices, expiresAt, notes, now).run();

          return jsonResponse({
            ok: true,
            license: {
              license_key: licenseKey,
              customer_name: customerName,
              customer_email: customerEmail,
              plan,
              max_devices: maxDevices,
              expires_at: expiresAt,
              revoked: false,
              notes,
              created_at: now,
            },
          }, 201);
        }

        // GET /v1/admin/licenses
        if (request.method === "GET" && path === "/v1/admin/licenses") {
          const rows = await env.DB.prepare(`
            SELECT l.license_key, l.customer_name, l.customer_email, l.plan, l.max_devices,
                   l.expires_at, l.revoked, l.notes, l.created_at,
                   COUNT(a.id) AS active_devices
            FROM licenses l
            LEFT JOIN activations a ON a.license_key = l.license_key
            GROUP BY l.license_key
            ORDER BY l.created_at DESC
            LIMIT 200
          `).all();
          return jsonResponse({
            ok: true,
            licenses: (rows.results || []).map((r) => ({
              ...r,
              revoked: Boolean(r.revoked),
              active_devices: Number(r.active_devices || 0),
            })),
          });
        }

        // POST /v1/admin/licenses/revoke
        if (request.method === "POST" && path === "/v1/admin/licenses/revoke") {
          const body = await parseJsonBody(request);
          const licenseKey = normalizeLicenseKey(body?.license_key);
          if (!licenseKey) {
            return jsonResponse({ ok: false, error_code: "INVALID_KEY", message: "Түлхүүрийн формат буруу байна." }, 400);
          }
          const revoked = body?.revoked === false ? 0 : 1;
          const res = await env.DB.prepare(
            "UPDATE licenses SET revoked = ? WHERE license_key = ?"
          ).bind(revoked, licenseKey).run();
          if (!res.meta?.changes) {
            return jsonResponse({ ok: false, error_code: "NOT_FOUND", message: "Лиценз олдсонгүй." }, 404);
          }
          return jsonResponse({ ok: true, license_key: licenseKey, revoked: Boolean(revoked) });
        }

        // DELETE /v1/admin/licenses/:key (cleanup helper)
        if (request.method === "DELETE" && path.startsWith("/v1/admin/licenses/")) {
          const rawKey = decodeURIComponent(path.slice("/v1/admin/licenses/".length));
          const licenseKey = normalizeLicenseKey(rawKey);
          if (!licenseKey) {
            return jsonResponse({ ok: false, error_code: "INVALID_KEY", message: "Түлхүүрийн формат буруу байна." }, 400);
          }
          await env.DB.prepare("DELETE FROM activations WHERE license_key = ?").bind(licenseKey).run();
          const res = await env.DB.prepare("DELETE FROM licenses WHERE license_key = ?").bind(licenseKey).run();
          return jsonResponse({ ok: true, deleted: Boolean(res.meta?.changes), license_key: licenseKey });
        }
      }

      return jsonResponse({ ok: false, error_code: "NOT_FOUND", message: "Зам олдсонгүй." }, 404);
    } catch (err) {
      return jsonResponse(
        { ok: false, error_code: "INTERNAL_ERROR", message: "Серверийн дотоод алдаа гарлаа." },
        500
      );
    }
  },
};
