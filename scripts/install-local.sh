#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SKILL_DST="${HOME}/.gemini/config/skills/elenchus"
BIN_DST="${HOME}/.local/bin/elenchus"

PROFILE="debug"
CARGO_ARGS=(--manifest-path "${ROOT}/cli/Cargo.toml")

for arg in "$@"; do
  case "${arg}" in
    --release)
      PROFILE="release"
      CARGO_ARGS+=(--release)
      ;;
    --offline)
      CARGO_ARGS+=(--offline)
      ;;
    *)
      echo "Unknown option: ${arg}" >&2
      echo "Usage: $0 [--release] [--offline]" >&2
      exit 1
      ;;
  esac
done

cargo build "${CARGO_ARGS[@]}"

rm -rf "${SKILL_DST}"
mkdir -p "${SKILL_DST}" "$(dirname "${BIN_DST}")"
cp -r "${ROOT}/skills/elenchus/." "${SKILL_DST}/"
cp "${ROOT}/cli/target/${PROFILE}/elenchus" "${BIN_DST}"
chmod +x "${BIN_DST}"

echo "Installed:"
echo "  skill: ${SKILL_DST}/SKILL.md"
echo "  cli:   ${BIN_DST} (${PROFILE}, embedded prompts)"
