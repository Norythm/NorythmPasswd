# NorythmPasswd License Activation Server (Cloudflare Worker)

Minimal, zero-bloat Cloudflare Worker using native Web Crypto `Ed25519` + Cloudflare KV (`LICENSES_KV`) for one-time device-bound Pro activation (3 devices per key, 3 rolling 30-day swaps). After activation, NorythmPasswd verifies tokens 100% offline with zero phone-home.

## 3-Step Deploy

### 1. Generate Ed25519 Keypair (Local — Never Commit Private Key)
Run once with Node 20+:
```bash
node license-server/scripts/keygen.mjs
```
Paste the printed `PUBLIC_KEY_BYTES` array into `02-APP-CODE/core/src/crypto.rs`.

### 2. Provision KV Namespace & Secrets
```bash
cd 02-APP-CODE/license-server
npm install
npx wrangler kv namespace create LICENSES_KV
# Copy the printed `id` into wrangler.toml -> [[kv_namespaces]]

npx wrangler secret put ED25519_PRIVATE_KEY
npx wrangler secret put ADMIN_SECRET
```

### 3. Deploy & Issue a License Key
```bash
npx wrangler deploy
```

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

## Local Testing Override
In debug builds, run `npm run dev` (starts on `http://127.0.0.1:8787`) and launch the app with:
```bash
NP_LICENSE_API=http://127.0.0.1:8787 ./target/debug/norythmpasswd-gui
```
(Release builds strictly enforce HTTPS endpoints.)
