#!/usr/bin/env bash
# Instala o shim na pasta do jogo que roda via Proton/Wine (Heroic, Lutris, Steam).
#
# Uso:
#   ./scripts/install-proton.sh "/caminho/para/JotunnslayerHordesofrI2Zp"
#
# O jogo so existe em build Windows (Epic nao tem cliente Linux), entao no Linux
# ele roda via Proton/Wine. A DLL e a mesma; o Wine precisa ser instruido a
# carregar a nossa DLL "native" em vez do xinput embutido dele.
set -euo pipefail

GAME_DIR="${1:-}"
if [[ -z "$GAME_DIR" ]]; then
  echo "uso: $0 /caminho/para/JotunnslayerHordesofrI2Zp" >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="$SCRIPT_DIR/../dist/xinput1_3.dll"

if [[ ! -f "$SRC" ]]; then
  echo "erro: $SRC nao existe. Baixe o release ou rode 'cargo build --release' e copie a DLL para dist/." >&2
  exit 1
fi

if [[ ! -f "$GAME_DIR/Jotunnslayer.exe" ]]; then
  echo "erro: Jotunnslayer.exe nao encontrado em $GAME_DIR" >&2
  exit 1
fi

for name in xinput1_3.dll xinput1_4.dll; do
  if [[ -f "$GAME_DIR/$name" ]]; then
    cp -f "$GAME_DIR/$name" "$GAME_DIR/$name.bak"
  fi
  cp -f "$SRC" "$GAME_DIR/$name"
  echo "instalado: $GAME_DIR/$name"
done

cat <<EOF

Pronto. Agora configure o runner (Proton/Wine) para preferir a DLL nativa:

  WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b"

Como aplicar:

  Epic Games Launcher (build nativa de Linux, Preview)
    Quem abre o jogo e o launcher, entao a variavel precisa ser herdada por ele:

      WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b" epic-games-launcher

    (ou exporte no ~/.profile / no Exec= do atalho .desktop)

  Steam (jogo nao-Steam, Proton)
    Propriedades > Opcoes de inicializacao:
      WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b" %command%

  Heroic
    Configuracoes do jogo > Avancado > Environment Variables:
      WINEDLLOVERRIDES=xinput1_3=n,b;xinput1_4=n,b

  Lutris
    Configure > Runner options > DLL overrides:   xinput1_3=n,b
    Configure > System options > Environment variables:
      WINEDLLOVERRIDES=xinput1_3=n,b;xinput1_4=n,b

Log de diagnostico (na pasta do jogo): jotun_xinput_shim.log
EOF
