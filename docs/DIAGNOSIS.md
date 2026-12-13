# Diagnosis (evidence)

Everything below came from the game's own logs
(`%USERPROFILE%\AppData\LocalLow\Games Farm\Jotunnslayer\`) and from the loaded
module list of the running process.

## 1. The controller is a DualShock 4

```
Get-PnpDevice | Where InstanceId -like "*VID_054C*"

Wireless Controller    USB\VID_054C&PID_09CC&MI_00\...
HID-compliant game controller  HID\VID_054C&PID_09CC&MI_03\...
```

`054c:09cc` = Sony DualShock 4 (CUH-ZCT2), connected over USB.

## 2. Epic only: the game sees the pad but ignores its input

`Player-prev.log` (launched from Epic):

```
[Subsystems] Discovering subsystems at path G:/APAGAR DEPOIS/JotunnslayerHordesofrI2Zp/Jotunnslayer_Data/UnitySubsystems
Found supported raw input game pad: 054c-09cc-Wireless Controller
```

No `Joystick connected` — Unity did **not** register a joystick.

## 3. Steam (non-Steam game): works

`Player.log` (launched through Steam, same Epic installation):

```
Joystick connected ("Controller (XBOX 360 For Windows)").
Found supported raw input game pad: 054c-09cc-      <- no name: Steam has the HID open
Joystick disconnected ("Controller (XBOX 360 For Windows)").
Joystick reconnected ("Controller (XBOX 360 For Windows)").
```

In other words: **Steam Input** is what fixes it, by creating a virtual Xbox 360
controller.

## 4. The game has its own XInput wrapper

In `global-metadata.dat` (IL2CPP):

```
GamesFarm.Input.Low.XInputImport
  .Imports.XInputGamePadGetState
  .Imports.XInputGamePadSetState
  .DLLName
  .XInput.gID.MaxGamepadsCount
  ...
  RawState.dwPacketNumber.GamePad.wButtons.bLeftTrigger...
```

The input chain runs `GamesFarm.Input.Low.Win64Input.UpdateStates()` on its own
thread. Gameplay consumes XInput.

## 5. Which DLL the game loads

First attempt: we installed the proxy as `xinput1_4.dll`. Module list with the
game running from Epic:

```
HID.DLL       => C:\Windows\SYSTEM32\HID.DLL
xinput1_3.dll => C:\Windows\SYSTEM32\xinput1_3.dll     <- the game asks for xinput1_3!
```

Our `xinput1_4.dll` was never loaded. After renaming it to `xinput1_3.dll`:

```
xinput1_3.dll => G:\APAGAR DEPOIS\JotunnslayerHordesofrI2Zp\xinput1_3.dll
XInputInterface.dll => ...\Jotunnslayer_Data\Plugins\x86_64\XInputInterface.dll
xinput1_4.dll => C:\Windows\system32\xinput1_4.dll
```

And the shim log, inside the game:

```
ds4-xinput-shim init
real xinput loaded: C:\Windows\system32\xinput1_4.dll
virtual XInput slot = 0
raw input registered, waiting for a Sony pad
HID device arrived: \\?\HID#VID_054C&PID_09CC&MI_03#...
sony pad seen: \\?\HID#VID_054C&PID_09CC&MI_03#...
first input report received - pad connected
```

## 6. Raw DS4 report (USB, report id 0x01, 64 bytes)

```
01 80 80 80 80 08 00 c0 00 00 d0 1c 00 f3 ff 0e
^  ^^^^^^^^^^^ ^^ ^^ ^^ ^^ ^^
|  sticks      |  |  |  |  +-- analog R2
|              |  |  |  +----- analog L2
|              |  |  +-------- buttons 3 (PS/touchpad/counter)
|              |  +----------- buttons 2 (L1,R1,Share,Options,L3,R3)
|              +-------------- buttons 1 (d-pad + □✕○△)
+----------------------------- report id
```

Values observed while testing with the pad in hand (already converted to XInput
bits by the shim):

```
btn=4000 (□/X)  btn=8000 (△/Y)  btn=1000 (✕/A)  btn=2000 (○/B)
btn=0100 (L1)   btn=0200 (R1)   btn=00C0 (L3+R3)
btn=0001/0002/0004/0008 (d-pad)
LT=255, RT=255, sticks from -32768 to 32767
```

## Conclusion

The game depends on XInput, but only Steam was providing a virtual Xbox
controller. The shim reproduces that without Steam: an `xinput1_3.dll` proxy plus
Raw Input from the Sony pad.
