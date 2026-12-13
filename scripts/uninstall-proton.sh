#!/usr/bin/env bash
# Remove o shim da pasta do jogo (Proton/Wine).
set -euo pipefail

GAME_DIR="${1:-}"
if [[ -z "$GAME_DIR" ]]; then
  echo "uso: $0 /caminho/para/JotunnslayerHordesofrI2Zp" >&2
  exit 1
fi

for name in xinput1_3.dll xinput1_4.dll jotun_xinput_shim.log; do
  if [[ -f "$GAME_DIR/$name" ]]; then
    rm -f "$GAME_DIR/$name"
    echo "removido: $GAME_DIR/$name"
  fi
  if [[ -f "$GAME_DIR/$name.bak" ]]; then
    mv -f "$GAME_DIR/$name.bak" "$GAME_DIR/$name"
    echo "backup restaurado: $GAME_DIR/$name"
  fi
done
