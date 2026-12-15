#!/usr/bin/env bash
# Builds the Rust core (libomniboard.so) for all four Android phone types into
# app/src/main/jniLibs. Used by both the Build and the Device test workflows.
#
# Rust's standard library carries a backtrace printer (DWARF reader, symbol
# demangler, zlib inflater) that a keyboard on a phone never uses, yet it is
# about a third of the library. A pinned nightly Rust can rebuild the standard
# library without it. If that fails for any reason, the normal stable build is
# used, so a release never depends on nightly working.
set -euo pipefail
cd "$(dirname "$0")/../rust"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}"

NIGHTLY="nightly-2026-12-10"
OUT="../app/src/main/jniLibs"
ABIS="arm64-v8a armeabi-v7a x86_64 x86"
TARGETS=""
for abi in $ABIS; do TARGETS="$TARGETS -t $abi"; done

slim() {
  rustup toolchain install "$NIGHTLY" --profile minimal --component rust-src &&
    cargo +"$NIGHTLY" ndk $TARGETS -P 26 -o "$OUT" build --release -p omniboard-android \
      -Z build-std=std,panic_unwind \
      -Z build-std-features=panic-unwind,optimize_for_size
}

if [ "${SLIM_STD:-1}" = "1" ] && slim; then
  echo "Built with the slim standard library ($NIGHTLY)."
else
  echo "::warning::Slim build not used; building with stable Rust."
  rm -rf "$OUT"
  cargo ndk $TARGETS -P 26 -o "$OUT" build --release -p omniboard-android
fi

for abi in $ABIS; do
  test -s "$OUT/$abi/libomniboard.so"
done
ls -la "$OUT"/*
