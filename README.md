# Jotunnslayer — controller fix for Epic Games

**English** | [Português (Brasil)](README.pt.md)

Fixes the controller (DualShock 4, DualSense, DualSense Edge) that **does not work
in Jotunnslayer when the game is launched from the Epic Games Launcher** — without
adding the game to Steam, without a driver (ViGEm/DS4Windows), without a service
and without admin rights.

It is a proxy `xinput1_3.dll` / `xinput1_4.dll`: just drop the file next to the
game executable. If you launch the game through Steam it keeps working the same.

---

## The problem

The game (Unity 6 / IL2CPP) ships its own XInput wrapper
(`GamesFarm.Input.Low.XInputImport` → `XInputGamePadGetState/SetState`) and loads
`xinput1_3.dll`. From the game logs:

| Session | Log | Result |
|---|---|---|
| Epic only | `Found supported raw input game pad: 054c-09cc-Wireless Controller` | controller does **not** work |
| Epic + Steam (non-Steam game) | `Joystick connected ("Controller (XBOX 360 For Windows)")` | works |

`054c:09cc` = DualShock 4. The game "sees" the pad through the HID/Raw Input
path, but gameplay input comes from **XInput** — and nothing creates a virtual
Xbox pad outside of Steam. When you launch through Steam, Steam Input does that.

## The solution

`xinput1_3.dll` is an XInput proxy placed next to `Jotunnslayer.exe`:

* Windows loads DLLs from the executable's folder before `System32`, so the game
  loads this module instead of the system XInput;
* it forwards **every** call to the real XInput in `System32`;
* in parallel it reads the Sony pad through **Raw Input** (no conflict with the
  game) and publishes it as a **virtual Xbox 360 pad** on slot 0 (if a real Xbox
  pad is plugged in, it uses another slot);
* rumble is forwarded back to the DualShock 4.

## Mapping

| Sony controller | Xbox 360 |
|---|---|
| ✕ / ○ / □ / △ | A / B / X / Y |
| L1 / R1 | LB / RB |
| L2 / R2 | analog triggers |
| Share / Options | Back / Start |
| L3 / R3 | analog stick clicks |
| PS | Guide (XInput ordinal 100) |
| D-pad | D-pad |

---

## Install — Windows (Epic)

1. Download the `.zip` from [releases](../../releases) and close the game.
2. Copy `xinput1_3.dll` and `xinput1_4.dll` into the game folder, next to
   `Jotunnslayer.exe`:

   ```
   ...\JotunnslayerHordesofrI2Zp\xinput1_3.dll
   ...\JotunnslayerHordesofrI2Zp\xinput1_4.dll
   ```

3. Connect the controller and launch the game from Epic.

Or, with the repository cloned:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
# or: -GameDir "D:\Games\JotunnslayerHordesofrI2Zp"
```

## Install — Linux (Proton / Wine)

The [new Epic Games Launcher](https://launcher.epicgames.com/) (Preview) runs
**natively on Linux** (`.deb` for Ubuntu 22.04+/Debian 12+, AppImage for Fedora
43+) and installs Windows-only games into a Proton prefix it manages itself —
recent builds use **GE-Proton** (GE-Proton 11). So the game still runs through
Wine underneath; only the launcher is native.

**Try it without the shim first.** Under GE-Proton/Wine the DualShock 4 is usually
already presented to the game as an XInput pad, so with the new launcher the
controller may just work. If it does not, install the shim into the folder that
holds `Jotunnslayer.exe` (inside the launcher's install folder):

```bash
./scripts/install-proton.sh "$HOME/Games/JotunnslayerHordesofrI2Zp"
```

Wine must then load our DLL instead of its built-in XInput. Because the launcher
starts the game for you, the variable has to be inherited from the launcher
process — start the launcher from a shell that has it set:

```bash
WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b" epic-games-launcher
```

(the binary name/path depends on the package; you can also export the variable
from `~/.profile` or add it to the desktop entry's `Exec=` line).

For other runners use the usual place:

* **Steam (non-Steam game + Proton)** — Properties → Launch Options:
  `WINEDLLOVERRIDES="xinput1_3=n,b;xinput1_4=n,b" %command%`
* **Heroic** — Game settings → Advanced → Environment Variables:
  `WINEDLLOVERRIDES=xinput1_3=n,b;xinput1_4=n,b`
* **Lutris** — Runner options → DLL overrides: `xinput1_3=n,b` and
  System options → Environment variables with the same variable as above.

> If `jotun_xinput_shim.log` stops right after `raw input registered, waiting for
> a Sony pad`, Wine is not exposing the controller through Raw Input in that
> prefix. The shim cannot help there — rely on GE-Proton/Wine's own XInput support
> (or on Steam Input) instead.

---

## Check that it worked

A `jotun_xinput_shim.log` file is created in the game folder:

```
[...] ds4-xinput-shim init
[...] real xinput loaded: C:\Windows\system32\xinput1_4.dll
[...] virtual XInput slot = 0
[...] raw input registered, waiting for a Sony pad
[...] sony pad seen: \\?\HID#VID_054C&PID_09CC&MI_03#...
[...] first input report received - pad connected
```

Quick test without opening the game (Windows, controller connected):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\test-pad.ps1
```

Load diagnostics (which `xinput*.dll` the game loaded):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\diagnose-windows.ps1 -Seconds 120
```

## Uninstall

Delete `xinput1_3.dll`, `xinput1_4.dll` and `jotun_xinput_shim.log` from the game
folder — or use `scripts\uninstall-windows.ps1` / `scripts/uninstall-proton.sh`.

## Build

Requires Rust (MSVC toolchain) and the Visual Studio linker.

```powershell
cargo build --release
# produces target\release\xinput1_4.dll  ->  copy it as both xinput1_3.dll and xinput1_4.dll
```

The `.def` file also exports `XInputGetStateEx` at ordinal 100 (used for the
Guide button).

## Notes

* It keeps working if the game is launched through Steam: the shim only *adds* a
  virtual controller, everything else is forwarded to the real XInput.
* Launcher-agnostic: it works with the legacy Epic Games Launcher and with the new
  Epic Games Launcher Preview (Windows and the native Linux build). The shim is
  just a file next to `Jotunnslayer.exe`, it does not care which launcher starts
  the game.
* Tested with a DualShock 4 (USB). DualSense/DualSense Edge share the same layout
  and should work (rumble is implemented for the DS4 only).
* Unsigned DLL: some antivirus tools may complain; it is an open-source XInput
  proxy, code is in this repository.
* Epic's "Verify" usually does not remove extra files, but if `xinput1_3.dll`
  disappears, install it again.
* If the game updates and renames its input DLL, run `diagnose-windows.ps1` to see
  which `xinput*.dll` it loads.

Detailed evidence: [docs/DIAGNOSIS.md](docs/DIAGNOSIS.md).

## License

GPL-3.0 — see [LICENSE](LICENSE).

Not affiliated with Games Farm or Epic Games.
