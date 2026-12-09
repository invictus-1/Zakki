#!/bin/sh
# Builds dist/Zakki-Setup.exe. Run in Git Bash from the repo's folder. The updater only takes it with a
# signature (dist/Zakki-Setup.exe.sig) from the locked key whose open half is assets/update.pub.
set -e
s=$(printf '\037')
# No folder names of the maker's PC in the exe.
export CARGO_ENCODED_RUSTFLAGS="-Ctarget-feature=+crt-static$s--remap-path-prefix=$(cygpath -w ~/.cargo)=cargo$s--remap-path-prefix=$(cygpath -w ~/.rustup)=rustup$s--remap-path-prefix=$(cygpath -w .)=zakki"
cargo build --release
mkdir -p dist
cp target/release/zakki.exe dist/Zakki-Setup.exe
# The old signature doesn't fit any more.
[ ! -f dist/Zakki-Setup.exe.sig ] || mv dist/Zakki-Setup.exe.sig dist/old.sig
sha256sum dist/Zakki-Setup.exe
echo "Now sign dist/Zakki-Setup.exe with Zakki's key."
