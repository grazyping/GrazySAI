#!/bin/bash
# tools/freebsd/mkpkg.sh VERSION — пакет FreeBSD (`pkg add grazysai-VERSION.pkg`) из
# dist/freebsd/GrazySAI. Пакет собирает сам `pkg create` в виртуальной машине FreeBSD
# (~/.local/share/vms/freebsd: run.sh, ssh.sh): контрольные суммы pkg на Linux не повторить.
# Если машина не запущена — запускается и после сборки выключается. Итог: dist/freebsd/grazysai-VERSION.pkg.
set -eo pipefail
V=${1:?version}
[[ $V =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 2
cd "$(dirname "$0")/../.."
VM=${FREEBSD_VM:-$HOME/.local/share/vms/freebsd}
SSH="$VM/ssh.sh"
test -s dist/freebsd/GrazySAI
test -x "$SSH"
started=
helpdir=$(mktemp -d "$PWD/dist/freebsd/.pkg.XXXXXXXX")
cleanup() {
  if [[ -n $started ]] && kill -0 "$started" 2>/dev/null; then
    "$SSH" 'echo | su -m root -c "shutdown -p now"' >/dev/null 2>&1 || true
  fi
  python3 -c "import shutil,sys; shutil.rmtree(sys.argv[1])" "$helpdir"
}
trap cleanup EXIT
if ! "$SSH" true 2>/dev/null; then
  (cd "$VM" && exec env -u WAYLAND_DISPLAY -u DISPLAY setsid -w ./run.sh >qemu.log 2>&1) &
  started=$!
  for i in $(seq 1 90); do
    kill -0 "$started" 2>/dev/null || { echo "VM failed to start: $VM/qemu.log" >&2; exit 1; }
    if "$SSH" true 2>/dev/null; then break; fi
    sleep 10
  done
fi
# версии зависимостей — какие сейчас в репозитории FreeBSD
# Text layers use fc-list and require at least one available font on a fresh system.
required=(mesa-libs mesa-dri libX11 libXcursor libXi libXrandr libxkbcommon fontconfig dejavu)
deps=$("$SSH" "pkg rquery '%n %o %v' ${required[*]}")
for dep in "${required[@]}"; do
  grep -q "^$dep [^ ]*/[^ ]* [^ ]" <<<"$deps" || { echo "Missing FreeBSD dependency metadata: $dep" >&2; exit 1; }
done
dep_ucl=$(echo "$deps" | awk 'NF==3 && !seen[$1]++{printf "  %s: {origin: %s, version: \"%s\"}\n", $1, $2, $3}')
python3 tools/package-docs.py "$helpdir/Documentation"
cat > "$helpdir/m.ucl" <<UCL
name: grazysai
origin: graphics/grazysai
version: "$V"
comment: "Painting program in the style of PaintTool SAI 2"
maintainer: "grazyping@users.noreply.github.com"
www: "https://github.com/grazyping/GrazySAI"
prefix: /usr/local
licenselogic: single
licenses: [MIT]
categories: [graphics]
desc: <<EOD
GrazySAI is a painting program modelled on PaintTool SAI 2: SAI-like brushes,
.sai2 files, linework layers, 3D layer, brush library. Pen pressure and tilt
come through XInput 2.
EOD
deps: {
$dep_ucl
}
files: {
  /usr/local/bin/GrazySAI: {uname: root, gname: wheel, perm: 0755}
  /usr/local/share/applications/grazysai.desktop: {uname: root, gname: wheel, perm: 0644}
$(cd "$helpdir" && find Documentation -type f | sort | sed 's|.*|  /usr/local/share/doc/grazysai/&: {uname: root, gname: wheel, perm: 0644}|')
  /usr/local/share/doc/grazysai/LICENSE: {uname: root, gname: wheel, perm: 0644}
}
UCL
# ssh.sh owns the connection details. Stream one tar in and one package out.
install -Dm755 dist/freebsd/GrazySAI "$helpdir/st/usr/local/bin/GrazySAI"
install -Dm644 tools/freebsd/grazysai.desktop "$helpdir/st/usr/local/share/applications/grazysai.desktop"
install -Dm644 LICENSE "$helpdir/st/usr/local/share/doc/grazysai/LICENSE"
mv "$helpdir/Documentation" "$helpdir/st/usr/local/share/doc/grazysai/"
package="grazysai-$V.pkg"
remote=$(cat <<'REMOTE'
set -e
work=$(mktemp -d /tmp/grazysai.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
tar -xf -
mkdir out
pkg create -M m.ucl -r st -o out >&2
cat "out/$package"
REMOTE
)
tar -C "$helpdir" -cf - m.ucl st | "$SSH" "package=$package; $remote" > "$helpdir/$package"
test -s "$helpdir/$package"
mv "$helpdir/$package" dist/freebsd/
ls -la "dist/freebsd/$package"
