#!/usr/bin/env bash
# Builds target/flm-sounds.zip, a `content/` folder that desktop users unzip next to flm-native, and
# splits it into tracked sounds/flm-sounds.zip.* parts for release CI, its version in sounds/release.txt. With
# --web, also rebuilds the web zip with the sounds inside (needs trunk, wasm-opt and unzip).
#
#   tools/release-content.sh <version> [--web]
#
# The raw sources are read from $FLM_SOURCES, default ../content-sources beside the repository.
set -euo pipefail
v=${1:?usage: tools/release-content.sh <version> [--web]}
root=$(git rev-parse --show-toplevel)
sources=${FLM_SOURCES:-$root/../content-sources}
[ -d "$sources" ] || { echo "no sources at $sources (set FLM_SOURCES)" >&2; exit 1; }
cd "$root/tools/content-build"
cargo run --release -q -- build --content ../../content --sources "$sources" --out ../../content-out --release "$v"
cargo run --release -q -- verify --out ../../content-out
cd "$root"
pkg=target/release-content
rm -rf "$pkg" && mkdir -p "$pkg" && cp -R content-out "$pkg/content"
rm -f target/flm-sounds.zip
(cd "$pkg" && zip -qr0 ../flm-sounds.zip content)
split -b 90000000 -d -a 3 target/flm-sounds.zip "$pkg/flm-sounds.zip."
mkdir -p sounds
rm -f sounds/flm-sounds.zip.[0-9][0-9][0-9]
mv "$pkg"/flm-sounds.zip.[0-9][0-9][0-9] sounds/
# The release the app is built with: it warns when the installed library is older.
echo "$v" > sounds/release.txt
# Its size in MB as the apps install it (no web packs): Android's download question says it (#190).
find content-out -type f ! -name '*.gz' -exec cat {} + | wc -c | awk '{ printf "%d\n", ($1 + 999999) / 1000000 }' > sounds/size.txt
rm -rf "$pkg"
files=(target/flm-sounds.zip)
if [ "${2:-}" = --web ]; then
    tools/web-dist.sh --zip
    files+=("${CARGO_TARGET_DIR:-target}/flm-web-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1).zip")
fi
ls -lh "${files[@]}"
echo "Commit sounds/ (the parts, release.txt and size.txt) with the content changes; tagged releases include them in the full downloads."
