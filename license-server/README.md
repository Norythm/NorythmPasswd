# NorythmPasswd License Activation Server (Cloudflare Worker + D1)

Minimal, zero-bloat Cloudflare Worker using native Web Crypto `Ed25519` + strongly-consistent **Cloudflare D1 (SQLite)** (`LICENSES_DB`) with optimistic-locking compare-and-swap (CAS) and strict pre-DB validation (3 devices per key, 3 rolling 30-day swaps). After activation, NorythmPasswd verifies tokens 100% offline with zero phone-home.

## Security & Quota Hardening
- **Zero-DB-cost pre-validation:** `/v1/activate` and `/v1/deactivate` enforce `application/json`, `<= 4096` byte body cap, `^NORY-[A-Z0-9]{4}-[A-Z0-9]{4}-[A-Z0-9]{4}$` key format, 64-hex `device_hash`, `device_name <= 128` chars, and `replace_device_id` format before touching D1. Junk requests return `400` with **0 D1 queries**.
- **Atomic CAS concurrency control:** Device updates sign in memory first and commit via `UPDATE licenses SET ..., version = version + 1 WHERE key = ? AND version = ?`. Signed tokens are returned only when `meta.changes === 1`, preventing parallel double-spend attacks.

## Deploy with Cloudflare D1

### 1. Generate Ed25519 Keypair (Local — Never Commit Private Key)
Run once with Node 20+:
```bash
node license-server/scripts/keygen.mjs
```
Paste the printed `PUBLIC_KEY_BYTES` array into `02-APP-CODE/core/src/crypto.rs`.

### 2. Provision D1 Database, Apply Migration & Set Secrets
```bash
cd 02-APP-CODE/license-server
npm install

# 1) Create the D1 database
npx wrangler d1 create norythmpasswd-licenses
# Copy the printed `database_id` into wrangler.toml -> [[d1_databases]]

# 2) Apply the schema migration to remote D1
npx wrangler d1 migrations apply norythmpasswd-licenses --remote

# Configure Worker secrets (if not already set)
npx wrangler secret put ED25519_PRIVATE_KEY
npx wrangler secret put ADMIN_SECRET

# 3) Deploy the Worker
npx wrangler deploy
```

### 3. Issue or Revoke a License Key
Issue a `NORY-XXXX-XXXX-XXXX` Lifetime key (or call from a Lemon Squeezy / Polar webhook):
```bash
curl -X POST https://norythmpasswd-license.hazemalgaml.workers.dev/v1/admin/issue \
  -H "Authorization: Bearer $ADMIN_SECRET" \
  -H "Content-Type: application/json" \
  -d '{"sub":"customer@example.com","plan":"lifetime","max_devices":3}'
```

Revoke a license key (blocks further activations/deactivations):
```bash
curl -X POST https://norythmpasswd-license.hazemalgaml.workers.dev/v1/admin/revoke \
  -H "Authorization: Bearer $ADMIN_SECRET" \
  -H "Content-Type: application/json" \
  -d '{"key":"NORY-XXXX-XXXX-XXXX"}'
```

## Free Cloudflare WAF Rate-Limiting (Recommended with Custom Domain)
Once a custom domain (e.g. `license.yourdomain.com`) is bound to the Worker via a Cloudflare zone, add a **free WAF Rate Limiting Rule** in Cloudflare Dashboard → **Security → WAF → Rate limiting rules**:

1. **Rule name:** `License Activation Rate Limit`
2. **If incoming requests match:**
   - Field: `URI Path` | Operator: `is in` | Values: `/v1/activate`, `/v1/deactivate`
   - *And* Field: `Request Method` | Operator: `equals` | Value: `POST`
3. **With the same characteristics:** `IP`
4. **When rate exceeds:** `10` requests per `10 seconds`
5. **Then take action:** `Block` (Duration: `10 seconds` on Free plan)

Optionally add a second WAF Custom Rule (or Cloudflare Access policy) restricting `/v1/admin/*` to your admin IP or webhook provider IPs.

## Verification & Local Testing
Run typecheck and the automated D1 CAS + pre-DB gatekeeper test suite:
```bash
cd 02-APP-CODE/license-server
npm run typecheck
npm test
```

For local end-to-end testing with the desktop app (debug builds only; release builds enforce HTTPS):
```bash
npx wrangler d1 migrations apply norythmpasswd-licenses --local
npm run dev
# In another shell:
NP_LICENSE_API=http://127.0.0.1:8787 ./target/debug/norythmpasswd-gui
```
