#!/bin/sh
# Builds dist/Zakki-Setup.exe and signs it for the updater. Run in Git Bash from the repo's folder.
# The secret key is %USERPROFILE%\.zakki-release\update.key. Its open half is assets/update.pub.
set -e
s=$(printf '\037')
# No folder names of the maker's PC in the exe.
export CARGO_ENCODED_RUSTFLAGS="-Ctarget-feature=+crt-static$s--remap-path-prefix=$(cygpath -w ~/.cargo)=cargo$s--remap-path-prefix=$(cygpath -w ~/.rustup)=rustup$s--remap-path-prefix=$(cygpath -w .)=zakki"
cargo build --release
cargo build --target-dir target/sign
mkdir -p dist
cp target/release/zakki.exe dist/Zakki-Setup.exe
target/sign/debug/zakki.exe --sign dist/Zakki-Setup.exe
sha256sum dist/Zakki-Setup.exe
