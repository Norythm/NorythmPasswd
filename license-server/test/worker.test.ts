import assert from "node:assert/strict";
import test from "node:test";
import worker, { type Env } from "../src/index.ts";

interface StoredLicenseRow {
  key: string;
  email: string;
  plan: string;
  max_devices: number;
  expires_at: string | null;
  revoked: number;
  devices_json: string;
  swaps_json: string;
  version: number;
  created_at: string;
  updated_at: string;
}

/**
 * In-memory Cloudflare D1 test double that accurately models SQLite row state,
 * `version` compare-and-swap (CAS) updates, and query counting.
 */
class MockD1Database {
  public readonly rows = new Map<string, StoredLicenseRow>();
  public queryCount = 0;
  /** Optional hook executed before every SELECT to force deterministic concurrent races. */
  public onSelectHook?: () => Promise<void>;

  public resetQueryCount(): void {
    this.queryCount = 0;
  }

  public prepare(sql: string) {
    const normalized = sql.replace(/\s+/g, " ").trim();
    return {
      bind: (...params: unknown[]) => ({
        first: async <T = unknown>(): Promise<T | null> => {
          this.queryCount++;
          if (this.onSelectHook) {
            await this.onSelectHook();
          }
          if (normalized.startsWith("SELECT key, email, plan") && normalized.includes("FROM licenses")) {
            const key = String(params[0]);
            const row = this.rows.get(key);
            return row ? ({ ...row } as unknown as T) : null;
          }
          if (normalized === "SELECT email FROM licenses WHERE key = ?") {
            const key = String(params[0]);
            const row = this.rows.get(key);
            return row ? ({ email: row.email } as unknown as T) : null;
          }
          throw new Error(`Unsupported MockD1 first() SQL: ${normalized}`);
        },
        run: async () => {
          this.queryCount++;
          // Simulate async I/O boundary so concurrent workers genuinely interleave.
          await Promise.resolve();

          if (normalized.startsWith("INSERT OR IGNORE INTO licenses")) {
            const [key, email, plan, maxDevices, expiresAt, createdAt, updatedAt] = params as [
              string,
              string,
              string,
              number,
              string | null,
              string,
              string,
            ];
            if (this.rows.has(key)) {
              return { success: true, meta: { changes: 0 } };
            }
            this.rows.set(key, {
              key,
              email,
              plan,
              max_devices: maxDevices,
              expires_at: expiresAt,
              revoked: 0,
              devices_json: "[]",
              swaps_json: "[]",
              version: 0,
              created_at: createdAt,
              updated_at: updatedAt,
            });
            return { success: true, meta: { changes: 1 } };
          }

          if (normalized.startsWith("INSERT INTO licenses") && normalized.includes("ON CONFLICT(key)")) {
            const [key, email, plan, maxDevices, expiresAt, createdAt, updatedAt] = params as [
              string,
              string,
              string,
              number,
              string | null,
              string,
              string,
            ];
            const prev = this.rows.get(key);
            this.rows.set(key, {
              key,
              email,
              plan,
              max_devices: maxDevices,
              expires_at: expiresAt,
              revoked: 0,
              devices_json: "[]",
              swaps_json: "[]",
              version: prev ? prev.version + 1 : 0,
              created_at: prev ? prev.created_at : createdAt,
              updated_at: updatedAt,
            });
            return { success: true, meta: { changes: 1 } };
          }

          if (
            normalized.startsWith("UPDATE licenses SET devices_json = ?, swaps_json = ?, version = version + 1, updated_at = ? WHERE key = ? AND version = ?")
          ) {
            const [devicesJson, swapsJson, updatedAt, key, expectedVersion] = params as [
              string,
              string,
              string,
              string,
              number,
            ];
            const row = this.rows.get(key);
            if (!row || row.version !== expectedVersion) {
              return { success: true, meta: { changes: 0 } };
            }
            row.devices_json = devicesJson;
            row.swaps_json = swapsJson;
            row.version += 1;
            row.updated_at = updatedAt;
            return { success: true, meta: { changes: 1 } };
          }

          if (normalized === "UPDATE licenses SET revoked = ?, version = version + 1, updated_at = ? WHERE key = ?") {
            const [revoked, updatedAt, key] = params as [number, string, string];
            const row = this.rows.get(key);
            if (!row) {
              return { success: true, meta: { changes: 0 } };
            }
            row.revoked = revoked;
            row.version += 1;
            row.updated_at = updatedAt;
            return { success: true, meta: { changes: 1 } };
          }

          throw new Error(`Unsupported MockD1 run() SQL: ${normalized}`);
        },
      }),
    };
  }
}

const TEST_ADMIN_SECRET = "super-secret-admin-token-for-tests";
// Deterministic 32-byte Ed25519 seed (64 lowercase hex chars)
const TEST_ED25519_SEED_HEX = "11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff";

const ED25519_PKCS8_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06,
  0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);

function hexToBytes(hex: string): Uint8Array {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

async function getTestPublicKey(): Promise<CryptoKey> {
  const pkcs8 = new Uint8Array(ED25519_PKCS8_PREFIX.length + 32);
  pkcs8.set(ED25519_PKCS8_PREFIX, 0);
  pkcs8.set(hexToBytes(TEST_ED25519_SEED_HEX), ED25519_PKCS8_PREFIX.length);
  const priv = await crypto.subtle.importKey("pkcs8", pkcs8, { name: "Ed25519" }, true, ["sign"]);
  const jwk = await crypto.subtle.exportKey("jwk", priv);
  return crypto.subtle.importKey(
    "jwk",
    { kty: "OKP", crv: "Ed25519", x: jwk.x },
    { name: "Ed25519" },
    false,
    ["verify"],
  );
}

async function verifySignedToken(token: string, pubKey: CryptoKey): Promise<Record<string, unknown>> {
  const parts = token.split(".");
  assert.equal(parts.length, 2, "Token must have payload.signature format");
  const payloadBytes = Uint8Array.from(Buffer.from(parts[0], "base64"));
  const sigBytes = Uint8Array.from(Buffer.from(parts[1], "base64"));
  const valid = await crypto.subtle.verify("Ed25519", pubKey, sigBytes, payloadBytes);
  assert.equal(valid, true, "Ed25519 token signature must verify");
  return JSON.parse(new TextDecoder().decode(payloadBytes)) as Record<string, unknown>;
}

function makeDeviceHash(id: number): string {
  return id.toString(16).padStart(64, "0");
}

function makeEnv(db: MockD1Database): Env {
  return {
    LICENSES_DB: db as unknown as D1Database,
    ED25519_PRIVATE_KEY: TEST_ED25519_SEED_HEX,
    ADMIN_SECRET: TEST_ADMIN_SECRET,
  };
}

function jsonRequest(
  path: string,
  body: unknown,
  headers: Record<string, string> = {},
): Request {
  return new Request(`https://license.example.com${path}`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      ...headers,
    },
    body: typeof body === "string" ? body : JSON.stringify(body),
  });
}

async function issueLicense(
  env: Env,
  payload: Record<string, unknown>,
): Promise<{ status: number; json: Record<string, unknown> }> {
  const res = await worker.fetch(
    jsonRequest("/v1/admin/issue", payload, { Authorization: `Bearer ${TEST_ADMIN_SECRET}` }),
    env,
  );
  return { status: res.status, json: (await res.json()) as Record<string, unknown> };
}

test("1. Pre-DB gatekeeper rejects junk payloads with 400 and 0 D1 queries", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);
  const validKey = "NORY-ABCD-2345-EFGH";
  const validHash = makeDeviceHash(1);

  const cases: Array<{ name: string; req: Request }> = [
    {
      name: "wrong Content-Type",
      req: new Request("https://license.example.com/v1/activate", {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body: JSON.stringify({ key: validKey, device_hash: validHash }),
      }),
    },
    {
      name: "malformed JSON",
      req: jsonRequest("/v1/activate", "{not-json"),
    },
    {
      name: "oversized body > 4096 bytes",
      req: jsonRequest("/v1/activate", {
        key: validKey,
        device_hash: validHash,
        padding: "x".repeat(4200),
      }),
    },
    {
      name: "invalid key format on activate",
      req: jsonRequest("/v1/activate", {
        key: "BAD-KEY-1234",
        device_hash: validHash,
      }),
    },
    {
      name: "SQL injection string as key",
      req: jsonRequest("/v1/activate", {
        key: "' OR 1=1 --",
        device_hash: validHash,
      }),
    },
    {
      name: "bad device_hash (too short)",
      req: jsonRequest("/v1/activate", {
        key: validKey,
        device_hash: "deadbeef",
      }),
    },
    {
      name: "bad device_hash (non-hex chars)",
      req: jsonRequest("/v1/activate", {
        key: validKey,
        device_hash: "z".repeat(64),
      }),
    },
    {
      name: "device_name exceeds 128 chars",
      req: jsonRequest("/v1/activate", {
        key: validKey,
        device_hash: validHash,
        device_name: "A".repeat(129),
      }),
    },
    {
      name: "invalid replace_device_id",
      req: jsonRequest("/v1/activate", {
        key: validKey,
        device_hash: validHash,
        replace_device_id: "slot:notvalidhex!",
      }),
    },
    {
      name: "invalid key format on deactivate",
      req: jsonRequest("/v1/deactivate", {
        key: "INVALID",
        device_hash: validHash,
      }),
    },
    {
      name: "bad device_hash on deactivate",
      req: jsonRequest("/v1/deactivate", {
        key: validKey,
        device_hash: "1234",
      }),
    },
    {
      name: "oversized body on deactivate",
      req: jsonRequest("/v1/deactivate", {
        key: validKey,
        device_hash: validHash,
        pad: "y".repeat(4200),
      }),
    },
  ];

  for (const tc of cases) {
    db.resetQueryCount();
    const res = await worker.fetch(tc.req, env);
    assert.equal(res.status, 400, `Expected 400 for case: ${tc.name}`);
    assert.equal(db.queryCount, 0, `Expected 0 D1 queries for case: ${tc.name}`);
  }
});

test("2. Parallel double-spend race: 10 concurrent /v1/activate against max_devices=3 yields strictly <= 3 tokens and zero leaks", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);
  const pubKey = await getTestPublicKey();

  const issued = await issueLicense(env, {
    sub: "race@example.com",
    plan: "lifetime",
    max_devices: 3,
    key: "NORY-RACE-1234-5678",
  });
  assert.equal(issued.status, 201);
  const key = issued.json.key as string;

  // Barrier so all 10 initial SELECTs observe version = 0 simultaneously before any UPDATE runs.
  let arrived = 0;
  let releaseBarrier: (() => void) | null = null;
  const barrier = new Promise<void>((resolve) => {
    releaseBarrier = resolve;
  });
  db.onSelectHook = async () => {
    arrived++;
    if (arrived <= 10) {
      if (arrived === 10 && releaseBarrier) {
        releaseBarrier();
      }
      await barrier;
    }
  };

  const requests = Array.from({ length: 10 }, (_, idx) =>
    worker.fetch(
      jsonRequest("/v1/activate", {
        key,
        device_hash: makeDeviceHash(idx + 100),
        device_name: `Device-${idx + 1}`,
      }),
      env,
    ),
  );

  const responses = await Promise.all(requests);
  const parsed = await Promise.all(
    responses.map(async (r) => ({
      status: r.status,
      body: (await r.json()) as Record<string, unknown>,
    })),
  );

  const succeeded = parsed.filter((r) => r.status === 200);
  const rejected = parsed.filter((r) => r.status === 409);

  assert.ok(succeeded.length >= 1 && succeeded.length <= 3, `Expected 1..3 successes, got ${succeeded.length}`);
  assert.equal(
    succeeded.length + rejected.length,
    10,
    "Every non-winning concurrent request must receive 409 (slots_full or CONFLICT_RETRY)",
  );

  // Verify no rejected response leaked a token.
  for (const r of rejected) {
    assert.equal(r.body.token, undefined, "Rejected 409 response must never leak a signed token");
  }

  // Verify every winning token has a valid Ed25519 signature and matches persisted D1 devices.
  const persistedRow = db.rows.get(key);
  assert.ok(persistedRow);
  const persistedDevices = JSON.parse(persistedRow.devices_json) as Array<{ device_hash: string }>;
  assert.equal(persistedDevices.length, succeeded.length);
  assert.ok(persistedDevices.length <= 3);

  const persistedHashes = new Set(persistedDevices.map((d) => d.device_hash));
  for (const s of succeeded) {
    const claims = await verifySignedToken(s.body.token as string, pubKey);
    assert.ok(
      persistedHashes.has(claims.device_hash as string),
      "Every issued token must correspond to a device actually committed to D1",
    );
  }
});

test("3. /v1/admin/issue validation, duplicate protection, and overwrite: true", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);

  // Unauthorized
  const unauth = await worker.fetch(
    jsonRequest("/v1/admin/issue", { sub: "a@b.com", plan: "lifetime" }),
    env,
  );
  assert.equal(unauth.status, 401);

  // Invalid plan
  const badPlan = await issueLicense(env, { sub: "a@b.com", plan: "weekly" });
  assert.equal(badPlan.status, 400);
  assert.equal(badPlan.json.error, "INVALID_PLAN");

  // Monthly without expires_at
  const missingExp = await issueLicense(env, { sub: "a@b.com", plan: "monthly" });
  assert.equal(missingExp.status, 400);
  assert.equal(missingExp.json.error, "MISSING_EXPIRES_AT");

  // Past expires_at
  const pastExp = await issueLicense(env, {
    sub: "a@b.com",
    plan: "monthly",
    expires_at: "2020-01-01T00:00:00Z",
  });
  assert.equal(pastExp.status, 400);
  assert.equal(pastExp.json.error, "EXPIRED_TIMESTAMP");

  // Invalid max_devices
  const badMax = await issueLicense(env, {
    sub: "a@b.com",
    plan: "lifetime",
    max_devices: 11,
  });
  assert.equal(badMax.status, 400);
  assert.equal(badMax.json.error, "INVALID_MAX_DEVICES");

  // Valid issue
  const ok = await issueLicense(env, {
    sub: "alice@example.com",
    plan: "lifetime",
    max_devices: 2,
    key: "NORY-TEST-1111-2222",
  });
  assert.equal(ok.status, 201);
  assert.equal(ok.json.key, "NORY-TEST-1111-2222");

  // Duplicate without overwrite -> 409
  const dup = await issueLicense(env, {
    sub: "bob@example.com",
    plan: "lifetime",
    key: "NORY-TEST-1111-2222",
  });
  assert.equal(dup.status, 409);
  assert.equal(dup.json.error, "KEY_ALREADY_EXISTS");

  // Overwrite -> 201 and updates email/max_devices
  const overwritten = await issueLicense(env, {
    sub: "bob@example.com",
    plan: "lifetime",
    max_devices: 4,
    key: "NORY-TEST-1111-2222",
    overwrite: true,
  });
  assert.equal(overwritten.status, 201);
  assert.equal(overwritten.json.sub, "bob@example.com");
  assert.equal(db.rows.get("NORY-TEST-1111-2222")?.max_devices, 4);
});

test("4. 409 masked slot replacement and idempotent re-activation", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);
  const pubKey = await getTestPublicKey();

  const issued = await issueLicense(env, {
    sub: "slots@example.com",
    plan: "lifetime",
    max_devices: 2,
    key: "NORY-SLOT-AAAA-BBBB",
  });
  assert.equal(issued.status, 201);
  const key = issued.json.key as string;

  // Activate device 1 and device 2
  const r1 = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(1), device_name: "Laptop" }),
    env,
  );
  assert.equal(r1.status, 200);
  const b1 = (await r1.json()) as Record<string, unknown>;
  const active1 = b1.active_devices as Array<{ device_hash: string }>;
  assert.match(active1[0].device_hash, /^slot:[a-f0-9]{16}$/);

  const r2 = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(2), device_name: "Desktop" }),
    env,
  );
  assert.equal(r2.status, 200);

  // Idempotent re-activation of device 1 succeeds even when slots are full
  const r1Again = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(1), device_name: "Laptop Renamed" }),
    env,
  );
  assert.equal(r1Again.status, 200);

  // Device 3 gets 409 slots_full with masked slot IDs
  const r3Full = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(3), device_name: "Tablet" }),
    env,
  );
  assert.equal(r3Full.status, 409);
  const b3Full = (await r3Full.json()) as Record<string, unknown>;
  assert.equal(b3Full.status, "slots_full");
  const maskedSlots = b3Full.active_devices as Array<{ device_hash: string; device_name: string }>;
  assert.equal(maskedSlots.length, 2);
  assert.match(maskedSlots[0].device_hash, /^slot:[a-f0-9]{16}$/);

  // Replace slot 0 using its masked `slot:...` ID
  const r3Replace = await worker.fetch(
    jsonRequest("/v1/activate", {
      key,
      device_hash: makeDeviceHash(3),
      device_name: "Tablet",
      replace_device_id: maskedSlots[0].device_hash,
    }),
    env,
  );
  assert.equal(r3Replace.status, 200);
  const b3Replace = (await r3Replace.json()) as Record<string, unknown>;
  const claims = await verifySignedToken(b3Replace.token as string, pubKey);
  assert.equal(claims.device_hash, makeDeviceHash(3));
});

test("5. /v1/deactivate 30-day swap cooldown returns 429 SWAP_COOLDOWN", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);

  const issued = await issueLicense(env, {
    sub: "swap@example.com",
    plan: "lifetime",
    max_devices: 3,
    key: "NORY-SWAP-3333-4444",
  });
  assert.equal(issued.status, 201);
  const key = issued.json.key as string;

  // Perform 3 activate -> deactivate cycles (consuming all 3 swaps in 30d window)
  for (let i = 1; i <= 3; i++) {
    const act = await worker.fetch(
      jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(i), device_name: `D${i}` }),
      env,
    );
    assert.equal(act.status, 200);

    const deact = await worker.fetch(
      jsonRequest("/v1/deactivate", { key, device_hash: makeDeviceHash(i) }),
      env,
    );
    assert.equal(deact.status, 200);
    const body = (await deact.json()) as Record<string, unknown>;
    assert.equal(body.swaps_remaining, 3 - i);
  }

  // 4th device activates into free slot, then deactivate hits 429 SWAP_COOLDOWN
  const act4 = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(4), device_name: "D4" }),
    env,
  );
  assert.equal(act4.status, 200);

  const deact4 = await worker.fetch(
    jsonRequest("/v1/deactivate", { key, device_hash: makeDeviceHash(4) }),
    env,
  );
  assert.equal(deact4.status, 429);
  const cooldownBody = (await deact4.json()) as Record<string, unknown>;
  assert.equal(cooldownBody.error, "SWAP_COOLDOWN");
  assert.ok(typeof cooldownBody.retry_after_days === "number" && cooldownBody.retry_after_days >= 1);
});

test("6. /v1/admin/revoke returns 403 REVOKED and expired license returns 403 EXPIRED", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);

  const issued = await issueLicense(env, {
    sub: "rev@example.com",
    plan: "lifetime",
    key: "NORY-REVK-5555-6666",
  });
  assert.equal(issued.status, 201);
  const key = issued.json.key as string;

  // Revoke key
  const revokeRes = await worker.fetch(
    jsonRequest("/v1/admin/revoke", { key }, { Authorization: `Bearer ${TEST_ADMIN_SECRET}` }),
    env,
  );
  assert.equal(revokeRes.status, 200);
  const revokeJson = (await revokeRes.json()) as Record<string, unknown>;
  assert.equal(revokeJson.revoked, true);

  // Activate & deactivate both rejected with 403 REVOKED
  const actRevoked = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(9) }),
    env,
  );
  assert.equal(actRevoked.status, 403);
  assert.equal(((await actRevoked.json()) as Record<string, unknown>).error, "REVOKED");

  const deactRevoked = await worker.fetch(
    jsonRequest("/v1/deactivate", { key, device_hash: makeDeviceHash(9) }),
    env,
  );
  assert.equal(deactRevoked.status, 403);
  assert.equal(((await deactRevoked.json()) as Record<string, unknown>).error, "REVOKED");

  // Unrevoke works
  const unrevokeRes = await worker.fetch(
    jsonRequest(
      "/v1/admin/revoke",
      { key, revoked: false },
      { Authorization: `Bearer ${TEST_ADMIN_SECRET}` },
    ),
    env,
  );
  assert.equal(unrevokeRes.status, 200);
  assert.equal(((await unrevokeRes.json()) as Record<string, unknown>).revoked, false);

  // Expired license returns 403 EXPIRED on both activate and deactivate
  const row = db.rows.get(key);
  assert.ok(row);
  row.expires_at = "2021-01-01T00:00:00.000Z";

  const actExpired = await worker.fetch(
    jsonRequest("/v1/activate", { key, device_hash: makeDeviceHash(9) }),
    env,
  );
  assert.equal(actExpired.status, 403);
  assert.equal(((await actExpired.json()) as Record<string, unknown>).error, "EXPIRED");

  const deactExpired = await worker.fetch(
    jsonRequest("/v1/deactivate", { key, device_hash: makeDeviceHash(9) }),
    env,
  );
  assert.equal(deactExpired.status, 403);
  assert.equal(((await deactExpired.json()) as Record<string, unknown>).error, "EXPIRED");
});

test("7. Signing failure before D1 write never mutates row or consumes slots", async () => {
  const db = new MockD1Database();
  const env = makeEnv(db);

  const issued = await issueLicense(env, {
    sub: "signfail@example.com",
    plan: "lifetime",
    max_devices: 3,
    key: "NORY-SIGN-7777-8888",
  });
  assert.equal(issued.status, 201);
  const key = issued.json.key as string;

  const badKeyEnv: Env = { ...env, ED25519_PRIVATE_KEY: "not-a-valid-hex-seed" };
  await assert.rejects(
    () =>
      worker.fetch(
        jsonRequest("/v1/activate", {
          key,
          device_hash: makeDeviceHash(42),
          device_name: "Broken Sign",
        }),
        badKeyEnv,
      ),
  );

  const row = db.rows.get(key);
  assert.ok(row);
  assert.equal(row.devices_json, "[]");
  assert.equal(row.version, 0);
});
