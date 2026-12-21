#!/usr/bin/env bash
# Build on a Mac, or package prebuilt Darwin binaries with MAC_PACKAGE_ONLY=1.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=11.0
target=${CARGO_TARGET_DIR:-"$PWD/target"}
mkdir -p "$target"
target=$(cd "$target" && pwd)
targets=(--target aarch64-apple-darwin --target x86_64-apple-darwin)
packages=(-p paint-app -p paint-core -p paint-3d -p paint-formats -p paint-brush -p paint-plugin)
if [[ $(uname) == Linux ]]; then
    if [[ ${MAC_SIGN_IDENTITY:--} != - ]]; then
        echo "MAC_SIGN_IDENTITY requires a Mac. Linux builds support only ad hoc signing." >&2
        exit 1
    fi
    source tools/macos-cross-env.sh
    for cmd in "$LIPO" "$RCODESIGN" clang clang++ ld64.lld llvm-ar python3 zip unzip shasum; do
        command -v "$cmd" >/dev/null || { echo "Missing tool: $cmd" >&2; exit 1; }
    done
    for arch in aarch64 x86_64; do
        rustup target list --installed | grep -Fxq "$arch-apple-darwin" || {
            echo "Missing rustup target $arch-apple-darwin" >&2; exit 1;
        }
    done
    export CARGO_NET_OFFLINE=true
    if [[ ${MAC_PACKAGE_ONLY:-0} != 1 ]]; then
        echo "Darwin — static Rust checks and linking tests for both CPUs"
        cargo clippy --locked --release "${packages[@]}" --all-targets "${targets[@]}" -- -D warnings
        cargo test --locked --release --no-run "${packages[@]}" "${targets[@]}"
    fi
elif [[ $(uname) == Darwin ]]; then
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
else
    echo "Unsupported build host" >&2
    exit 1
fi
if [[ ${MAC_PACKAGE_ONLY:-0} != 1 ]]; then
    cargo build --locked --release -p paint-app --bin GrazySAI "${targets[@]}"
fi
stage=$(mktemp -d "$target/mac.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/GrazySAI.app"
exe="$app/Contents/MacOS/GrazySAI"
mkdir -p "$app/Contents/"{MacOS,Resources}
python3 tools/package-docs.py "$app/Contents/Resources/Documentation"
cp LICENSE "$app/Contents/Resources/"
python3 - "$app/Contents" <<'PY'
import plistlib, re, struct, sys
from pathlib import Path
root = Path(sys.argv[1])
version = re.search(r'^version = "([\d.]+)"', Path("Cargo.toml").read_text(), re.M)[1]
info = dict(CFBundleName="GrazySAI", CFBundleExecutable="GrazySAI",
            CFBundleIdentifier="io.github.grazyping.GrazySAI", CFBundlePackageType="APPL",
            CFBundleVersion=version, CFBundleShortVersionString=version,
            CFBundleIconFile="GrazySAI.icns", NSHighResolutionCapable=True,
            LSMinimumSystemVersion="11.0", CFBundleInfoDictionaryVersion="6.0")
(root / "Info.plist").write_bytes(plistlib.dumps(info))
png = Path("assets/grazysai.png").read_bytes()
assert struct.unpack(">II", png[16:24]) == (256, 256)
(root / "Resources/GrazySAI.icns").write_bytes(
    struct.pack(">4sI4sI", b"icns", len(png)+16, b"ic08", len(png)+8) + png)
PY
lipo=${LIPO:-lipo}
"$lipo" -create "$target/aarch64-apple-darwin/release/GrazySAI" \
    "$target/x86_64-apple-darwin/release/GrazySAI" -output "$exe"
chmod 755 "$exe"
"$lipo" "$exe" -verify_arch arm64 x86_64
archive=GrazySAI-macos-universal.zip
if [[ $(uname) == Darwin ]]; then
    codesign --force --sign "${MAC_SIGN_IDENTITY:--}" "$app"
    codesign --verify --strict --verbose "$app"
    ditto -c -k --keepParent "$app" "$stage/$archive"
else
    "${RCODESIGN:-rcodesign}" sign "$app"
    (cd "$stage" && zip -qry "$archive" GrazySAI.app)
fi
python3 tools/macos-guide.py "$stage/START-HERE.html" "${MAC_SIGN_IDENTITY:--}"
(cd "$stage" && zip -q "$archive" START-HERE.html)
unzip -p "$stage/$archive" START-HERE.html | cmp - "$stage/START-HERE.html"
unzip -tq "$stage/$archive"
(cd "$stage" && shasum -a 256 "$archive" > "$archive.sha256")
if [[ $(uname) == Linux ]]; then
    python3 tools/check-macos.py "$stage/$archive" --sdk "$SDKROOT"
    python3 tools/test-macos-check.py "$stage/$archive" "$SDKROOT"
fi
mv "$stage/$archive" "$stage/$archive.sha256" "$target/"
echo "$target/$archive"
