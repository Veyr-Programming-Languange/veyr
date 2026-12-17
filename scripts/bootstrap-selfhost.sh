#!/bin/sh
# Bootstrap the publishable VEYR-only toolchain from source.
#
# Stage0 (Rust veyrc) and the system C compiler are needed only for this
# bootstrap. The resulting tree contains the VEYR-written compiler/CLI binary
# and its VEYR runtime source, with no Cargo, Rust, C compiler, or libc
# runtime dependency.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=${1:-"$root/dist"}
cd "$root"

cargo build --release --manifest-path compiler/Cargo.toml
veyrc="$root/target/release/veyrc"
work="$root/target/selfhost-bootstrap"
rm -rf "$work"
mkdir -p "$work"

"$veyrc" build selfhost/native_main.veyr -o "$work/veyr-native"
"$work/veyr-native" --runtime selfhost/runtime.veyr selfhost/asm_main.veyr > "$work/asm_main.s"
cc=${VEYR_CC:-cc}
"$cc" -nostdlib -static -no-pie "$work/asm_main.s" -o "$work/veyr-asm"
"$work/veyr-native" --runtime selfhost/runtime.veyr selfhost/veyr_cli.veyr > "$work/veyr_cli.s"
"$work/veyr-asm" "$work/veyr_cli.s" "$work/veyr"

mkdir -p "$out/bin" "$out/lib/veyr"
cp "$work/veyr" "$out/bin/veyr"
cp selfhost/runtime.veyr "$out/lib/veyr/runtime.veyr"
cp LICENSE "$out/LICENSE"
chmod 755 "$out/bin/veyr"
printf 'built %s/bin/veyr and %s/lib/veyr/runtime.veyr\n' "$out" "$out"
