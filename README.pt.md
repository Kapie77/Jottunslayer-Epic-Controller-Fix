# Jotunnslayer — fix do controle na Epic Games

[English](README.md) | **Português (Brasil)**

Corrige o controle (DualShock 4, DualSense, DualSense Edge) que **não funciona no
Jotunnslayer quando o jogo é aberto pela Epic Games**, sem precisar adicionar o
jogo na Steam, sem driver (ViGEm/DS4Windows), sem serviço e sem admin.

É um `xinput1_3.dll` / `xinput1_4.dll` de proxy: é só jogar o arquivo na pasta do
jogo. Se você abrir pela Steam, continua funcionando igual.

---

## O problema

O jogo (Unity 6 / IL2CPP) tem um wrapper próprio de XInput
(`GamesFarm.Input.Low.XInputImport` → `XInputGamePadGetState/SetState`) e carrega
`xinput1_3.dll`. Nos logs do jogo:

| Sessão | Log | Resultado |
|---|---|---|
| Epic puro | `Found supported raw input game pad: 054c-09cc-Wireless Controller` | controle **não** funciona |
| Epic + Steam (jogo não-Steam) | `Joystick connected ("Controller (XBOX 360 For Windows)")` | funciona |

`054c:09cc` = DualShock 4. O jogo "vê" o controle pelo caminho de HID/Raw Input,
mas o input do gameplay vem do **XInput** — e ninguém cria um controle Xbox
virtual fora da Steam. Quando você abre pela Steam, o Steam Input faz isso.

## A solução

`xinput1_3.dll` é um proxy de XInput colocado ao lado do `Jotunnslayer.exe`:

* o Windows carrega DLLs da pasta do executável antes do `System32`, então o jogo
  carrega esse módulo no lugar do XInput do sistema;
* ele repassa **todas** as chamadas para o XInput real do `System32`;
* em paralelo lê o controle Sony pelo **Raw Input** (não conflita com o jogo) e
  publica como **Xbox 360 virtual** no slot 0 (se houver um Xbox real plugado,
  usa outro slot);
* vibração é repassada para o DualShock 4.

## Mapeamento

| Controle Sony | Xbox 360 |
|---|---|
| ✕ / ○ / □ / △ | A / B / X / Y |
| L1 / R1 | LB / RB |
| L2 / R2 | gatilhos analógicos |
| Share / Options | Back / Start |
| L3 / R3 | clique dos analógicos |
| PS | Guide (ordinal 100 do XInput) |
| Direcional | D-pad |

---

## Instalação — Windows (Epic)

1. Baixe o `.zip` do [release](../../releases) e feche o jogo.
2. Copie `xinput1_3.dll` e `xinput1_4.dll` para a pasta do jogo, ao lado do
   `Jotunnslayer.exe`:

   ```
   ...\JotunnslayerHordesofrI2Zp\xinput1_3.dll
   ...\JotunnslayerHordesofrI2Zp\xinput1_4.dll
   ```

3. Ligue o controle e abra o jogo pela Epic.

Ou, com o repositório clonado:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
# ou: -GameDir "D:\Games\JotunnslayerHordesofrI2Zp"
```

## Instalação — Linux (Proton / Wine)

O [novo Epic Games Launcher](https://launcher.epicgames.com/) (Preview) roda
**nativamente no Linux** (`.deb` para Ubuntu 22.04+/Debian 12+, AppImage para
Fedora 43+) e instala jogos Windows num prefixo Proton que ele mesmo gerencia —
as versões recentes usam **GE-Proton** (GE-Proton 11). Ou seja: o jogo continua
rodando em cima do Wine; só o launcher é nativo.

**Teste primeiro sem o shim.** Sob GE-Proton/Wine o DualShock 4 normalmente já é
apresentado ao jogo como um controle XInput, então com o launcher novo o controle
pode simplesmente funcionar. Se não funcionar, instale o shim na pasta que tem o
`Jotunnslayer.exe` (dentro da pasta de instalação do launcher):

```bash
./scripts/install-proton.sh "$HOME/Games/JotunnslayerHordesofrI2Zp"
```

Depois o Wine precisa carregar a nossa DLL em vez do XInput embutido dele. Como
quem abre o jogo é o launcher, a variável tem que ser herdada pelo processo do
launcher — abra o launcher pelo terminal com ela definida:

```bash
WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b" epic-games-launcher
```

(o nome/caminho do binário depende do pacote; você também pode exportar a
variável no `~/.profile` ou colocar no `Exec=` do atalho `.desktop`).

Para os outros runners, use o lugar de sempre:

* **Steam (jogo não-Steam + Proton)** — Propriedades → Opções de inicialização:
  `WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b" %command%`
* **Heroic** — Configurações do jogo → Avançado → Environment Variables:
  `WINEDLLOVERRIDES=xinput1_3=n,b;xinput1_4=n,b`
* **Lutris** — Runner options → DLL overrides: `xinput1_3=n,b` e
  System options → Environment variables com a mesma variável acima.

> Se o `jotun_xinput_shim.log` parar logo em `raw input registered, waiting for a
> Sony pad`, o Wine não está expondo o controle via Raw Input naquele prefixo. Aí
> o shim não resolve — use o XInput nativo do GE-Proton/Wine (ou o Steam Input).

---

## Verificar se funcionou

Na pasta do jogo é criado `jotun_xinput_shim.log`:

```
[...] ds4-xinput-shim init
[...] real xinput loaded: C:\Windows\system32\xinput1_4.dll
[...] virtual XInput slot = 0
[...] raw input registered, waiting for a Sony pad
[...] sony pad seen: \\?\HID#VID_054C&PID_09CC&MI_03#...
[...] first input report received - pad connected
```

Teste rápido sem abrir o jogo (Windows, controle conectado):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\test-pad.ps1
```

Diagnóstico de carregamento (qual `xinput*.dll` o jogo carregou):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\diagnose-windows.ps1 -Seconds 120
```

## Desinstalar

Apague `xinput1_3.dll`, `xinput1_4.dll` e `jotun_xinput_shim.log` da pasta do
jogo — ou use `scripts\uninstall-windows.ps1` / `scripts/uninstall-proton.sh`.

## Compilar

Precisa de Rust (toolchain MSVC) e do linker do Visual Studio.

```powershell
cargo build --release
# gera target\release\xinput1_4.dll  ->  copie como xinput1_3.dll e xinput1_4.dll
```

O `.def` também exporta `XInputGetStateEx` no ordinal 100 (usado para o botão
Guide).

## Notas

* Continua funcionando se o jogo for aberto pela Steam: o shim só *adiciona* um
  controle virtual, o resto é repassado ao XInput real.
* Independente do launcher: funciona no Epic Games Launcher antigo e no novo Epic
  Games Launcher Preview (Windows e a build nativa de Linux). O shim é só um
  arquivo ao lado do `Jotunnslayer.exe`, não importa qual launcher abre o jogo.
* Testado com DualShock 4 (USB). DualSense/DualSense Edge usam o mesmo layout e
  devem funcionar (vibração implementada só para o DS4).
* DLL não assinada: alguns antivírus podem reclamar; é um proxy de XInput, código
  aberto neste repositório.
* "Verify" na Epic normalmente não apaga arquivos extras, mas se o
  `xinput1_3.dll` desaparecer, instale de novo.
* Se o jogo receber uma atualização que renomeie a DLL de input, rode o
  `diagnose-windows.ps1` para ver qual `xinput*.dll` ele carrega.

Evidências detalhadas: [docs/DIAGNOSIS.md](docs/DIAGNOSIS.md).

## Licença

MIT — veja [LICENSE](LICENSE).

Não é afiliado à Games Farm nem à Epic Games.
