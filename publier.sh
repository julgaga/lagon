#!/bin/bash
# Compile, signe et publie une version : ./publier.sh 0.3.1 "Ce qui change"
# Ajoute --essai a la fin pour tout preparer dans dist/ sans rien publier.
set -euo pipefail
cd "$(dirname "$0")"
VERSION=${1:?version manquante}
NOTES=${2:?notes manquantes}
DEPOT=julgaga/lagon
CIBLE=x86_64-pc-windows-gnu
. ~/.local/opt/toolchain/env.sh
if [ ! -s src-tauri/discord-app-id.txt ]; then
  echo "Attention : src-tauri/discord-app-id.txt est vide, le statut Discord ne marchera pas."
  [ "${3:-}" = "--essai" ] || exit 1
fi

sed -i "0,/^version = .*/s//version = \"$VERSION\"/" src-tauri/Cargo.toml ui/Cargo.toml
sed -i "s/^  \"version\": .*/  \"version\": \"$VERSION\",/" src-tauri/tauri.conf.json

(cd ui && trunk build --release)
# Sans cette cle, les applis installees refuseraient la mise a jour.
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.config/lagon/update.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
(cd src-tauri && cargo tauri build --target $CIBLE --bundles nsis -- --features custom-protocol)

rm -rf dist && mkdir dist
SETUP=src-tauri/target/$CIBLE/release/bundle/nsis/Lagon_${VERSION}_x64-setup.exe
cp "$SETUP" dist/Lagon-setup.exe
VERSION="$VERSION" NOTES="$NOTES" DEPOT="$DEPOT" SIG="$(cat "$SETUP.sig")" python3 -I - > dist/latest.json <<'PY'
import datetime, json, os
e = os.environ
print(json.dumps({
    "version": e["VERSION"],
    "notes": e["NOTES"],
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"windows-x86_64": {
        "signature": e["SIG"],
        "url": f"https://github.com/{e['DEPOT']}/releases/download/v{e['VERSION']}/Lagon-setup.exe",
    }},
}, indent=2, ensure_ascii=False))
PY
if [ "${3:-}" = "--essai" ]; then
  echo "Prêt dans dist/, rien n'a été publié."
  exit
fi
gh release create "v$VERSION" dist/Lagon-setup.exe dist/latest.json -R "$DEPOT" -t "Lagon $VERSION" -n "$NOTES"
