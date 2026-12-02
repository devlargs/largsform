#!/usr/bin/env bash
# Download the pinned PDFium build (bblanchon/pdfium-binaries) for Largsform's PDF input support
# and verify it by SHA-256 (research R6, Constitution "Technology & Platform Constraints").
#
# Usage: scripts/fetch-pdfium.sh [macos|linux-x64|windows-x64|all]   (default: current platform)
# Output: src-tauri/resources/pdfium/<platform>/<library file>
set -euo pipefail

PDFIUM_TAG="chromium/8193"
BASE_URL="https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_TAG}"

# platform | archive | sha256 | library path inside archive
ENTRIES=(
  "macos|pdfium-mac-univ.tgz|e40e96682bb8bd022dcde0847a7dda10520ad10c69cf9c664c0db16377d95b61|lib/libpdfium.dylib"
  "linux-x64|pdfium-linux-x64.tgz|36c4e0662cd8189e43a67632dc39ed895ff80d68d51213058f17cc2d186845d3|lib/libpdfium.so"
  "windows-x64|pdfium-win-x64.tgz|7af887b8d1644395b5b2f536c67e58c8901e6cd5d3ae78b6d1aa94e6cb92017f|bin/pdfium.dll"
)

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST_ROOT="$ROOT/src-tauri/resources/pdfium"

detect_platform() {
  case "$(uname -s)" in
    Darwin) echo macos ;;
    Linux) echo linux-x64 ;;
    MINGW* | MSYS* | CYGWIN* | Windows_NT) echo windows-x64 ;;
    *) echo "Unsupported platform: $(uname -s)" >&2; exit 1 ;;
  esac
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | awk '{print $1}'
  else shasum -a 256 "$1" | awk '{print $1}'; fi
}

WANT="${1:-$(detect_platform)}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

fetched=0
for entry in "${ENTRIES[@]}"; do
  IFS='|' read -r platform archive sha lib <<<"$entry"
  [[ "$WANT" == "all" || "$WANT" == "$platform" ]] || continue

  dest="$DEST_ROOT/$platform"
  if [[ -f "$dest/$(basename "$lib")" && -f "$dest/.sha256" && "$(cat "$dest/.sha256")" == "$sha" ]]; then
    echo "pdfium ($platform) already present"
    fetched=1
    continue
  fi

  echo "Downloading $archive ($PDFIUM_TAG)…"
  curl --fail --location --silent --show-error -o "$TMP/$archive" "$BASE_URL/$archive"
  actual="$(sha256_of "$TMP/$archive")"
  if [[ "$actual" != "$sha" ]]; then
    echo "Checksum mismatch for $archive: expected $sha, got $actual" >&2
    exit 1
  fi

  mkdir -p "$TMP/$platform"
  tar -xzf "$TMP/$archive" -C "$TMP/$platform"
  rm -rf "$dest"
  mkdir -p "$dest"
  cp "$TMP/$platform/$lib" "$dest/"
  cp "$TMP/$platform/LICENSE" "$dest/LICENSE.pdfium" 2>/dev/null || true
  echo "$sha" >"$dest/.sha256"
  echo "pdfium ($platform) → $dest"
  fetched=1
done

if [[ "$fetched" -eq 0 ]]; then
  echo "Unknown platform '$WANT' (expected macos, linux-x64, windows-x64 or all)" >&2
  exit 1
fi
