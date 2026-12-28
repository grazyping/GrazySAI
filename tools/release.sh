#!/usr/bin/env bash
# Local only. Each run gets a fresh directory. No previous assets are uploaded.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && ${1:-$version} == "$version" ]] || {
    echo "Версия должна совпадать с Cargo.toml ($version)" >&2; exit 2; }
if git grep -IlE '(FUN|DAT|LAB)_14[0-9a-f]{5,}'; then exit 1; else [[ $? == 1 ]]; fi
if [[ ${WITH_APPIMAGE:-0} == 1 ]] && ! command -v unsquashfs >/dev/null; then
    echo "Для проверки AppImage нужен unsquashfs из squashfs-tools" >&2
    exit 2
fi
out=${RELEASE_DIR:-$root/dist/release}
mkdir -p "$out"
out=$(cd "$out" && pwd)
stage=$(mktemp -d "$out/.stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/files"
python3 tools/package-docs.py "$stage/Documentation"
export CARGO_TARGET_DIR="$root/target"
packages=(-p paint-app -p paint-studio -p paint-convert)
cargo build --locked --release "${packages[@]}"
python3 tools/check-linux-abi.py target/release/GrazySAI{,-Studio,-Convert}
cargo build --locked --release "${packages[@]}" --target x86_64-pc-windows-gnullvm
pack() {
    local platform=$1 name=GrazySAI-$version-$1-x86_64
    shift
    mkdir "$stage/$name"
    cp LICENSE "$@" "$stage/$name/"
    cp -R "$stage/Documentation" "$stage/$name/"
    if [[ $platform == linux || $platform == windows ]]; then
        python3 tools/package-krita.py "$stage/$name/GrazySAI-Krita.zip"
        cp plugins/krita/README.md "$stage/$name/GrazySAI-Krita.md"
    fi
    case "$platform" in
        windows*) python3 tools/mkzip.py "$stage/files/$name.zip" "$stage/$name";;
        *) tar -C "$stage" -czf "$stage/files/$name.tar.gz" "$name";;
    esac
}
pack linux target/release/GrazySAI{,-Studio,-Convert}
pack windows target/x86_64-pc-windows-gnullvm/release/GrazySAI{,-Studio,-Convert}.exe
if [[ ${NO_EXTRA:-1} != 1 ]]; then
    tools/build-freebsd.sh
    tools/build-win7.sh
    pack freebsd dist/freebsd/GrazySAI
    pack windows7 dist/win7/{GrazySAI.exe,gspathcch.dll}
    if [[ -x ${FREEBSD_VM:-$HOME/.local/share/vms/freebsd}/ssh.sh ]]; then
        tools/freebsd/mkpkg.sh "$version"
        cp "dist/freebsd/grazysai-$version.pkg" "$stage/files/"
    fi
fi
if [[ ${WITH_APPIMAGE:-0} == 1 ]]; then
    tools/build-appimage.sh "$version" "$stage"
    mv "$stage"/*.AppImage "$stage/files/"
fi
if [[ ${WITH_FLATPAK:-0} == 1 ]]; then
    bundle="$stage/files/GrazySAI-$version-x86_64.flatpak"
    python3 tools/package-flatpak.py "$stage/Documentation" "$bundle"
    test -s "$bundle"
fi
if [[ ${WITH_MACOS:-0} == 1 ]]; then
    tools/build-macos.sh
    cp target/GrazySAI-macos-universal.zip "$stage/files/GrazySAI-$version-macos-universal.zip"
fi
python3 tools/check-packages.py "$stage/Documentation" "$stage/files"
(cd "$stage/files" && sha256sum -- * > SHA256SUMS && sha256sum -c SHA256SUMS)
python3 tools/check-release-sums.py "$stage/files"
result="$out/$version-$(date +%Y%m%d-%H%M%S)-$$"
mv "$stage/files" "$result"
echo "$result"
