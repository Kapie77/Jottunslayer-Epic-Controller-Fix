# Diagnóstico (evidências)

Tudo abaixo veio dos logs do próprio jogo
(`%USERPROFILE%\AppData\LocalLow\Games Farm\Jotunnslayer\`) e da lista de módulos
do processo em execução.

## 1. O controle é um DualShock 4

```
Get-PnpDevice | Where InstanceId -like "*VID_054C*"

Wireless Controller    USB\VID_054C&PID_09CC&MI_00\...
HID-compliant game controller  HID\VID_054C&PID_09CC&MI_03\...
```

`054c:09cc` = Sony DualShock 4 (CUH-ZCT2), conectado por USB.

## 2. Epic puro: o jogo vê o controle mas não usa o input

`Player-prev.log` (abertura pela Epic):

```
[Subsystems] Discovering subsystems at path G:/APAGAR DEPOIS/JotunnslayerHordesofrI2Zp/Jotunnslayer_Data/UnitySubsystems
Found supported raw input game pad: 054c-09cc-Wireless Controller
```

Nenhum `Joystick connected` — a Unity **não** registrou um joystick.

## 3. Steam (jogo não-Steam): funciona

`Player.log` (aberto pela Steam, mesma instalação da Epic):

```
Joystick connected ("Controller (XBOX 360 For Windows)").
Found supported raw input game pad: 054c-09cc-      <- sem nome: Steam está com o HID aberto
Joystick disconnected ("Controller (XBOX 360 For Windows)").
Joystick reconnected ("Controller (XBOX 360 For Windows)").
```

Ou seja: quem resolve é o **Steam Input**, criando um controle Xbox 360 virtual.

## 4. O jogo tem wrapper próprio de XInput

No `global-metadata.dat` (IL2CPP):

```
GamesFarm.Input.Low.XInputImport
  .Imports.XInputGamePadGetState
  .Imports.XInputGamePadSetState
  .DLLName
  .XInput.gID.MaxGamepadsCount
  ...
  RawState.dwPacketNumber.GamePad.wButtons.bLeftTrigger...
```

E o encadeamento de input tem `GamesFarm.Input.Low.Win64Input.UpdateStates()`
rodando numa thread própria. O gameplay consome XInput.

## 5. Qual DLL o jogo carrega

Primeira tentativa: instalamos o proxy como `xinput1_4.dll`. Lista de módulos com
o jogo aberto pela Epic:

```
HID.DLL       => C:\Windows\SYSTEM32\HID.DLL
xinput1_3.dll => C:\Windows\SYSTEM32\xinput1_3.dll     <- o jogo pede xinput1_3!
```

Nosso `xinput1_4.dll` nem era carregado. Renomeando para `xinput1_3.dll`:

```
xinput1_3.dll => G:\APAGAR DEPOIS\JotunnslayerHordesofrI2Zp\xinput1_3.dll
XInputInterface.dll => ...\Jotunnslayer_Data\Plugins\x86_64\XInputInterface.dll
xinput1_4.dll => C:\Windows\system32\xinput1_4.dll
```

E o log do shim, dentro do jogo:

```
ds4-xinput-shim init
real xinput loaded: C:\Windows\system32\xinput1_4.dll
virtual XInput slot = 0
raw input registered, waiting for a Sony pad
HID device arrived: \\?\HID#VID_054C&PID_09CC&MI_03#...
sony pad seen: \\?\HID#VID_054C&PID_09CC&MI_03#...
first input report received - pad connected
```

## 6. Relatório bruto do DS4 (USB, report id 0x01, 64 bytes)

```
01 80 80 80 80 08 00 c0 00 00 d0 1c 00 f3 ff 0e
^  ^^^^^^^^^^^ ^^ ^^ ^^ ^^ ^^
|  sticks      |  |  |  |  +-- R2 analógico
|              |  |  |  +----- L2 analógico
|              |  |  +-------- botões 3 (PS/touchpad/counter)
|              |  +----------- botões 2 (L1,R1,Share,Options,L3,R3)
|              +-------------- botões 1 (d-pad + □✕○△)
+----------------------------- report id
```

Valores observados no teste com o controle na mão (já convertidos para os bits
do XInput pelo shim):

```
btn=4000 (□/X)  btn=8000 (△/Y)  btn=1000 (✕/A)  btn=2000 (○/B)
btn=0100 (L1)   btn=0200 (R1)   btn=00C0 (L3+R3)
btn=0001/0002/0004/0008 (d-pad)
LT=255, RT=255, sticks de -32768 a 32767
```

## Conclusão

O jogo depende de XInput, mas só a Steam fornecia um controle Xbox virtual. O
shim reproduz isso sem Steam: proxy de `xinput1_3.dll` + Raw Input do controle
Sony.
