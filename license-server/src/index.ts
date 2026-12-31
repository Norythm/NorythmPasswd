export interface Env {
  LICENSES_DB: D1Database;
  /** 32-byte raw Ed25519 private seed encoded as 64 lowercase hex chars (`wrangler secret put ED25519_PRIVATE_KEY`). */
  ED25519_PRIVATE_KEY: string;
  /** Bearer secret protecting `/v1/admin/*` (`wrangler secret put ADMIN_SECRET`). */
  ADMIN_SECRET: string;
}

interface ActiveDeviceSlot {
  device_hash: string;
  device_name: string;
  activated_at: string;
}

type LicensePlan = "monthly" | "yearly" | "lifetime";

interface LicenseRow {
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
const MAX_BODY_BYTES = 4096;
const MAX_DEVICE_NAME_LEN = 128;
const MAX_CAS_ATTEMPTS = 3; // 1 initial attempt + 2 retries on optimistic lock contention
const KEY_CHARSET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

const LICENSE_KEY_RE = /^NORY-[A-Z0-9]{4}-[A-Z0-9]{4}-[A-Z0-9]{4}$/;
const DEVICE_HASH_RE = /^[a-fA-F0-9]{64}$/;
const OPAQUE_SLOT_ID_RE = /^slot:[a-f0-9]{16}$/;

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

function isValidLicenseKey(key: string): boolean {
  return LICENSE_KEY_RE.test(key);
}

function normalizePlan(raw: string | undefined): LicensePlan | null {
  const cleaned = (raw ?? "lifetime").trim().toLowerCase();
  if (cleaned === "monthly" || cleaned === "yearly" || cleaned === "lifetime") {
    return cleaned;
  }
  return null;
}

function isValidDeviceHash(hash: string): boolean {
  return DEVICE_HASH_RE.test(hash);
}

function isValidReplaceDeviceId(value: string): boolean {
  return DEVICE_HASH_RE.test(value) || OPAQUE_SLOT_ID_RE.test(value);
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

function parseDevicesJson(raw: string): ActiveDeviceSlot[] {
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(
      (item): item is ActiveDeviceSlot =>
        isRecordObject(item) &&
        typeof item.device_hash === "string" &&
        typeof item.device_name === "string" &&
        typeof item.activated_at === "string",
    );
  } catch {
    return [];
  }
}

function parseActiveSwapsJson(raw: string, nowMs: number): number[] {
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(
      (ts): ts is number =>
        typeof ts === "number" && Number.isFinite(ts) && nowMs - ts < SWAP_WINDOW_MS,
    );
  } catch {
    return [];
  }
}

type JsonBodyParseResult =
  | { ok: true; data: Record<string, unknown> }
  | { ok: false; response: Response };

/**
 * Strict pre-DB JSON body reader:
 * - Enforces `Content-Type: application/json`
 * - Enforces body byte cap <= 4096 (both via Content-Length and streaming read)
 * - Parses UTF-8 JSON object
 */
async function readJsonObjectBounded(request: Request): Promise<JsonBodyParseResult> {
  const contentType = request.headers.get("Content-Type") ?? "";
  const mediaType = contentType.split(";")[0]?.trim().toLowerCase() ?? "";
  if (mediaType !== "application/json") {
    return {
      ok: false,
      response: jsonResponse(
        { error: "INVALID_CONTENT_TYPE", message: "Content-Type must be application/json." },
        400,
      ),
    };
  }

  const contentLengthHeader = request.headers.get("Content-Length");
  if (contentLengthHeader !== null) {
    const declaredLength = Number(contentLengthHeader);
    if (!Number.isFinite(declaredLength) || declaredLength < 0) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "INVALID_CONTENT_LENGTH", message: "Invalid Content-Length header." },
          400,
        ),
      };
    }
    if (declaredLength > MAX_BODY_BYTES) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "PAYLOAD_TOO_LARGE", message: `Request body exceeds ${MAX_BODY_BYTES} bytes.` },
          400,
        ),
      };
    }
  }

  let bodyBytes: Uint8Array;
  if (request.body) {
    const reader = request.body.getReader();
    const chunks: Uint8Array[] = [];
    let totalBytes = 0;
    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        if (!value || value.byteLength === 0) continue;
        totalBytes += value.byteLength;
        if (totalBytes > MAX_BODY_BYTES) {
          await reader.cancel();
          return {
            ok: false,
            response: jsonResponse(
              {
                error: "PAYLOAD_TOO_LARGE",
                message: `Request body exceeds ${MAX_BODY_BYTES} bytes.`,
              },
              400,
            ),
          };
        }
        chunks.push(value);
      }
    } catch {
      return {
        ok: false,
        response: jsonResponse({ error: "INVALID_BODY", message: "Failed to read request body." }, 400),
      };
    }
    bodyBytes = new Uint8Array(totalBytes);
    let offset = 0;
    for (const chunk of chunks) {
      bodyBytes.set(chunk, offset);
      offset += chunk.byteLength;
    }
  } else {
    const buf = await request.arrayBuffer();
    if (buf.byteLength > MAX_BODY_BYTES) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "PAYLOAD_TOO_LARGE", message: `Request body exceeds ${MAX_BODY_BYTES} bytes.` },
          400,
        ),
      };
    }
    bodyBytes = new Uint8Array(buf);
  }

  let parsed: unknown;
  try {
    const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(bodyBytes);
    parsed = JSON.parse(text);
  } catch {
    return {
      ok: false,
      response: jsonResponse({ error: "INVALID_JSON", message: "Invalid JSON body." }, 400),
    };
  }

  if (!isRecordObject(parsed)) {
    return {
      ok: false,
      response: jsonResponse({ error: "INVALID_JSON", message: "Expected JSON object body." }, 400),
    };
  }

  return { ok: true, data: parsed };
}

async function fetchLicenseRow(db: D1Database, key: string): Promise<LicenseRow | null> {
  return db
    .prepare(
      `SELECT key, email, plan, max_devices, expires_at, revoked, devices_json, swaps_json, version, created_at, updated_at
       FROM licenses
       WHERE key = ?`,
    )
    .bind(key)
    .first<LicenseRow>();
}

async function handleActivate(request: Request, env: Env): Promise<Response> {
  // === Pre-DB Gatekeeper (0 D1 queries on invalid/junk traffic) ===
  const bodyResult = await readJsonObjectBounded(request);
  if (!bodyResult.ok) return bodyResult.response;
  const rawBody = bodyResult.data;

  if (
    typeof rawBody.key !== "string" ||
    typeof rawBody.device_hash !== "string" ||
    (rawBody.device_name !== undefined && typeof rawBody.device_name !== "string") ||
    (rawBody.replace_device_id !== undefined &&
      rawBody.replace_device_id !== null &&
      typeof rawBody.replace_device_id !== "string")
  ) {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const key = normalizeLicenseKey(rawBody.key);
  if (!key) {
    return jsonResponse({ error: "MISSING_KEY", message: "License key is required." }, 400);
  }
  if (!isValidLicenseKey(key)) {
    return jsonResponse(
      { error: "INVALID_KEY_FORMAT", message: "License key must match NORY-XXXX-XXXX-XXXX." },
      400,
    );
  }

  if (!isValidDeviceHash(rawBody.device_hash)) {
    return jsonResponse(
      { error: "INVALID_DEVICE", message: "device_hash must be a 64-character hex SHA-256 string." },
      400,
    );
  }
  const deviceHash = rawBody.device_hash.toLowerCase();

  if (rawBody.device_name !== undefined && rawBody.device_name.length > MAX_DEVICE_NAME_LEN) {
    return jsonResponse(
      {
        error: "INVALID_DEVICE_NAME",
        message: `device_name must be at most ${MAX_DEVICE_NAME_LEN} characters.`,
      },
      400,
    );
  }
  const deviceName = sanitizeDeviceName(rawBody.device_name);

  let replaceId: string | undefined;
  if (typeof rawBody.replace_device_id === "string") {
    if (!isValidReplaceDeviceId(rawBody.replace_device_id)) {
      return jsonResponse(
        {
          error: "INVALID_REPLACE_DEVICE_ID",
          message: "replace_device_id must be a 64-char hex hash or slot:<16-hex>.",
        },
        400,
      );
    }
    replaceId = rawBody.replace_device_id.toLowerCase();
  }

  // === Optimistic Locking (CAS) Loop against D1 ===
  for (let attempt = 0; attempt < MAX_CAS_ATTEMPTS; attempt++) {
    const row = await fetchLicenseRow(env.LICENSES_DB, key);
    if (!row) {
      return jsonResponse({ error: "INVALID_KEY", message: "License key not found." }, 404);
    }
    if (row.revoked !== 0) {
      return jsonResponse({ error: "REVOKED", message: "This license key has been revoked." }, 403);
    }

    const nowMs = Date.now();
    if (isRecordExpired(row.expires_at, nowMs)) {
      return jsonResponse({ error: "EXPIRED", message: "This license key has expired." }, 403);
    }

    const nowIso = new Date(nowMs).toISOString();
    const maxDevices = row.max_devices || DEFAULT_MAX_DEVICES;
    const plan = normalizePlan(row.plan) ?? "lifetime";
    const devices = parseDevicesJson(row.devices_json);
    const swaps = parseActiveSwapsJson(row.swaps_json, nowMs);

    const existingIdx = devices.findIndex((d) => d.device_hash.toLowerCase() === deviceHash);
    if (existingIdx >= 0) {
      // Idempotent re-activation: refresh device_name and issue fresh signed token.
      devices[existingIdx] = {
        ...devices[existingIdx],
        device_name: deviceName,
      };
    } else if (replaceId) {
      // Explicit slot replacement (accepts masked `slot:...` ID or raw 64-hex device_hash)
      let replaceIdx = -1;
      for (let i = 0; i < devices.length; i++) {
        const slot = devices[i];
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

      if (swaps.length >= MAX_SWAPS_PER_WINDOW) {
        const retryDays = computeRetryAfterDays(swaps, nowMs);
        return jsonResponse(
          {
            error: "SWAP_COOLDOWN",
            retry_after_days: retryDays,
            message: `Monthly device swap limit reached (${MAX_SWAPS_PER_WINDOW}/30d). Try again in ${retryDays} day(s).`,
          },
          429,
        );
      }

      devices.splice(replaceIdx, 1);
      swaps.push(nowMs);
      devices.push({
        device_hash: deviceHash,
        device_name: deviceName,
        activated_at: nowIso,
      });
    } else if (devices.length >= maxDevices) {
      const swapsRemaining = Math.max(0, MAX_SWAPS_PER_WINDOW - swaps.length);
      const cooldownDays =
        swapsRemaining === 0 && swaps.length > 0 ? computeRetryAfterDays(swaps, nowMs) : 0;
      return jsonResponse(
        {
          status: "slots_full",
          active_devices: await maskActiveDevicesForResponse(key, devices),
          max_devices: maxDevices,
          swaps_remaining: swapsRemaining,
          cooldown_days: cooldownDays,
        },
        409,
      );
    } else {
      devices.push({
        device_hash: deviceHash,
        device_name: deviceName,
        activated_at: nowIso,
      });
    }

    const claims: LicenseClaims = {
      sub: row.email,
      tier: "pro",
      plan,
      issued_at: nowIso,
      expires_at: row.expires_at,
      device_hash: deviceHash,
      device_name: deviceName,
    };

    // Sign Ed25519 token in memory BEFORE committing so a signing error never mutates D1.
    const token = await signLicenseToken(env.ED25519_PRIVATE_KEY, claims);

    const updateResult = await env.LICENSES_DB.prepare(
      `UPDATE licenses
       SET devices_json = ?, swaps_json = ?, version = version + 1, updated_at = ?
       WHERE key = ? AND version = ?`,
    )
      .bind(JSON.stringify(devices), JSON.stringify(swaps), nowIso, key, row.version)
      .run();

    // Only release the signed token if our CAS update won atomically.
    if ((updateResult.meta?.changes ?? 0) === 1) {
      return jsonResponse({
        status: "activated",
        token,
        claims,
        active_devices: await maskActiveDevicesForResponse(key, devices),
        max_devices: maxDevices,
      });
    }
    // Lost parallel race: discard `token` and retry from a fresh D1 read.
  }

  return jsonResponse(
    { error: "CONFLICT_RETRY", message: "Concurrent license update detected. Please retry." },
    409,
  );
}

async function handleDeactivate(request: Request, env: Env): Promise<Response> {
  // === Pre-DB Gatekeeper (0 D1 queries on invalid/junk traffic) ===
  const bodyResult = await readJsonObjectBounded(request);
  if (!bodyResult.ok) return bodyResult.response;
  const rawBody = bodyResult.data;

  if (typeof rawBody.key !== "string" || typeof rawBody.device_hash !== "string") {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const key = normalizeLicenseKey(rawBody.key);
  if (!key || !isValidLicenseKey(key)) {
    return jsonResponse(
      { error: "INVALID_KEY_FORMAT", message: "License key must match NORY-XXXX-XXXX-XXXX." },
      400,
    );
  }

  if (!isValidDeviceHash(rawBody.device_hash)) {
    return jsonResponse(
      { error: "INVALID_DEVICE", message: "device_hash must be a 64-character hex SHA-256 string." },
      400,
    );
  }
  const deviceHash = rawBody.device_hash.toLowerCase();

  // === Optimistic Locking (CAS) Loop against D1 ===
  for (let attempt = 0; attempt < MAX_CAS_ATTEMPTS; attempt++) {
    const row = await fetchLicenseRow(env.LICENSES_DB, key);
    if (!row) {
      return jsonResponse({ error: "INVALID_KEY", message: "License key not found." }, 404);
    }
    if (row.revoked !== 0) {
      return jsonResponse({ error: "REVOKED", message: "This license key has been revoked." }, 403);
    }

    const nowMs = Date.now();
    if (isRecordExpired(row.expires_at, nowMs)) {
      return jsonResponse({ error: "EXPIRED", message: "This license key has expired." }, 403);
    }

    const maxDevices = row.max_devices || DEFAULT_MAX_DEVICES;
    const devices = parseDevicesJson(row.devices_json);
    const swaps = parseActiveSwapsJson(row.swaps_json, nowMs);

    const idx = devices.findIndex((d) => d.device_hash.toLowerCase() === deviceHash);
    if (idx < 0) {
      return jsonResponse({
        status: "deactivated",
        active_devices: await maskActiveDevicesForResponse(key, devices),
        max_devices: maxDevices,
        swaps_remaining: Math.max(0, MAX_SWAPS_PER_WINDOW - swaps.length),
      });
    }

    // Enforce the same rolling 30-day swap quota on deactivation to prevent infinite slot cycling.
    if (swaps.length >= MAX_SWAPS_PER_WINDOW) {
      const retryDays = computeRetryAfterDays(swaps, nowMs);
      return jsonResponse(
        {
          error: "SWAP_COOLDOWN",
          retry_after_days: retryDays,
          message: `Monthly device swap limit reached (${MAX_SWAPS_PER_WINDOW}/30d). Try again in ${retryDays} day(s).`,
        },
        429,
      );
    }

    devices.splice(idx, 1);
    swaps.push(nowMs);
    const nowIso = new Date(nowMs).toISOString();

    const updateResult = await env.LICENSES_DB.prepare(
      `UPDATE licenses
       SET devices_json = ?, swaps_json = ?, version = version + 1, updated_at = ?
       WHERE key = ? AND version = ?`,
    )
      .bind(JSON.stringify(devices), JSON.stringify(swaps), nowIso, key, row.version)
      .run();

    if ((updateResult.meta?.changes ?? 0) === 1) {
      return jsonResponse({
        status: "deactivated",
        active_devices: await maskActiveDevicesForResponse(key, devices),
        max_devices: maxDevices,
        swaps_remaining: Math.max(0, MAX_SWAPS_PER_WINDOW - swaps.length),
      });
    }
  }

  return jsonResponse(
    { error: "CONFLICT_RETRY", message: "Concurrent license update detected. Please retry." },
    409,
  );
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

  const bodyResult = await readJsonObjectBounded(request);
  if (!bodyResult.ok) return bodyResult.response;
  const rawBody = bodyResult.data;

  if (
    (rawBody.sub !== undefined && typeof rawBody.sub !== "string") ||
    (rawBody.email !== undefined && typeof rawBody.email !== "string") ||
    (rawBody.plan !== undefined && typeof rawBody.plan !== "string") ||
    (rawBody.expires_at !== undefined &&
      rawBody.expires_at !== null &&
      typeof rawBody.expires_at !== "string") ||
    (rawBody.key !== undefined && typeof rawBody.key !== "string") ||
    (rawBody.overwrite !== undefined && typeof rawBody.overwrite !== "boolean")
  ) {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const sub = ((rawBody.sub as string | undefined) ?? (rawBody.email as string | undefined) ?? "").trim();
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

  let key: string;
  if (rawBody.key !== undefined) {
    key = normalizeLicenseKey(rawBody.key);
    if (!isValidLicenseKey(key)) {
      return jsonResponse(
        { error: "INVALID_KEY_FORMAT", message: "License key must match NORY-XXXX-XXXX-XXXX." },
        400,
      );
    }
  } else {
    key = generateLicenseKey();
  }

  const overwrite = rawBody.overwrite === true;
  const expiresAtIso = expiresAtRaw ? new Date(Date.parse(expiresAtRaw)).toISOString() : null;
  const nowIso = new Date().toISOString();

  if (!overwrite) {
    const insertResult = await env.LICENSES_DB.prepare(
      `INSERT OR IGNORE INTO licenses
       (key, email, plan, max_devices, expires_at, revoked, devices_json, swaps_json, version, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, 0, '[]', '[]', 0, ?, ?)`,
    )
      .bind(key, sub, plan, maxDevices, expiresAtIso, nowIso, nowIso)
      .run();

    if ((insertResult.meta?.changes ?? 0) === 0) {
      return jsonResponse(
        { error: "KEY_ALREADY_EXISTS", message: "License key already exists." },
        409,
      );
    }
  } else {
    await env.LICENSES_DB.prepare(
      `INSERT INTO licenses
       (key, email, plan, max_devices, expires_at, revoked, devices_json, swaps_json, version, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, 0, '[]', '[]', 0, ?, ?)
       ON CONFLICT(key) DO UPDATE SET
         email = excluded.email,
         plan = excluded.plan,
         max_devices = excluded.max_devices,
         expires_at = excluded.expires_at,
         revoked = 0,
         devices_json = '[]',
         swaps_json = '[]',
         version = licenses.version + 1,
         updated_at = excluded.updated_at`,
    )
      .bind(key, sub, plan, maxDevices, expiresAtIso, nowIso, nowIso)
      .run();
  }

  return jsonResponse(
    {
      key,
      sub,
      plan,
      expires_at: expiresAtIso,
      max_devices: maxDevices,
      created_at: nowIso,
    },
    201,
  );
}

async function handleAdminRevoke(request: Request, env: Env): Promise<Response> {
  if (!(await isAdminAuthorized(request, env))) {
    return jsonResponse({ error: "UNAUTHORIZED", message: "Invalid admin token." }, 401);
  }

  const bodyResult = await readJsonObjectBounded(request);
  if (!bodyResult.ok) return bodyResult.response;
  const rawBody = bodyResult.data;

  if (
    typeof rawBody.key !== "string" ||
    (rawBody.revoked !== undefined && typeof rawBody.revoked !== "boolean")
  ) {
    return jsonResponse({ error: "INVALID_FIELD_TYPE", message: "Invalid request field types." }, 400);
  }

  const key = normalizeLicenseKey(rawBody.key);
  if (!key || !isValidLicenseKey(key)) {
    return jsonResponse(
      { error: "INVALID_KEY_FORMAT", message: "License key must match NORY-XXXX-XXXX-XXXX." },
      400,
    );
  }

  const existing = await env.LICENSES_DB.prepare(`SELECT email FROM licenses WHERE key = ?`)
    .bind(key)
    .first<{ email: string }>();

  if (!existing) {
    return jsonResponse({ error: "INVALID_KEY", message: "License key not found." }, 404);
  }

  const revoked = rawBody.revoked !== false;
  const nowIso = new Date().toISOString();

  await env.LICENSES_DB.prepare(
    `UPDATE licenses SET revoked = ?, version = version + 1, updated_at = ? WHERE key = ?`,
  )
    .bind(revoked ? 1 : 0, nowIso, key)
    .run();

  return jsonResponse({
    key,
    sub: existing.email,
    revoked,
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
