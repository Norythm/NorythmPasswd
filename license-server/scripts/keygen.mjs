#!/usr/bin/env node
/**
 * 1-command Ed25519 keypair generator for NorythmPasswd License Server & Rust Core.
 * Zero external dependencies — uses Node's built-in `node:crypto`.
 *
 * Usage:
 *   node license-server/scripts/keygen.mjs
 */
import crypto from "node:crypto";

const { privateKey, publicKey } = crypto.generateKeyPairSync("ed25519");
const privDer = privateKey.export({ format: "der", type: "pkcs8" });
const pubDer = publicKey.export({ format: "der", type: "spki" });

// RFC 8410: last 32 bytes of Ed25519 PKCS#8 DER are the raw 32-byte private seed;
// last 32 bytes of Ed25519 SPKI DER are the raw 32-byte public key.
const privSeed = privDer.subarray(privDer.length - 32);
const pubRaw = pubDer.subarray(pubDer.length - 32);

if (privSeed.length !== 32 || pubRaw.length !== 32) {
  throw new Error("Unexpected Ed25519 key length");
}

const privHex = privSeed.toString("hex");
const pubBytes = Array.from(pubRaw);
const pubHex = pubRaw.toString("hex");

const formattedRust = [
  "pub const PUBLIC_KEY_BYTES: [u8; 32] = [",
  `    ${pubBytes.slice(0, 8).join(", ")},`,
  `    ${pubBytes.slice(8, 16).join(", ")},`,
  `    ${pubBytes.slice(16, 24).join(", ")},`,
  `    ${pubBytes.slice(24, 32).join(", ")},`,
  "];",
].join("\n");

console.log("=== NorythmPasswd Ed25519 License Keypair ===\n");
console.log("1) Cloudflare Worker Secret (KEEP SECRET — never commit!):");
console.log(`   ED25519_PRIVATE_KEY=${privHex}\n`);
console.log("   Set in production with:");
console.log("   cd license-server && npx wrangler secret put ED25519_PRIVATE_KEY\n");
console.log("2) Rust Core Public Key (paste into core/src/crypto.rs for core/src/license.rs):");
console.log(formattedRust);
console.log(`\n   Public key hex: ${pubHex}`);
