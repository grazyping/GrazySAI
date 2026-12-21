#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export ANDROID_HOME=${ANDROID_HOME:-$HOME/.local/android-sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
grep -Fq "versionName = \"$v\"" android/app/build.gradle.kts || { echo "Android version mismatch"; exit 1; }
jni=android/app/src/main/jniLibs/arm64-v8a
mkdir -p "$jni" target
# Isolate Android-only path patches from desktop builds and the registry lock.
tmp=$(mktemp -d "$PWD/target/android-build.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
ln -s "$PWD"/{crates,vendor,assets,docs,plugins} "$tmp/"
cp Cargo.toml Cargo.lock "$tmp/"
python3 - "$tmp" <<'PYTHON'
from pathlib import Path
import re, sys
base = Path(sys.argv[1])
manifest = (base / "Cargo.toml").read_text()
lock = (base / "Cargo.lock").read_text()
for name in ("android-activity", "egui-winit"):
    manifest = manifest.replace("[patch.crates-io]", f'[patch.crates-io]\n{name} = {{ path = "vendor/{name}" }}', 1)
    # Local copies have identical versions and dependencies. Keep --locked
    # so Cargo refuses any other change to the resolution.
    pattern = rf'(?m)(^name = "{name}"\nversion = "[^"]+"\n)source = "registry[^"]+"\nchecksum = "[^"]+"\n'
    lock, count = re.subn(pattern, r'\1', lock)
    if count != 1:
        raise SystemExit(f"Unexpected Cargo.lock entry for {name}")
(base / "Cargo.toml").write_text(manifest)
(base / "Cargo.lock").write_text(lock)
PYTHON
(cd "$tmp" && CARGO_TARGET_DIR="$OLDPWD/target" cargo ndk -t arm64-v8a build --locked --release -p paint-app --lib)
cp target/aarch64-linux-android/release/libgrazysai.so "$jni/"
cp "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" "$jni/"
(cd android && ./gradlew :app:assembleRelease)
python3 tools/package-docs.py "$tmp/Documentation"
python3 tools/check-packages.py "$tmp/Documentation" android/app/build/outputs/apk/release
out=${RELEASE_DIR:-dist/release}
mkdir -p "$out"
apk="GrazySAI-$v-android-arm64-release-unsigned.apk"
cp android/app/build/outputs/apk/release/app-release-unsigned.apk "$out/$apk"
(cd "$out" && sha256sum "$apk" > "$apk.sha256")
echo "$out/$apk"
RELEASE_DIR="$out" tools/sign-release-apk.sh "$v"
