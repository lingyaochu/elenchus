#!/bin/sh
set -eu

REPO="${ELENCHUS_REPO:-lingyaochu/elenchus}"
VERSION="${ELENCHUS_VERSION:-latest}"
INSTALL_DIR="${ELENCHUS_INSTALL_DIR:-${HOME}/.local/bin}"

usage() {
  cat <<'EOF'
Install prebuilt elenchus CLI (and optionally install its agent skill).

Usage:
  curl -fsSL https://github.com/lingyaochu/elenchus/releases/latest/download/install.sh | sh
  curl -fsSL https://github.com/lingyaochu/elenchus/releases/latest/download/install.sh | sh -s -- --harness antigravity

Options:
  --version <vX.Y.Z>     Install a specific release tag (default: latest)
  --install-dir <path>   Binary destination directory (default: ~/.local/bin)
  --harness <list>       Forwarded to `elenchus skill-install`
  --dir <path>           Forwarded to `elenchus skill-install`
  -h, --help             Show this help
EOF
}

# Rotate "$@" in place: consume installer options and keep skill-install args intact.
COUNT=$#
IDX=0
while [ "$IDX" -lt "$COUNT" ]; do
  arg="$1"
  shift
  IDX=$((IDX + 1))
  case "$arg" in
    --version)
      if [ "$IDX" -ge "$COUNT" ]; then
        echo "Error: missing value for --version" >&2
        exit 1
      fi
      VERSION="$1"
      shift
      IDX=$((IDX + 1))
      ;;
    --version=*)
      VERSION="${arg#*=}"
      ;;
    --install-dir)
      if [ "$IDX" -ge "$COUNT" ]; then
        echo "Error: missing value for --install-dir" >&2
        exit 1
      fi
      INSTALL_DIR="$1"
      shift
      IDX=$((IDX + 1))
      ;;
    --install-dir=*)
      INSTALL_DIR="${arg#*=}"
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      set -- "$@" "$arg"
      ;;
  esac
done

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$arch" in
    x86_64|amd64) arch="x86_64" ;;
    aarch64|arm64) arch="aarch64" ;;
    *)
      echo "Error: unsupported architecture: $arch" >&2
      exit 1
      ;;
  esac

  case "$os" in
    Linux) echo "${arch}-unknown-linux-musl" ;;
    Darwin) echo "${arch}-apple-darwin" ;;
    *)
      echo "Error: unsupported OS: $os (use install.ps1 on Windows)" >&2
      exit 1
      ;;
  esac
}

download() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$url" -o "$dest"
  elif command -v wget >/dev/null 2>&1; then
    wget -q "$url" -O "$dest"
  else
    echo "Error: neither curl nor wget is installed" >&2
    exit 1
  fi
}

sha256_file() {
  file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{ print $1 }'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{ print $1 }'
  else
    echo "Error: neither sha256sum nor shasum is installed" >&2
    exit 1
  fi
}

TARGET="$(detect_target)"
ARCHIVE="elenchus-${TARGET}.tar.gz"

if [ -n "${ELENCHUS_RELEASE_BASE_URL:-}" ]; then
  BASE_URL="${ELENCHUS_RELEASE_BASE_URL}"
elif [ "$VERSION" = "latest" ] || [ -z "$VERSION" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  case "$VERSION" in
    v*) TAG="$VERSION" ;;
    *) TAG="v${VERSION}" ;;
  esac
  BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
fi

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

echo "Downloading ${ARCHIVE}..."
download "${BASE_URL}/${ARCHIVE}" "${TMP_DIR}/${ARCHIVE}"
download "${BASE_URL}/SHA256SUMS.txt" "${TMP_DIR}/SHA256SUMS.txt"

EXPECTED_SHA="$(awk -v name="$ARCHIVE" '$2 == name || $2 == "*" name { print $1; exit }' "${TMP_DIR}/SHA256SUMS.txt")"
if [ -z "$EXPECTED_SHA" ]; then
  echo "Error: checksum entry for ${ARCHIVE} not found in SHA256SUMS.txt" >&2
  exit 1
fi
ACTUAL_SHA="$(sha256_file "${TMP_DIR}/${ARCHIVE}")"
if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
  echo "Error: SHA256 mismatch for ${ARCHIVE}" >&2
  echo "  expected: ${EXPECTED_SHA}" >&2
  echo "  actual:   ${ACTUAL_SHA}" >&2
  exit 1
fi

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "${TMP_DIR}"
mkdir -p "${INSTALL_DIR}"
TMP_BIN="${INSTALL_DIR}/elenchus.tmp.$$"
cp "${TMP_DIR}/elenchus" "${TMP_BIN}"
chmod 755 "${TMP_BIN}"
mv -f "${TMP_BIN}" "${INSTALL_DIR}/elenchus"

echo "Installed: ${INSTALL_DIR}/elenchus"

if [ "$#" -gt 0 ]; then
  "${INSTALL_DIR}/elenchus" skill-install "$@"
else
  echo "Next: install the agent skill with:"
  echo "  elenchus skill-install --harness <agents|antigravity|claude|codex|deepseek-harness|pi>"
fi

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*)
    EXISTING="$(command -v elenchus 2>/dev/null || true)"
    if [ -n "$EXISTING" ] && [ "$EXISTING" != "${INSTALL_DIR}/elenchus" ]; then
      echo "Warning: \`elenchus\` in PATH currently resolves to ${EXISTING}, shadowing ${INSTALL_DIR}/elenchus" >&2
    fi
    ;;
  *)
    echo "Note: add ${INSTALL_DIR} to your PATH, e.g.:"
    echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac
