#!/usr/bin/env sh
# Construit les paquets DeepScan sur Linux (deb, AppImage) ou macOS (app, dmg).
# À exécuter sur le système visé : Tauri ne compile pas pour un autre système.
#
# Linux (Debian/Ubuntu) :
#   sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev \
#     libssl-dev libayatana-appindicator3-dev librsvg2-dev
# macOS : xcode-select --install
# Les deux : Rust (https://rustup.rs) et Node.js 20 ou plus récent.
set -eu
cd "$(dirname "$0")/.."

for tool in cargo node npm; do
  command -v "$tool" >/dev/null 2>&1 || { echo "Prérequis manquant : $tool" >&2; exit 1; }
done
triple=$(rustc -vV | sed -n 's/^host: //p')

npm ci --no-fund --no-audit
npm run ui:build
cargo test --workspace --locked
cargo build --release --locked -p deepscan-cli
mkdir -p src-tauri/binaries
cp target/release/deepscan-cli "src-tauri/binaries/deepscan-cli-$triple"

case "$(uname -s)" in
  Linux) bundles=deb,appimage ;;
  Darwin) bundles=app,dmg ;;
  *) echo "Système non pris en charge ; sous Windows, utiliser build-installer.ps1" >&2; exit 1 ;;
esac
npm run tauri -- build --bundles "$bundles" --config src-tauri/tauri.installer.conf.json
echo "Paquets : target/release/bundle/"
