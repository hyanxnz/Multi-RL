#!/bin/sh
# Testa e compila o motor, o ajudante e a sobreposição, e deixa tudo em pronto/.
# Precisa do Rust 1.100 e do Visual Studio Build Tools (MSVC). Rust em outra pasta: RUST_BIN=...
set -e
cd "$(dirname "$0")"
[ -z "$RUST_BIN" ] || PATH="$RUST_BIN:$PATH"
OBRA="$(cygpath -m "${TEMP:-/tmp}")/multi-rl-obra"
CASA="$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")"
AQUI="$(cygpath -w "$PWD")"
# Sem isto, os programas levariam o nome do usuário e as pastas de quem compilou.
export CARGO_TARGET_DIR="$OBRA" CARGO_ENCODED_RUSTFLAGS="$(printf '%s\037%s\037%s\037%s' \
  '-Ctarget-feature=+crt-static' "--remap-path-prefix=$CASA=cargo" "--remap-path-prefix=$AQUI=motor" \
  "--remap-path-prefix=$(cygpath -w "$OBRA")=obra")"
cargo test --release --locked --workspace --exclude medidor
cargo build --release --locked -p multi-rl-motor -p multi-rl-ajudante -p multi-rl-tela
mkdir -p pronto
cp "$OBRA/release/multi-rl-motor.exe" "$OBRA/release/multi-rl-ajudante.exe" "$OBRA/release/multi-rl-tela.exe" pronto/
