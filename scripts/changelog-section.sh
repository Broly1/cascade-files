#!/usr/bin/env bash
# Imprime as notas de uma versão do CHANGELOG.md; falha se não houver nenhuma.
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Uso: $0 <versao|Unreleased>" >&2
  exit 1
fi

CHANGELOG="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/CHANGELOG.md"
if [[ ! -f "$CHANGELOG" ]]; then
  echo "Não achei $CHANGELOG." >&2
  exit 1
fi
notes="$(awk -v v="$1" '{sub(/\r$/, "")}
  /^## /{name = $2; gsub(/[][]/, "", name); found = (name == v); next} found' "$CHANGELOG")"

# Só títulos não são notas: precisa haver ao menos uma linha de conteúdo.
if ! grep -qE '^[[:space:]]*[^#[:space:]]' <<<"$notes"; then
  echo "CHANGELOG.md não tem notas para \"$1\"." >&2
  exit 1
fi
printf '%s\n' "$notes"
