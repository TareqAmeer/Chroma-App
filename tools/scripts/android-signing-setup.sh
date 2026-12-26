#!/usr/bin/env bash
# One-time setup of the permanent Android signing key (docs/android-shell.md, "Signing key").
# Creates the key, keeps a copy in ~/Chromasmith-signing and stores it in the repository's Actions secrets.
# Needs openssl and a signed-in GitHub CLI (`gh auth login`). Lose the key and no future APK can update an
# installed app, so back that folder up somewhere private. Never commit it.
set -euo pipefail
REPO=TareqAmeer/Chroma-App
DIR="$HOME/Chromasmith-signing"
KEY="$DIR/chromasmith.p12"
PASS="$DIR/password.txt"

gh auth status >/dev/null
umask 077
mkdir -p "$DIR"
if [ -e "$KEY" ]; then
  echo "Using the existing key in $DIR"
else
  if gh secret list --repo "$REPO" | grep -q '^ANDROID_KEYSTORE_BASE64'; then
    echo "The repository already has a signing key, but it is not in $DIR. Not replacing it." >&2; exit 1
  fi
  TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
  openssl rand -hex 24 | tr -d '\n' > "$PASS"
  openssl req -x509 -newkey rsa:3072 -sha256 -nodes -days 10950 -subj "/CN=Chromasmith" -keyout "$TMP/key.pem" -out "$TMP/cert.pem" 2>/dev/null
  openssl pkcs12 -export -name chromasmith -inkey "$TMP/key.pem" -in "$TMP/cert.pem" -passout "file:$PASS" -out "$TMP/key.p12"
  mv "$TMP/key.p12" "$KEY"
fi
base64 < "$KEY" | tr -d '\n' | gh secret set ANDROID_KEYSTORE_BASE64 --repo "$REPO"
gh secret set ANDROID_KEYSTORE_PASSWORD --repo "$REPO" < "$PASS"
echo "Done. The key is in $DIR. Back that folder up somewhere private."
