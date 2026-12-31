#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNI_OUT="$ROOT_DIR/android/app/src/main/jniLibs"
KT_OUT="$ROOT_DIR/android/app/src/main/java"

ALL_ABIS=false
if [[ "${1:-}" == "--all-abis" ]]; then
  ALL_ABIS=true
fi

cd "$ROOT_DIR"

echo "==> Building masterpasswd-mobile host cdylib for UniFFI Kotlin bindgen..."
cargo build -p masterpasswd-mobile

mkdir -p "$KT_OUT"
echo "==> Generating UniFFI Kotlin bindings -> $KT_OUT"
cargo run -p masterpasswd-mobile --bin uniffi-bindgen -- \
  generate \
  --library "$ROOT_DIR/target/debug/libmasterpasswd_mobile.so" \
  --language kotlin \
  --out-dir "$KT_OUT"

mkdir -p "$JNI_OUT"
if $ALL_ABIS; then
  echo "==> Cross-compiling Android .so for arm64-v8a, armeabi-v7a, x86_64..."
  cargo ndk \
    -t arm64-v8a \
    -t armeabi-v7a \
    -t x86_64 \
    -o "$JNI_OUT" \
    build -p masterpasswd-mobile --release
else
  echo "==> Cross-compiling Android .so for arm64-v8a..."
  cargo ndk \
    -t arm64-v8a \
    -o "$JNI_OUT" \
    build -p masterpasswd-mobile --release
fi

echo "==> Done! Native libs in $JNI_OUT and Kotlin bindings in $KT_OUT"
