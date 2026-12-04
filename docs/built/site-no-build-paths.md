# site-no-build-paths: the published module holds no path of the machine that built it

Why: the wasm module carried the file names of the panic messages of its dependencies as absolute paths of the build machine (the
cargo home of whoever ran `tools/build_site.sh`, and the checkout of the mzLab crates under it). So the same commit gave different
bytes on two machines, the published module could not be compared with a local build of the same commit (found doing exactly that:
the page files were identical, the module was not, and the difference was the length of the home folder), and the module told the
layout of the machine that built it.

## What is built

- `tools/build_site.sh` builds the wasm crates with `--remap-path-prefix` for the cargo home (`/cargo`) and for the repository
  (`/src`). With `--target` the flags reach only the wasm crates, not the build scripts and macros of the host. A `RUSTFLAGS`
  already set is kept in front.
- After `wasm-opt` the script fails when the module still holds the cargo home or the repository path, and prints the SHA-256 of
  the module, so a local build and a CI log can be compared by eye.
- Checked: the same commit built in two folders with two cargo homes gives the same module, byte for byte. Before the change the
  check fails on the built module (the paths are there).

## Not built

- The paths of the standard library (`/rustc/<commit>/...`) stay: they are the same on every machine.
- Nothing published says which commit it was built from; a comparison still needs the commit of the deployment from GitHub.
