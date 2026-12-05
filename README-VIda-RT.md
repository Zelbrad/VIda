<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/vida/vida-logo.png">
    <img src="docs/vida/vida-logo-on-dark.png" alt="VIda" width="360">
  </picture>
</p>

# VIda RT 2.0

**VIda with the game's own ray tracing, running on your graphics card's ray-tracing hardware.
From 2.0 on, this is the main VIda download.**

**The trailer (15 seconds, recorded with v1.0):**

https://github.com/user-attachments/assets/2d82df80-8a9a-4d67-baeb-c4782b667dcd

**A full mission (11 minutes, recorded with v1.0 while playing), on Vimeo:**

[![VIda-RT: a full mission](https://i.vimeocdn.com/video/2234021130-321ea4926aa5c0e86bdb8863ffe5f32b961bf73caf8d7650b33c08c11655e58a-d_1280?region=us)](https://vimeo.com/1252779244)

**▶ Click the picture to watch the full mission.**

VIda RT is VIda (an everyday play build of ReVIctory) with ray tracing turned on. It is not
a filter or an added effect. The game's ray-traced light, shadows and reflections are the
console's own, translated to DirectX Raytracing 1.1 so that they run on the RT hardware of
a PC graphics card.

> **This repository contains no game files, code or assets.** You need your own copy of
> the game. The project is not affiliated with or endorsed by the game's developer or
> publisher.

## What's new in 2.0

- **Smoother in the city.** Preparing the ray-tracing structures on the CPU, the biggest
  cost while driving through the city, takes about a third of the time it did. The
  slowest moments are much rarer.
- **PC keyboard and mouse.** The mouse turns the camera directly, one to one, like a PC
  game, instead of acting as a controller stick. It is captured by itself while you play
  and let go on menus and the map. Keys follow PC habits (see Controls), and you can change
  every key in `bindings.ini`.
- **Driving with W and S.** The game knows when you sit in the driver's seat: then W is the
  gas and S the brake and reverse, Space the handbrake and E the horn.
- **Fixes to ray tracing** from Darner: refits never read a structure that was not built
  yet, pages the game frees leave the ray-tracing tables in one go (less stutter while
  driving), and textures the game streams in through a second address are refreshed
  (fewer stale textures).
- **Less memory.** In the author's city runs the game used about 15 to 22 GB of RAM.

## What you need

- **Windows 11**, and your own copy of the game (the folder with `game_scarlett_master.exe`,
  version 1.0.2.1 for the mouse camera and the driving keys).
- **A graphics card with DirectX Raytracing 1.1.** The launcher uses AMD FSR 4 and its
  frame generation, which need an **AMD Radeon RX 9000** card. Tested only on a Radeon
  RX 9070.
- **32 GB of RAM or more**, and a large Windows page file (see below).

## Setup

1. Download `VIda-RT-v2.0.zip` from the [VIda RT 2.0 release](../../releases/tag/rt-v2.0)
   and unpack it into a folder of its own.
2. Open `Play-VIda-RT.cmd` in Notepad and change the line `set "game=..."` to the full
   path of your `game_scarlett_master.exe`. Save.
3. Double-click `Play-VIda-RT.cmd`.

**The first start takes a while.** Every shader is translated, and every pipeline is
prepared ahead so that the ray tracing does not freeze in play. That is several minutes
of heavy CPU work. Later starts skip it.

Coming from v1.0? Unpack 2.0 into a new folder. The first start prepares the shaders again.

The screen size is found by itself. To choose it yourself, change
`set "VICTORY_OUTPUT=auto"` to one of the sizes listed above that line.

## Controls

The mouse is captured while you play: it turns the camera and the cursor is hidden. Menus,
the map and the F1 menu let it go. **F2 or ~** turns the capture off and on.

| Action | Key |
|---|---|
| Move | W A S D |
| Aim / shoot | Right mouse / left mouse |
| Jump, climb | Space |
| Sprint | Shift |
| Crouch | Ctrl or C |
| Get in / out of a vehicle | F |
| Reload, melee | R |
| Take cover | Q |
| Weapon wheel | Tab (hold); the mouse picks a slot, the wheel cycles its items |
| Interact, talk | E |
| Camera view | V |
| Phone | Up arrow or M |
| Map, character wheel | Down arrow or Z |
| Pause | Esc or P |
| **Driving:** gas / brake and reverse | W / S |
| **Driving:** handbrake / horn | Space / E |
| FPS panel | F3 |

**Change any key** in `bindings.ini` beside `victory.exe` (with the game closed); the file
explains itself. Delete it to get the defaults back. `Sensitivity` in it sets the mouse
speed. The game's on-screen prompts still show controller buttons.

## Memory: close other programs, and give Windows a big page file

With ray tracing the game can use most of 32 GB. Two things keep it smooth:

- **Close browsers and other big programs** before you start.
- **A large page file.** On a 32 GB PC, a page file that is too small makes the game
  stutter in the city when memory runs short. Let Windows manage the page file on a fast
  SSD with 40 GB or more free, or set it to at least 32 GB yourself:
  `Win+R` → `sysdm.cpl` → Advanced → Performance Settings → Advanced → Virtual memory.

## How it runs

Measured on the author's PC: Intel Core i5-13500, AMD Radeon RX 9070 16 GB, 32 GB
DDR5-6000, 3440x1440, FSR 4 Quality plus frame generation. A 17-minute drive from a town
into the city, in 10-second windows, **while recording with OBS** (which costs about 8%).

| | Frames the game draws | On screen, with frame generation |
|---|---|---|
| Typical (median) | about 20 fps | about 40 fps |
| Slow moments (1% of frames), typical window | about 11 fps | |
| Slowest 10 seconds of the drive | about 14 fps | |

The city is the hardest place in the game for this PC: there the CPU sets the pace. On
similar city drives the build before 2.0's speed-ups had its slow moments at about 7 to
10 fps, and in its worst 10 seconds the slowest 1% of frames took over a second each; in
2.0 they took about a third of a second. Indoors and outside the city it runs faster. A faster CPU and more RAM help
most.

## Known issues

- **Road textures can drop to a lower detail level when driving fast through the city**,
  and come back a moment later.
- **A patch of road can flash darker for a moment** (an older copy of its texture shown
  before the new one arrives). **Wet ground can show a black spot for a single frame**
  now and then.
- **The mouse does not work in the game's own menus** (use the keys there), and the
  prompts show controller buttons, not keys.
- **Light bouncing indoors is weaker than on the console**, so some rooms and shaded
  spots look darker.
- **Start OBS (or other capture tools) before the game.** Hooking into the game while it
  runs can reset the graphics driver and close the game.
- **The first start after an update is slow** (see Setup).
- **Interface too big on your screen** (most likely at 1920x1080 or other non-ultrawide sizes)?
  Open `Play-VIda-RT.cmd` in Notepad and change `set "VICTORY_UI_SCALE=0"` to
  `set "VICTORY_UI_SCALE=1"`. The interface then shrinks to fit your screen. The catch: some
  icons on the radio wheel (and maybe the map) can sit slightly out of place. A proper fix
  is coming.

## What's inside VIda RT 2.0

- **Hardware ray tracing** (`VICTORY_HW_RT=1`): the game's ray-traced passes lifted to
  DirectX Raytracing 1.1 inline ray queries, with the scene's acceleration structures
  built on the card. Ported from **Darner** by TrustNo1.
- **Ray hits as the console finds them** (`VICTORY_HWRT_MIN_T=1`): the hit distances the
  game's shaders keep are held to the nearest hit, as the console's own ray walk gives them.
- **Less flicker in the ray-traced light**: the card is filled to 70% of its memory,
  leaving room for the ray-tracing structures, and the game's large memory blocks (1 MiB
  and up) are watched for writes instead of compared whole.
- **2.0: cheaper ray-tracing structures**: decoded index buffers share large upload
  buffers (`VICTORY_HWRT_IB_SLABS`), and the memory of a structure the game drops is used
  again for the next one of its size once the card is done with it
  (`VICTORY_HWRT_BLAS_REUSE`). Set either to `0` in the launcher to turn it off.
- **2.0: keyboard and mouse** (`VICTORY_KBM_GTA=1`, `VICTORY_BINDINGS`): the key file, the
  driver's-seat check and the mouse camera (`VICTORY_MOUSE_CAMERA=0` makes the mouse act as
  the right stick instead). Both read the game's memory for version 1.0.2.1 only; another
  version keeps the keys but not the camera or the driving keys.
- **ReVIctory v0.5.0**, with its interface scaling below 4K turned off
  (`VICTORY_UI_SCALE=0`), because it put map and radio-wheel markers in the wrong place,
  plus later upstream fixes.

Every setting is in `Play-VIda-RT.cmd`, grouped and commented.

## Source code and licence

VIda RT is free software under the GNU General Public License v3 (see `LICENSE`). Its
source is the [`rt` branch](../../tree/rt) of this repository; the release tag is `rt-v2.0`
(v1.0: `rt-v1.0`).

## Credits

- **[ReTerryDavis/ReVIctory](https://github.com/ReTerryDavis/ReVIctory)**, and through it
  [VIctory](https://github.com/Marvisak/VIctory): the layer this all runs on.
- **[Darner](https://git.gtahub.st/TrustNo1/Darner)** by TrustNo1 (GPL-3.0): the hardware
  ray tracing (DirectX Raytracing 1.1) and its 2.0 fixes, the steady-sound thread
  priorities, and for 2.0 the driver's-seat check, the mouse camera hook and the
  `bindings.ini` format.
- **[BackseatDrivers-Unbound/VIctory-Flamingo-Drive](https://github.com/BackseatDrivers-Unbound/VIctory-Flamingo-Drive)**
  (GPL-3.0): VIda's lighting work, and the people it builds on.
- **AMD FidelityFX** (MIT): FSR 4 upscaling and frame generation.
