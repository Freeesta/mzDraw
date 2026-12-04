#!/usr/bin/env bash
# Writes the version of the build into every address the page asks for: tools/site_version.sh <site dir>.
# GitHub Pages serves every file with max-age=600 and the files had fixed names, so for ten minutes after a deploy a browser could
# pair the new page with scripts or a module it had kept (a reload asks again for the page, not for what the page loads): the editor
# then failed to load, or ran old code. The version is one digest of all the files of the built site, so it changes when any file
# does and is the same everywhere in one build; an address with a new version is not in any cache.
# What is rewritten, and nothing else: in index.html the `src` and `href` of local scripts and stylesheets; in the scripts the
# `from "./x.js"` of a static import and the `import("./x.js")` of a dynamic one (a quoted or a template address); in the glue of
# wasm-bindgen the `new URL('<module>.wasm', import.meta.url)`. One module must have one address in the whole page (two addresses
# would be two copies of it), which a single version for all gives. The script fails when a local address is left without the
# version. No name of a file is written here: the files are found. Tested by tests/site_version.mjs (what a browser really asks for).
set -euo pipefail
site=${1:?site_version: <site dir>}; [ -f "$site/index.html" ] || { echo "site_version: no index.html in $site" >&2; exit 2; }
cd "$site"
if grep -R -q -E '\?v=[0-9a-f]{16}' --include='*.html' --include='*.js' .; then echo "site_version: this site is already versioned" >&2; exit 2; fi
v=$(find . -type f | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -c1-16)
sed -i -E "s#(src|href)=\"([^\":?\#]+\.(js|css))\"#\1=\"\2?v=$v\"#g" index.html
find . -type f -name '*.js' -print0 | xargs -0 sed -i -E \
  -e "s#(from[[:space:]]*)([\"'])(\./[^\"'?]+\.js)\2#\1\2\3?v=$v\2#g" \
  -e "s#(import\()([\"'\`])(\./[^\"'\`?]+\.js)\2\)#\1\2\3?v=$v\2)#g" \
  -e "s#(new URL\()([\"'])([^\"'?]+\.wasm)\2(, *import\.meta\.url\))#\1\2\3?v=$v\2\4#g"
# nothing local is left without the version (the same shapes, without it)
left=$( { grep -n -o -E '(src|href)="[^":?#]+\.(js|css)"' index.html || true
  grep -R -n -o -E "(from[[:space:]]*[\"']\./[^\"'?]+\.js[\"']|import\([\"'\`]\./[^\"'\`?]+\.js[\"'\`]\)|new URL\([\"'][^\"'?]+\.wasm[\"'], *import\.meta\.url\))" --include='*.js' . || true; } )
[ -z "$left" ] || { echo "site_version: addresses left without the version: $left" >&2; exit 1; }
n=$(grep -R -o -E "\?v=$v" --include='*.html' --include='*.js' . | wc -l)
[ "$n" -gt 0 ] || { echo "site_version: nothing was versioned" >&2; exit 1; }
echo "site version: $v ($n addresses)"
