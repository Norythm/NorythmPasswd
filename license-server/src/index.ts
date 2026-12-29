export interface Env {
  LICENSES_KV: KVNamespace;
  /** 32-byte raw Ed25519 private seed encoded as 64 lowercase hex chars (`wrangler secret put ED25519_PRIVATE_KEY`). */
  ED25519_PRIVATE_KEY: string;
  /** Bearer secret protecting `/v1/admin/issue` (`wrangler secret put ADMIN_SECRET`). */
  ADMIN_SECRET: string;
}

interface ActiveDeviceSlot {
  device_hash: string;
  device_name: string;
  activated_at: string;
}

type LicensePlan = "monthly" | "yearly" | "lifetime";

interface LicenseRecord {
  key: string;
  sub: string;
  tier: "pro" | "free";
  plan: LicensePlan;
  expires_at: string | null;
  max_devices: number;
  revoked: boolean;
  devices: ActiveDeviceSlot[];
  /** Epoch milliseconds of device replacement swaps (enforces rolling 30-day swap limit). */
  swap_timestamps: number[];
  created_at: string;
}

interface LicenseClaims {
  sub: string;
  tier: "pro" | "free";
  plan: LicensePlan;
  issued_at: string;
  expires_at: string | null;
  device_hash: string;
  device_name: string;
}

const DEFAULT_MAX_DEVICES = 3;
const MAX_SWAPS_PER_WINDOW = 3;
const SWAP_WINDOW_MS = 30 * 24 * 60 * 60 * 1000;
const KEY_CHARSET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

// RFC 8410 PKCS#8 header wrapping a raw 32-byte Ed25519 private seed:
// 30 2e 02 01 00 30 05 06 03 2b 65 70 04 22 04 20 || <32-byte seed>
const ED25519_PKCS8_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06,
  0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
    },
  });
}

function hexToBytes(hex: string): Uint8Array {
  const clean = hex.trim().toLowerCase();
  if (clean.length % 2 !== 0 || !/^[0-9a-f]+$/.test(clean)) {
    throw new Error("invalid hex string");
  }
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary);
}

/**
 * Sign `claims` using native Web Crypto Ed25519 into the exact canonical token format
 * verified by `masterpasswd-core/src/crypto.rs`:
 *   `{standard_base64(utf8_json)}.{standard_base64(ed25519_sig_over_utf8_json)}`
 */
async function signLicenseToken(privateKeyHex: string, claims: LicenseClaims): Promise<string> {
  const seed = hexToBytes(privateKeyHex);
  if (seed.length !== 32) {
    throw new Error("ED25519_PRIVATE_KEY must be 32 bytes (64 hex chars)");
  }

  const pkcs8 = new Uint8Array(ED25519_PKCS8_PREFIX.length + 32);
  pkcs8.set(ED25519_PKCS8_PREFIX, 0);
  pkcs8.set(seed, ED25519_PKCS8_PREFIX.length);

  const key = await crypto.subtle.importKey(
    "pkcs8",
    pkcs8,
    { name: "Ed25519" },
    false,
    ["sign"],
  );

  const payloadJson = JSON.stringify(claims);
  const payloadBytes = new TextEncoder().encode(payloadJson);
  const sigBuf = await crypto.subtle.sign("Ed25519", key, payloadBytes);

  return `${bytesToBase64(payloadBytes)}.${bytesToBase64(new Uint8Array(sigBuf))}`;
}

function normalizeLicenseKey(raw: string): string {
  return raw.trim().toUpperCase();
}

function normalizePlan(raw: string | undefined): LicensePlan | null {
  const cleaned = (raw ?? "lifetime").trim().toLowerCase();
  if (cleaned === "monthly" || cleaned === "yearly" || cleaned === "lifetime") {
    return cleaned;
  }
  return null;
}

function isValidDeviceHash(hash: string): boolean {
  return /^[0-9a-f]{64}$/i.test(hash.trim());
}

function sanitizeDeviceName(raw: string | undefined): string {
  const cleaned = (raw ?? "").trim().replace(/[\r\n\t]+/g, " ");
  return cleaned.length > 0 ? cleaned.slice(0, 80) : "Unknown Device";
}

function generateLicenseKey(): string {
  const rnd = new Uint8Array(12);
  crypto.getRandomValues(rnd);
  let chars = "";
  for (let i = 0; i < 12; i++) {
    chars += KEY_CHARSET[rnd[i] % KEY_CHARSET.length];
  }
  return `NORY-${chars.slice(0, 4)}-${chars.slice(4, 8)}-${chars.slice(8, 12)}`;
}

function constantTimeEqual(a: string, b: string): boolean {
  const enc = new TextEncoder();
  const ab = enc.encode(a);
  const bb = enc.encode(b);
  if (ab.length !== bb.length) return false;
  let diff = 0;
  for (let i = 0; i < ab.length; i++) {
    diff |= ab[i] ^ bb[i];
  }
  return diff === 0;
}

function kvKey(normalizedKey: string): string {
  return `license:${normalizedKey}`;
}

async function handleActivate(request: Request, env: Env): Promise<Response> {
  let body: {
    key?: string;
    device_hash?: string;
    device_name?: string;
    replace_device_id?: string;
  };
  try {
    body = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }

  const key = normalizeLicenseKey(body.key ?? "");
  const deviceHash = (body.device_hash ?? "").trim().toLowerCase();
  const deviceName = sanitizeDeviceName(body.device_name);
  const replaceId = body.replace_device_id?.trim().toLowerCase() || undefined;

  if (!key) {
    return jsonResponse({ error: "MISSING_KEY", message: "License key is required." }, 400);
  }
  if (!isValidDeviceHash(deviceHash)) {
    return jsonResponse({ error: "INVALID_DEVICE", message: "Valid device_hash is required." }, 400);
  }

  const record = await env.LICENSES_KV.get<LicenseRecord>(kvKey(key), "json");
  if (!record) {
    return jsonResponse({ error: "INVALID_KEY", message: "License key not found." }, 404);
  }
  if (record.revoked) {
    return jsonResponse({ error: "REVOKED", message: "This license key has been revoked." }, 403);
  }

  const nowMs = Date.now();
  const nowIso = new Date(nowMs).toISOString();
  const maxDevices = record.max_devices || DEFAULT_MAX_DEVICES;
  const normalizedPlan = normalizePlan(record.plan) ?? "lifetime";
  record.plan = normalizedPlan;

  // Prune swap timestamps to rolling 30-day window
  record.swap_timestamps = (record.swap_timestamps ?? []).filter(
    (ts) => nowMs - ts < SWAP_WINDOW_MS,
  );

  // Idempotent re-activation if this device is already registered
  const existingIdx = record.devices.findIndex(
    (d) => d.device_hash.toLowerCase() === deviceHash,
  );
  if (existingIdx >= 0) {
    record.devices[existingIdx].device_name = deviceName;
    await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));
    const claims: LicenseClaims = {
      sub: record.sub,
      tier: record.tier,
      plan: record.plan,
      issued_at: nowIso,
      expires_at: record.expires_at,
      device_hash: deviceHash,
      device_name: deviceName,
    };
    const token = await signLicenseToken(env.ED25519_PRIVATE_KEY, claims);
    return jsonResponse({
      status: "activated",
      token,
      claims,
      active_devices: record.devices,
      max_devices: maxDevices,
    });
  }

  // Handle explicit device replacement
  if (replaceId) {
    const replaceIdx = record.devices.findIndex(
      (d) => d.device_hash.toLowerCase() === replaceId,
    );
    if (replaceIdx < 0) {
      return jsonResponse(
        { error: "DEVICE_NOT_FOUND", message: "Selected device slot no longer exists." },
        404,
      );
    }

    if (record.swap_timestamps.length >= MAX_SWAPS_PER_WINDOW) {
      const oldest = Math.min(...record.swap_timestamps);
      const retryDays = Math.max(
        1,
        Math.ceil((oldest + SWAP_WINDOW_MS - nowMs) / (24 * 60 * 60 * 1000)),
      );
      return jsonResponse(
        {
          error: "SWAP_COOLDOWN",
          retry_after_days: retryDays,
          message: `Monthly device swap limit reached (${MAX_SWAPS_PER_WINDOW}/30d). Try again in ${retryDays} day(s).`,
        },
        429,
      );
    }

    record.devices.splice(replaceIdx, 1);
    record.swap_timestamps.push(nowMs);
  } else if (record.devices.length >= maxDevices) {
    const swapsRemaining = Math.max(0, MAX_SWAPS_PER_WINDOW - record.swap_timestamps.length);
    const cooldownDays =
      swapsRemaining === 0 && record.swap_timestamps.length > 0
        ? Math.max(
            1,
            Math.ceil(
              (Math.min(...record.swap_timestamps) + SWAP_WINDOW_MS - nowMs) /
                (24 * 60 * 60 * 1000),
            ),
          )
        : 0;
    return jsonResponse(
      {
        status: "slots_full",
        active_devices: record.devices,
        max_devices: maxDevices,
        swaps_remaining: swapsRemaining,
        cooldown_days: cooldownDays,
      },
      409,
    );
  }

  record.devices.push({
    device_hash: deviceHash,
    device_name: deviceName,
    activated_at: nowIso,
  });
  await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));

  const claims: LicenseClaims = {
    sub: record.sub,
    tier: record.tier,
    plan: record.plan,
    issued_at: nowIso,
    expires_at: record.expires_at,
    device_hash: deviceHash,
    device_name: deviceName,
  };
  const token = await signLicenseToken(env.ED25519_PRIVATE_KEY, claims);

  return jsonResponse({
    status: "activated",
    token,
    claims,
    active_devices: record.devices,
    max_devices: maxDevices,
  });
}

async function handleDeactivate(request: Request, env: Env): Promise<Response> {
  let body: { key?: string; device_hash?: string };
  try {
    body = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }

  const key = normalizeLicenseKey(body.key ?? "");
  const deviceHash = (body.device_hash ?? "").trim().toLowerCase();
  if (!key || !isValidDeviceHash(deviceHash)) {
    return jsonResponse(
      { error: "INVALID_REQUEST", message: "License key and device_hash are required." },
      400,
    );
  }

  const record = await env.LICENSES_KV.get<LicenseRecord>(kvKey(key), "json");
  if (!record) {
    return jsonResponse({ error: "INVALID_KEY", message: "License key not found." }, 404);
  }

  const before = record.devices.length;
  record.devices = record.devices.filter((d) => d.device_hash.toLowerCase() !== deviceHash);
  if (record.devices.length !== before) {
    await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));
  }

  return jsonResponse({
    status: "deactivated",
    active_devices: record.devices,
    max_devices: record.max_devices || DEFAULT_MAX_DEVICES,
  });
}

async function handleAdminIssue(request: Request, env: Env): Promise<Response> {
  const auth = request.headers.get("Authorization") ?? "";
  const expected = `Bearer ${env.ADMIN_SECRET ?? ""}`;
  if (!env.ADMIN_SECRET || !constantTimeEqual(auth, expected)) {
    return jsonResponse({ error: "UNAUTHORIZED", message: "Invalid admin token." }, 401);
  }

  let body: {
    sub?: string;
    plan?: string;
    expires_at?: string | null;
    max_devices?: number;
    key?: string;
  };
  try {
    body = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }

  const sub = (body.sub ?? "").trim();
  if (!sub) {
    return jsonResponse({ error: "MISSING_SUB", message: "Customer email/sub is required." }, 400);
  }

  const plan = normalizePlan(body.plan);
  if (!plan) {
    return jsonResponse(
      {
        error: "INVALID_PLAN",
        message: "Invalid plan. Expected one of: monthly, yearly, lifetime.",
      },
      400,
    );
  }
  const maxDevices = Math.max(1, Math.min(10, body.max_devices ?? DEFAULT_MAX_DEVICES));
  const key = body.key ? normalizeLicenseKey(body.key) : generateLicenseKey();

  const record: LicenseRecord = {
    key,
    sub,
    tier: "pro",
    plan,
    expires_at: body.expires_at ?? null,
    max_devices: maxDevices,
    revoked: false,
    devices: [],
    swap_timestamps: [],
    created_at: new Date().toISOString(),
  };

  await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));

  return jsonResponse(
    {
      key,
      sub,
      plan,
      max_devices: maxDevices,
      created_at: record.created_at,
    },
    201,
  );
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (request.method === "GET" && url.pathname === "/health") {
      return jsonResponse({ status: "ok" });
    }
    if (request.method === "POST" && url.pathname === "/v1/activate") {
      return handleActivate(request, env);
    }
    if (request.method === "POST" && url.pathname === "/v1/deactivate") {
      return handleDeactivate(request, env);
    }
    if (request.method === "POST" && url.pathname === "/v1/admin/issue") {
      return handleAdminIssue(request, env);
    }
    return jsonResponse({ error: "NOT_FOUND", message: "Route not found." }, 404);
  },
};
