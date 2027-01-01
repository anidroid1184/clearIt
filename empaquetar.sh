#!/bin/sh
# Compila y deja en dist/ el paquete que usa instalar.sh.
set -eu
cd "$(dirname "$0")"
N="clearit-linux-$(uname -m)"
cargo build --release --locked
rm -rf "dist/$N"; mkdir -p "dist/$N"
cp target/release/clearit instalar.sh LICENSE recursos/clearit.desktop recursos/clearit.png recursos/clearit.svg "dist/$N/"
cp recursos/fuentes/OFL.txt "dist/$N/OFL-Inter.txt"
cd dist; tar -czf "$N.tar.gz" "$N"; sha256sum "$N.tar.gz" > "$N.tar.gz.sha256"; rm -rf "$N"; ls -l
