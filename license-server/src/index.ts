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
      "X-Content-Type-Options": "nosniff",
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

async function constantTimeEqual(a: string, b: string): Promise<boolean> {
  const enc = new TextEncoder();
  const [ha, hb] = await Promise.all([
    crypto.subtle.digest("SHA-256", enc.encode(a)),
    crypto.subtle.digest("SHA-256", enc.encode(b)),
  ]);
  const ab = new Uint8Array(ha);
  const bb = new Uint8Array(hb);
  let diff = 0;
  for (let i = 0; i < ab.length; i++) {
    diff |= ab[i] ^ bb[i];
  }
  return diff === 0;
}

async function computeOpaqueSlotId(licenseKey: string, deviceHash: string): Promise<string> {
  const data = new TextEncoder().encode(`slot-v1:${licenseKey}:${deviceHash.toLowerCase()}`);
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", data));
  let hex = "";
  for (let i = 0; i < 8; i++) {
    hex += digest[i].toString(16).padStart(2, "0");
  }
  return `slot:${hex}`;
}

async function maskActiveDevicesForResponse(
  licenseKey: string,
  devices: ActiveDeviceSlot[],
): Promise<ActiveDeviceSlot[]> {
  return Promise.all(
    devices.map(async (d) => ({
      device_hash: await computeOpaqueSlotId(licenseKey, d.device_hash),
      device_name: d.device_name,
      activated_at: d.activated_at,
    })),
  );
}

function isRecordObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseIsoTimestampMs(raw: string | null | undefined): number | null {
  if (!raw) return null;
  const ms = Date.parse(raw);
  return Number.isFinite(ms) ? ms : null;
}

function isRecordExpired(expiresAt: string | null | undefined, nowMs: number): boolean {
  const expMs = parseIsoTimestampMs(expiresAt);
  return expMs !== null && nowMs >= expMs;
}

function computeRetryAfterDays(swapTimestamps: number[], nowMs: number): number {
  if (swapTimestamps.length === 0) return 1;
  const oldest = Math.min(...swapTimestamps);
  return Math.max(1, Math.ceil((oldest + SWAP_WINDOW_MS - nowMs) / (24 * 60 * 60 * 1000)));
}

function kvKey(normalizedKey: string): string {
  return `license:${normalizedKey}`;
}

async function handleActivate(request: Request, env: Env): Promise<Response> {
  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }
  if (!isRecordObject(rawBody)) {
    return jsonResponse({ error: "INVALID_JSON", message: "Expected JSON object body." }, 400);
  }
  if (
    (rawBody.key !== undefined && typeof rawBody.key !== "string") ||
    (rawBody.device_hash !== undefined && typeof rawBody.device_hash !== "string") ||
    (rawBody.device_name !== undefined && typeof rawBody.device_name !== "string") ||
    (rawBody.replace_device_id !== undefined &&
      rawBody.replace_device_id !== null &&
      typeof rawBody.replace_device_id !== "string")
  ) {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const key = normalizeLicenseKey((rawBody.key as string | undefined) ?? "");
  const deviceHash = ((rawBody.device_hash as string | undefined) ?? "").trim().toLowerCase();
  const deviceName = sanitizeDeviceName(rawBody.device_name as string | undefined);
  const replaceId =
    typeof rawBody.replace_device_id === "string"
      ? rawBody.replace_device_id.trim().toLowerCase() || undefined
      : undefined;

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
  if (isRecordExpired(record.expires_at, nowMs)) {
    return jsonResponse({ error: "EXPIRED", message: "This license key has expired." }, 403);
  }

  const nowIso = new Date(nowMs).toISOString();
  const maxDevices = record.max_devices || DEFAULT_MAX_DEVICES;
  const normalizedPlan = normalizePlan(record.plan) ?? "lifetime";
  record.plan = normalizedPlan;
  if (!Array.isArray(record.devices)) {
    record.devices = [];
  }

  // Prune swap timestamps to rolling 30-day window
  record.swap_timestamps = (record.swap_timestamps ?? []).filter(
    (ts) => typeof ts === "number" && nowMs - ts < SWAP_WINDOW_MS,
  );

  // Idempotent re-activation if this device is already registered
  const existingIdx = record.devices.findIndex(
    (d) => d.device_hash.toLowerCase() === deviceHash,
  );
  if (existingIdx >= 0) {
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
    record.devices[existingIdx].device_name = deviceName;
    await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));
    return jsonResponse({
      status: "activated",
      token,
      claims,
      active_devices: await maskActiveDevicesForResponse(key, record.devices),
      max_devices: maxDevices,
    });
  }

  // Handle explicit device replacement (accepts masked `slot:...` ID or raw device_hash)
  if (replaceId) {
    let replaceIdx = -1;
    for (let i = 0; i < record.devices.length; i++) {
      const slot = record.devices[i];
      const slotId = await computeOpaqueSlotId(key, slot.device_hash);
      if (slot.device_hash.toLowerCase() === replaceId || slotId === replaceId) {
        replaceIdx = i;
        break;
      }
    }
    if (replaceIdx < 0) {
      return jsonResponse(
        { error: "DEVICE_NOT_FOUND", message: "Selected device slot no longer exists." },
        404,
      );
    }

    if (record.swap_timestamps.length >= MAX_SWAPS_PER_WINDOW) {
      const retryDays = computeRetryAfterDays(record.swap_timestamps, nowMs);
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
        ? computeRetryAfterDays(record.swap_timestamps, nowMs)
        : 0;
    return jsonResponse(
      {
        status: "slots_full",
        active_devices: await maskActiveDevicesForResponse(key, record.devices),
        max_devices: maxDevices,
        swaps_remaining: swapsRemaining,
        cooldown_days: cooldownDays,
      },
      409,
    );
  }

  const claims: LicenseClaims = {
    sub: record.sub,
    tier: record.tier,
    plan: record.plan,
    issued_at: nowIso,
    expires_at: record.expires_at,
    device_hash: deviceHash,
    device_name: deviceName,
  };
  // Sign token BEFORE writing KV so a signing error never corrupts device slots.
  const token = await signLicenseToken(env.ED25519_PRIVATE_KEY, claims);

  record.devices.push({
    device_hash: deviceHash,
    device_name: deviceName,
    activated_at: nowIso,
  });
  await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));

  return jsonResponse({
    status: "activated",
    token,
    claims,
    active_devices: await maskActiveDevicesForResponse(key, record.devices),
    max_devices: maxDevices,
  });
}

async function handleDeactivate(request: Request, env: Env): Promise<Response> {
  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }
  if (!isRecordObject(rawBody)) {
    return jsonResponse({ error: "INVALID_JSON", message: "Expected JSON object body." }, 400);
  }
  if (
    (rawBody.key !== undefined && typeof rawBody.key !== "string") ||
    (rawBody.device_hash !== undefined && typeof rawBody.device_hash !== "string")
  ) {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const key = normalizeLicenseKey((rawBody.key as string | undefined) ?? "");
  const deviceHash = ((rawBody.device_hash as string | undefined) ?? "").trim().toLowerCase();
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
  if (record.revoked) {
    return jsonResponse({ error: "REVOKED", message: "This license key has been revoked." }, 403);
  }

  const nowMs = Date.now();
  if (isRecordExpired(record.expires_at, nowMs)) {
    return jsonResponse({ error: "EXPIRED", message: "This license key has expired." }, 403);
  }

  if (!Array.isArray(record.devices)) {
    record.devices = [];
  }
  record.swap_timestamps = (record.swap_timestamps ?? []).filter(
    (ts) => typeof ts === "number" && nowMs - ts < SWAP_WINDOW_MS,
  );

  const idx = record.devices.findIndex((d) => d.device_hash.toLowerCase() === deviceHash);
  if (idx >= 0) {
    // Enforce the same rolling 30-day swap quota on deactivation to prevent infinite slot cycling.
    if (record.swap_timestamps.length >= MAX_SWAPS_PER_WINDOW) {
      const retryDays = computeRetryAfterDays(record.swap_timestamps, nowMs);
      return jsonResponse(
        {
          error: "SWAP_COOLDOWN",
          retry_after_days: retryDays,
          message: `Monthly device swap limit reached (${MAX_SWAPS_PER_WINDOW}/30d). Try again in ${retryDays} day(s).`,
        },
        429,
      );
    }
    record.devices.splice(idx, 1);
    record.swap_timestamps.push(nowMs);
    await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));
  }

  return jsonResponse({
    status: "deactivated",
    active_devices: await maskActiveDevicesForResponse(key, record.devices),
    max_devices: record.max_devices || DEFAULT_MAX_DEVICES,
    swaps_remaining: Math.max(0, MAX_SWAPS_PER_WINDOW - record.swap_timestamps.length),
  });
}

async function isAdminAuthorized(request: Request, env: Env): Promise<boolean> {
  const auth = request.headers.get("Authorization") ?? "";
  if (!env.ADMIN_SECRET) return false;
  return constantTimeEqual(auth, `Bearer ${env.ADMIN_SECRET}`);
}

async function handleAdminIssue(request: Request, env: Env): Promise<Response> {
  if (!(await isAdminAuthorized(request, env))) {
    return jsonResponse({ error: "UNAUTHORIZED", message: "Invalid admin token." }, 401);
  }

  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }
  if (!isRecordObject(rawBody)) {
    return jsonResponse({ error: "INVALID_JSON", message: "Expected JSON object body." }, 400);
  }
  if (
    (rawBody.sub !== undefined && typeof rawBody.sub !== "string") ||
    (rawBody.plan !== undefined && typeof rawBody.plan !== "string") ||
    (rawBody.expires_at !== undefined &&
      rawBody.expires_at !== null &&
      typeof rawBody.expires_at !== "string") ||
    (rawBody.key !== undefined && typeof rawBody.key !== "string") ||
    (rawBody.overwrite !== undefined && typeof rawBody.overwrite !== "boolean")
  ) {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const sub = ((rawBody.sub as string | undefined) ?? "").trim();
  if (!sub) {
    return jsonResponse({ error: "MISSING_SUB", message: "Customer email/sub is required." }, 400);
  }

  const plan = normalizePlan(rawBody.plan as string | undefined);
  if (!plan) {
    return jsonResponse(
      {
        error: "INVALID_PLAN",
        message: "Invalid plan. Expected one of: monthly, yearly, lifetime.",
      },
      400,
    );
  }

  const expiresAtRaw =
    typeof rawBody.expires_at === "string" ? rawBody.expires_at.trim() || null : null;
  if (expiresAtRaw !== null) {
    const parsedMs = parseIsoTimestampMs(expiresAtRaw);
    if (parsedMs === null) {
      return jsonResponse(
        { error: "INVALID_EXPIRES_AT", message: "expires_at must be a valid RFC 3339 timestamp." },
        400,
      );
    }
    if (parsedMs <= Date.now()) {
      return jsonResponse(
        { error: "EXPIRED_TIMESTAMP", message: "expires_at must be in the future." },
        400,
      );
    }
  } else if (plan === "monthly" || plan === "yearly") {
    return jsonResponse(
      {
        error: "MISSING_EXPIRES_AT",
        message: `expires_at is required for ${plan} plans.`,
      },
      400,
    );
  }

  let maxDevices = DEFAULT_MAX_DEVICES;
  if (rawBody.max_devices !== undefined) {
    if (
      typeof rawBody.max_devices !== "number" ||
      !Number.isInteger(rawBody.max_devices) ||
      rawBody.max_devices < 1 ||
      rawBody.max_devices > 10
    ) {
      return jsonResponse(
        { error: "INVALID_MAX_DEVICES", message: "max_devices must be an integer between 1 and 10." },
        400,
      );
    }
    maxDevices = rawBody.max_devices;
  }

  const key = rawBody.key ? normalizeLicenseKey(rawBody.key as string) : generateLicenseKey();
  const overwrite = rawBody.overwrite === true;
  if (!overwrite) {
    const existing = await env.LICENSES_KV.get(kvKey(key));
    if (existing !== null) {
      return jsonResponse(
        { error: "KEY_ALREADY_EXISTS", message: "License key already exists." },
        409,
      );
    }
  }

  const record: LicenseRecord = {
    key,
    sub,
    tier: "pro",
    plan,
    expires_at: expiresAtRaw ? new Date(Date.parse(expiresAtRaw)).toISOString() : null,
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
      expires_at: record.expires_at,
      max_devices: maxDevices,
      created_at: record.created_at,
    },
    201,
  );
}

async function handleAdminRevoke(request: Request, env: Env): Promise<Response> {
  if (!(await isAdminAuthorized(request, env))) {
    return jsonResponse({ error: "UNAUTHORIZED", message: "Invalid admin token." }, 401);
  }

  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400);
  }
  if (!isRecordObject(rawBody) || typeof rawBody.key !== "string") {
    return jsonResponse({ error: "MISSING_KEY", message: "License key is required." }, 400);
  }

  const key = normalizeLicenseKey(rawBody.key);
  if (!key) {
    return jsonResponse({ error: "MISSING_KEY", message: "License key is required." }, 400);
  }

  const record = await env.LICENSES_KV.get<LicenseRecord>(kvKey(key), "json");
  if (!record) {
    return jsonResponse({ error: "INVALID_KEY", message: "License key not found." }, 404);
  }

  record.revoked = rawBody.revoked !== false;
  await env.LICENSES_KV.put(kvKey(key), JSON.stringify(record));

  return jsonResponse({
    key,
    sub: record.sub,
    revoked: record.revoked,
  });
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
    if (request.method === "POST" && url.pathname === "/v1/admin/revoke") {
      return handleAdminRevoke(request, env);
    }
    return jsonResponse({ error: "NOT_FOUND", message: "Route not found." }, 404);
  },
};
