#!/usr/bin/env bash
# Checks are local. Publication is explicit and only accepts a clean, committed main.
set -euo pipefail
mode=${1:---check}
case "$mode" in
    --check) [[ $# -le 1 ]] || exit 2;;
    --publish) notes=$(realpath "${2:?notes.md}"); shift 2;;
    *) echo "tools/ship.sh --check | --publish NOTES.md [ISSUE ...]" >&2; exit 2;;
esac
cd "$(dirname "$0")/.."
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
repo=grazyping/GrazySAI
head=$(git rev-parse HEAD)
if [[ $mode == --publish ]]; then
    [[ -n "$v" ]] || exit 1
    [[ $(git branch --show-current) == main && -z $(git status --porcelain) ]] || {
        echo "Сначала сохраните проверенные изменения в коммите на main" >&2; exit 1; }
    for issue in "$@"; do [[ $issue =~ ^[0-9]+$ ]] || exit 2; done
    [[ $(git remote get-url --push origin) =~ ^(git@github.com:|https://github.com/)grazyping/GrazySAI(\.git)?$ ]] || exit 1
    python3 tools/validate-notes.py "$v" "$notes"
    gh auth status
    if git rev-parse -q --verify "refs/tags/v$v" >/dev/null; then echo "Tag already exists"; exit 1; fi
fi
python3 tools/test-packages.py
cargo test --workspace --locked -- --test-threads=1
cargo clippy --workspace --locked --all-targets -- -D warnings
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
log="$work/release.log"
PAINT_SETTINGS="$work/settings.ini" cargo run --quiet --locked -p paint-app --bin GrazySAI -- --self-test
tools/release.sh "$v" | tee "$log"
[[ $mode == --publish ]] || exit 0
dir=$(tail -1 "$log")
(cd "$dir" && sha256sum -c SHA256SUMS)
[[ $(git rev-parse HEAD) == "$head" && -z $(git status --porcelain) ]] || exit 1
git push --atomic origin "$head:refs/heads/main" "$head:refs/tags/v$v"
git tag "v$v" "$head"
gh release create "v$v" --verify-tag -R "$repo" -t "GrazySAI $v" -F "$notes" "$dir"/*
for issue in "$@"; do gh issue close "$issue" -R "$repo" -c "Сделано в $v / Done in $v"; done
