#!/bin/bash
# Builds libchibindroid.so for Android into <out>/<abi>/ (the :chibindroid module's jniLibs).
#   ANDROID_NDK_HOME=... rust/build.sh <out> [abi...]      abis: arm64-v8a (default), x86_64
# Needs Rust (rustup target add aarch64-linux-android x86_64-linux-android) and the NDK (r26 or later).
# Also builds chibi-cli for each ABI (target/<triple>/release/chibi-cli), for checks with adb.
set -euo pipefail
cd "$(dirname "$0")"
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to the NDK}"
OUT=$1; shift
[ $# -gt 0 ] || set -- arm64-v8a
HOST=$(ls "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt" | head -1)
TC=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/bin
API=26
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
LOCK=; [ -f Cargo.lock ] && LOCK=--locked
for ABI in "$@"; do
  case $ABI in
    arm64-v8a) T=aarch64-linux-android ;;
    x86_64) T=x86_64-linux-android ;;
    *) echo "unsupported ABI: $ABI" >&2; exit 1 ;;
  esac
  V=$(echo "$T" | tr a-z- A-Z_)
  export CARGO_TARGET_${V}_LINKER=$TC/$T$API-clang
  export CC_${T//-/_}=$TC/$T$API-clang AR_${T//-/_}=$TC/llvm-ar
  cargo build $LOCK --release --target "$T" --lib --bins
  mkdir -p "$OUT/$ABI"
  "$TC/llvm-strip" --strip-unneeded -o "$OUT/$ABI/libchibindroid.so" "$CARGO_TARGET_DIR/$T/release/libchibindroid.so"
  echo "$ABI: $(stat -c %s "$OUT/$ABI/libchibindroid.so") bytes"
done
