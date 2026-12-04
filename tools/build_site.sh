#!/usr/bin/env bash
# Builds the site into site/: the page of web/ at the root and the editor module in site/pkg/ (cargo release build for wasm32,
# wasm-bindgen --target web, wasm-opt -O3 with the flags mzLab uses for its modules, then the size gate tools/wasm_cap.sh). The module
# holds no path of the build machine, so two machines give the same bytes for the same commit; its SHA-256 is printed.
# Also writes target/pkg-node (wasm-bindgen --target nodejs of the same build) for the parity test tests/parity.mjs.
# Every file the page asks for carries the version of the build in its address (tools/site_version.sh).
# The site that is tested (ci.yml) is the site that is published (pages.yml): both run this script.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd); cd "$root"
tools/install_tools.sh
PATH="$root/tools/.bin:$PATH"
# The module carries no path of the machine that built it: the file names in the panic messages of the dependencies would otherwise
# hold the home of whoever ran this script, so the same commit gave different bytes on two machines and the published module could
# not be compared with a local build. The two prefixes are mapped to fixed names (with --target the flags reach only the wasm crates,
# never the build scripts of the host); the check after wasm-opt fails when a path is left.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$root=/src" \
  cargo build --release --locked --target wasm32-unknown-unknown -p mzdraw-wasm
raw=target/wasm32-unknown-unknown/release/mzdraw_wasm.wasm
rm -rf site target/pkg-node && mkdir -p site/pkg
cp -r web/. site/
wasm-bindgen --target web --no-typescript --out-dir site/pkg "$raw"
wasm-bindgen --target nodejs --no-typescript --out-dir target/pkg-node "$raw"
# Never the relaxed SIMD proposal or --traps-never-happen: the results must be the same bytes everywhere.
wasm-opt -O3 --low-memory-unused --reorder-functions --strip-producers -o site/pkg/mzdraw_wasm_bg.wasm site/pkg/mzdraw_wasm_bg.wasm
touch site/.nojekyll
tools/site_version.sh site       # after the last file of the site is there: the version is a digest of them all
# (the second line: a cargo home reached through a link is written under another name than the one mapped; whatever stands before
# the two folders cargo keeps its sources in must be the mapped name)
if grep -a -q -F -e "$cargo_home" -e "$root" site/pkg/*.wasm; then echo "build_site: the module holds a path of this machine ($cargo_home or $root)" >&2; exit 1; fi
left=$(grep -a -o -E '[A-Za-z0-9_.:/\\-]*/(registry/src|git/checkouts)/' site/pkg/*.wasm | sort -u | grep -v -x -E '/cargo/(registry/src|git/checkouts)/' || true)
[ -z "$left" ] || { echo "build_site: the module holds a cargo path that is not mapped: $left" >&2; exit 1; }
echo "module sha256: $(sha256sum site/pkg/*.wasm | cut -d' ' -f1)"
tools/wasm_cap.sh site/pkg/mzdraw_wasm_bg.wasm
