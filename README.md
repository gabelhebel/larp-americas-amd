# larp – Americas on the PC · AMD build

**The most stable AMD build** – built and tested for the **AMD Radeon RX 9070 XT**, hours of play
without a crash, without slowdown and without skipped shaders.
**The best mouse & keyboard implementation** – 1:1 aiming, real driving on W/S, a mouse cursor on
menus and the map, and the mouse speed adjustable live in the F10 menu.

Based on **larp** by CNF, which is itself a modified version of
[VIctory](https://github.com/Marvisak/VIctory): a compatibility layer that runs an Xbox Series title
directly on Windows, from files you bring yourself. This build adds the AMD fixes, the larp V2
features and the mouse and keyboard controls described below.

## Who is this for?

- **AMD Radeon users, above all the RX 9070 XT.** This build is made and tested on an RX 9070 XT
  with a current Adrenalin driver. Other RX 9000 / RX 7000 cards should work but are not tested.
  NVIDIA cards are not supported by this build.
- Windows 10 or 11, 64-bit, and several GB free on drive C: for the shader cache.
- **Your own copy of the game** (title `7952987A`, version 1.0.2.1, the folder with
  `game_scarlett_master.exe`). **No game files, no game code and no assets are included here.**
  This project has nothing to do with the game's developer or publisher.

## Play (nothing to build)

1. Download **`larp-americas-amd-play.zip`** from the
   [latest release](https://github.com/gabelhebel/larp-americas-amd/releases/latest).
2. Unpack the **whole** ZIP, for example to `C:\larp`.
3. Double-click **`Start.cmd`**.
4. The first time it asks for your game folder (the folder with `game_scarlett_master.exe`): paste
   the path and press Enter. It is remembered. To change it later: double-click
   **`Change-Game-Folder.cmd`**.
5. Play. The very first start compiles the shaders: the start screen waits a few minutes, then press
   A / Enter.

## Build it yourself (source)

1. Download **`larp-americas-amd-source.zip`** from the
   [latest release](https://github.com/gabelhebel/larp-americas-amd/releases/latest) (or clone this
   repository) and unpack it.
2. Double-click **`Build.cmd`**. It checks for Visual Studio 2022 Build Tools (C++) and Rust, offers to
   install missing ones with `winget`, asks for your game folder and builds (5–15 minutes the first time).
3. Double-click **`Start.cmd`**.

## Controls

- Xbox controller (XInput): just plug it in.
- DualShock/DualSense: put `SDL3.dll` beside `target\release\larp.exe`.
- Several controllers or controller-like devices at once (for example a pad plus a wheel or a
  virtual pad from a tool) are all recognized; the game sees them as one pad.
- **Mouse and keyboard** (on while `bindings.ini` is in the project folder): the mouse aims 1:1 in
  the world (the cursor is hidden and held in the window), and on the pause menu and the map the
  cursor shows and points (a drag pans the map, the wheel zooms). Keys and mouse buttons are set in
  `bindings.ini`; the file explains every entry. The defaults:

  | Key / button | Function |
  |---|---|
  | W A S D | move (left stick) |
  | Mouse | look / aim |
  | Left / right mouse button | RT / LT (shoot / aim) |
  | Space or Enter | A (jump) |
  | Left Ctrl or Backspace | B (crouch) |
  | C | D-pad down, then X 0.5 s later (change camera, on foot and driving) |
  | R | X (reload) |
  | F | Y |
  | Tab / Q | LB / RB |
  | Shift | press left stick (sprint) |
  | Middle mouse button | press right stick |
  | Esc / V | Menu / View |
  | Arrow keys | D-pad |

  At the wheel of a car, bike or boat the keys change by themselves: W is gas, S brakes and
  reverses, Space is the handbrake, the left mouse button shoots (RB) and the right one does
  nothing. On foot, as a passenger and in a plane or helicopter they stay as above.

  Mouse speed: `LookSpeed` (turning the camera) and `AimSpeed` (while the right mouse button is
  held) in `bindings.ini`, 1.0 = normal, 2.0 = twice as fast. Both can be changed while the game
  runs: in the F10 menu on its page "Mouse & keys" (which also lists the keys), or by saving
  the file (they apply within a second).

  A controller works at the same time. Rename or delete `bindings.ini` to turn mouse and keyboard
  off; the keyboard then has these fixed keys while no controller is used:

  | Key | Function |
  |---|---|
  | W A S D | left stick |
  | I J K L | right stick |
  | Z / C | left / right trigger |
  | Q / E | LB / RB |
  | Enter / Backspace | A / B |
  | X / Y | X / Y |
  | Arrow keys | D-pad |
  | Esc / Tab | Menu / View |
  | F / H | press left / right stick |

## Add-ons you own

Add-ons you bought on your Xbox account (the Ultimate Edition Upgrade, the Vice City Pack) are
recognized when their store ids are listed in `owned-add-ons.txt` in the project folder, one a line
(both ids the game asks for are in the file: remove the `#` in front of the ones you own). The log lists every id the game
asks for (`store: durable licence asked`). Only list add-ons you own.

## Settings

- **F10** opens the menu over the game (resolution, frame rate, upscaler, frame generation and more).
- The values are in `%LOCALAPPDATA%\larp\data\7952987A\settings.ini`. Every option is explained there.
  The save games are in the same folder under `saves`: when swapping save games, replace only `saves`,
  not the whole folder, or your settings are replaced too.
- larp creates the file itself at the first start, with every value at `default` (the game's own).
  The resolution is then 3840x2160 as on the Series X. It takes effect at the next start.
- A frame rate of 60 instead of 30: set `frame_rate = 60` and `desired_fps = 60`.
- **Fullscreen:** the game starts borderless fullscreen over the whole monitor (`fullscreen = on`,
  the default). **Alt+Enter** switches between fullscreen and a window at any time. To always start in
  a window: `fullscreen = off` (or in the F10 menu, or the environment variable `LARP_FULLSCREEN=off`).
- larp always presents itself as an **Xbox Series X** (log: `console Xbox Series X`; the Series X's
  memory, graphics levels and upscaler). With `resolution = 3840x2160` (or `default`) the game runs
  exactly as on the Series X in 4K, and larp scales the picture down to your monitor: sharper, but more
  GPU load. With `resolution = 1920x1080` the game only renders at 1080p, which is faster. The menu is
  then laid out at 4K and scaled down, as on every Xbox below 4K.
- **AMD FSR 4 and frame generation** are included: the AMD DLLs are in `redist\FidelityFX\` (the
  official FidelityFX SDK v2.4.0, signed by AMD, license beside them), and `Build.cmd` puts them beside
  `larp.exe`. On AMD and Intel cards the upscaler is then FSR by default (FSR 4 on RX 9000, else
  FSR 3.1), on NVIDIA DLSS.
  - **Frame generation on/off:** `frame_generation = 2x` or `off` in `settings.ini`, or in the F10
    menu (takes effect at once in the running game). FSR generates one picture between each two of the
    game's: 30 fps become 60, 60 become 120. Best with `frame_rate = 60` and `desired_fps = 60`, which
    also makes input quicker (the latency follows the game's real frame rate).
  - **Render resolution of the upscaler:** `upscaler_mode` (quality, balanced, performance (default),
    ultra performance). `upscaler = off` uses the game's own upscaler, but then there is no frame
    generation.
  - Other FidelityFX DLLs: set `LARP_FSR_PATH` to their folder.

## Playing notes

- The console window beside the game shows the log and closes with the game. If larp ends with an
  error, it stays open so you can read the message.
- New pipelines (shaders) still come along during the first hours of play, which shows as short
  stutters. larp remembers them and builds them at the start screen on later starts.
- With several graphics cards, larp takes the one the main monitor is connected to.

## New in this version (from larp V2)

- **Mouse and keyboard** with 1:1 aiming and a mouse cursor on menus and the map (ported by larp V2
  from [Darner](https://git.gtahub.st/TrustNo1/Darner)), see Controls.
- **Better controller support:** several controller-like devices at once are all recognized.
- **Owned add-ons** are recognized, see "Add-ons you own".
- **Reverb:** interiors, tunnels and similar places were silent before; their reverb is now computed.

## AMD fixes in this version

This version runs on AMD without the workarounds going around (1M heap, skipped shaders):

- **Dark/black world fixed.** The replacement shaders were written for a view heap of 1,000,000
  entries (NVIDIA). AMD uses 2^21 entries, so they read the wrong views (shadows and lighting broken).
  The build now also compiles them for the large heap (`target\shader-replace\views-2097152\`), and
  larp picks the right version by itself. No view of the game is lost.
- **No skipped shaders.** Crashes in the AMD shader compiler are avoided in the translation (see
  below). Shaders that were not translated at all
  before work now too (f16 wave sums over incomplete waves, which hung the GPU when the 3D world
  started; lane masks in loops of the water volumetrics).
- **Starts at 1080p** without an assert, and the real monitor resolution is reported to the game.
- **Correct interface below 4K.** The game's menu and HUD are built for 3840x2160. At 1080p or 1440p
  they were twice as large and cut off. larp now sets the interface setting the console itself uses
  below 4K (lay the interface out at 4K and scale it down) and enlarges the memory area of the screen
  targets to match. No start option needed: just choose the resolution in `settings.ini` (or F10).
  The log then shows `interface output 1920x1080: laid out at 3840x2160 and scaled`.
- **No more GPU crash after longer play** (`device removed`, 0x887A0006, a page fault after 10 to 50
  minutes). The cause is a bug in AMD's shader compiler: where one view handle serves several blocks of
  a shader and its first block lies in a branch that only some lanes take, the compiler takes the
  view's heap index from a lane that never computed it. The shader then reads a wrong view or one past
  the heap. larp now marks such handles non-uniform, so the index is taken where the view is used
  (checked offline with AMD's own compiler: 31 such places in the shader of the crash, 0 now). On top
  of that larp clears free descriptor slots and binds zeros for root views without a copy, so a stray
  read finds nothing harmful.
- **No crash while compiling the pipelines.** A view that is both measured and read gets a measuring
  handle of its own, made in a way AMD's compiler neither merges with the read nor trips over (every
  one of the game's 19,066 shaders was compiled with the AMD driver without a crash).
- **No slowdown over time.** After about 15 minutes of play the game used to get slower and slower,
  later with stuttering sound: larp's table of views grew by some 2 MB a second (1.1 GB after 25
  minutes) until Windows had to page. The game leaves random leftover bytes in unused fields of its
  buffer views, so almost every view looked new to larp and was kept. larp now clears those fields
  (Direct3D ignores them), which cuts the new entries about 25-fold.

## If something does not work

| Message | Fix |
|---|---|
| `Still missing to build: ...` | Let it install with Y, or install by hand following the steps shown, then run `Build.cmd` again. |
| `Not everything could be installed` | Restart the PC, run `Build.cmd` again; otherwise install by hand. |
| `MISSING: target\release\...` when starting | Play ZIP: unpack the whole ZIP again. Source: run `Build.cmd` first. |
| "Windows protected your PC" | Before unpacking: right-click the ZIP → Properties → tick "Unblock", then unpack again. Or "More info → Run anyway". |
| `There is no game_scarlett_master.exe in '...'` | Give the folder that holds this file directly. |
| `The build failed` | Read the messages above it; usually a tool or the internet connection is missing. |
| `0x887E0003` | The D3D12 DLLs are missing: run `Build.cmd` again (it copies them from `redist\D3D12`). |
| `FSR not there` in the log | The FidelityFX DLLs are missing beside `larp.exe`: run `Build.cmd` again (it copies them from `redist\FidelityFX`). |
| `no replacement shaders` | The build did not create `target\shader-replace`: check the build output for dxc errors. |
| `none compiled for this host's view heap` | Build again, which creates `views-2097152`. |
| World very dark | Check that the log shows `folder read ... views-2097152`. |
| Stutters while playing | New pipelines are being built. Gets less with every start. |
| The game closes while `Compiling pipelines` is shown | The AMD shader compiler crashed. `logs\pipeline-crash.txt` names the shaders of that pipeline: report them. |
| The game crashes (`device removed`) | Use `Start-Diagnostics.cmd` and play until the crash: it turns on the GPU breadcrumbs (DRED) and writes the whole log to `logs\`. The log shows which draw call was stuck. |

The shader and pipeline cache is under `%LOCALAPPDATA%\larp\cache`. Deleting it is fine; everything
is compiled again then (and the first start takes long again).

## Credits

- **larp** by CNF is the direct base of this build: the layer itself, and in its V2 the mouse and
  keyboard port, the reverb, the add-on and the controller changes (GPL-3.0-or-later, as is this
  version).
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors is the base larp
  itself is built on (GPL-3.0-or-later).
- **[XCL](https://github.com/ivall/xcl)** by ivall and contributors (GPL-2.0-only) served as a
  comparison of how the same title behaves under another layer. Fixes it inspired are written anew in
  VIctory's code.
- **[Darner](https://git.gtahub.st/TrustNo1/Darner)** by TrustNo1 and contributors (GPL-3.0) is the
  source of the mouse and keyboard support (the bindings, the 1:1 look hook and the map and menu
  hooks, ported in larp V2) and of the driver-seat detection this build uses for driving with W/S.
- **AMD FidelityFX SDK** (FSR, frame generation) and **Microsoft DirectX 12 Agility SDK**: the makers'
  runtime DLLs, unchanged, see below.

## License

larp: GPL-3.0-or-later. See [LICENSE](LICENSE).

Bundled third-party files, unchanged and under their own licenses:

- `redist\D3D12\`: Microsoft DirectX 12 Agility SDK, see `LICENSE-Microsoft-DirectX12-Agility-SDK.txt`.
- `redist\FidelityFX\`: AMD FidelityFX SDK v2.4.0, see `license.md` and `README.txt` beside it.
