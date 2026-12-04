<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/vida/vida-logo.png">
    <img src="docs/vida/vida-logo-on-dark.png" alt="VIda" width="360">
  </picture>
</p>

# VIda-RT

**VIda with the game's own ray tracing, running on your graphics card's ray-tracing hardware.**

**The trailer (15 seconds):**

https://github.com/user-attachments/assets/2d82df80-8a9a-4d67-baeb-c4782b667dcd

**A full mission (11 minutes, recorded while playing), on Vimeo:**

[![VIda-RT: a full mission](https://github.com/Zelbrad/VIda/releases/download/rt-v1.0/vida-rt-mission.jpg)](https://vimeo.com/1252779244)

**▶ Click the picture to watch the full mission.**

VIda-RT is VIda (an everyday play build of ReVIctory) with ray tracing turned on. It is not
a filter or an added effect. The game's ray-traced light, shadows and reflections are the
console's own, translated to DirectX Raytracing 1.1 so that they run on the RT hardware of
a PC graphics card.

> **This repository contains no game files, code or assets.** You need your own copy of
> the game. The project is not affiliated with or endorsed by the game's developer or
> publisher.

## What you need

- **Windows 11**, and your own copy of the game (the folder with `game_scarlett_master.exe`).
- **A graphics card with DirectX Raytracing 1.1.** The launcher uses AMD FSR 4 and its
  frame generation, which need an **AMD Radeon RX 9000** card. Tested only on a Radeon
  RX 9070.
- **32 GB of RAM or more**, and a large Windows page file (see below).

## Setup

1. Download `VIda-RT-v1.0.zip` from the [VIda-RT release](../../releases/tag/rt-v1.0)
   and unpack it into a folder of its own.
2. Open `Play-VIda-RT.cmd` in Notepad and change the line `set "game=..."` to the full
   path of your `game_scarlett_master.exe`. Save.
3. Double-click `Play-VIda-RT.cmd`.

**The first start takes a while.** Every shader is translated, and every pipeline is
prepared ahead so that the ray tracing does not freeze in play. That is several minutes
of heavy CPU work. Later starts skip it.

The screen size is found by itself. To choose it yourself, change
`set "VICTORY_OUTPUT=auto"` to one of the sizes listed above that line.

## Memory: close other programs, and give Windows a big page file

With ray tracing the game uses nearly all of 32 GB. Two things keep it smooth:

- **Close browsers and other big programs** before you start.
- **A large page file.** On a 32 GB PC, a page file that is too small makes the game
  stutter in the city when memory runs short. Let Windows manage the page file on a fast
  SSD with 40 GB or more free, or set it to at least 32 GB yourself:
  `Win+R` → `sysdm.cpl` → Advanced → Performance Settings → Advanced → Virtual memory.

## How it runs

Measured on the author's PC: Intel Core i5-13500, AMD Radeon RX 9070 16 GB, 32 GB
DDR5-6000, 3440x1440, FSR 4 Quality plus frame generation. Gameplay over a full mission,
in 10-second windows, without recording.

| | Frames the game draws | On screen, with frame generation |
|---|---|---|
| Typical (median) | about 29 fps (34 ms) | about 58 fps |
| Slow moments (1% of frames) | about 12 fps (80 ms) | |

Indoors the graphics card sets the pace; in the city it is mostly the CPU. A faster CPU
and more RAM help most. Recording with OBS costs about 8%.

## Known issues

- **Wet ground can show a black spot for a single frame** now and then.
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

## Controls

- **F3**: the small FPS panel. **F2 or ~**: mouse look.

## What VIda-RT changes, compared with VIda v1.2

- **Hardware ray tracing** (`VICTORY_HW_RT=1`): the game's ray-traced passes lifted to
  DirectX Raytracing 1.1 inline ray queries, with the scene's acceleration structures
  built on the card. Ported from **Darner** by TrustNo1.
- **Ray hits as the console finds them** (`VICTORY_HWRT_MIN_T=1`): the hit distances the
  game's shaders keep are held to the nearest hit, as the console's own ray walk gives them.
- **Less flicker in the ray-traced light**: the card is filled to 70% of its memory,
  leaving room for the ray-tracing structures, and the game's large memory blocks (1 MiB
  and up) are watched for writes instead of compared whole. Together these two cut the
  flicker in testing.
- **ReVIctory v0.5.0**, with its interface scaling below 4K turned off
  (`VICTORY_UI_SCALE=0`), because it put map and radio-wheel markers in the wrong place.

Every setting is in `Play-VIda-RT.cmd`, grouped and commented.

## Source code and licence

VIda-RT is free software under the GNU General Public License v3 (see `LICENSE`). Its
source is the [`rt` branch](../../tree/rt) of this repository; the release tag is `rt-v1.0`.

## Credits

- **[ReTerryDavis/ReVIctory](https://github.com/ReTerryDavis/ReVIctory)**, and through it
  [VIctory](https://github.com/Marvisak/VIctory): the layer this all runs on.
- **[Darner](https://git.gtahub.st/TrustNo1/Darner)** by TrustNo1 (GPL-3.0): the hardware
  ray tracing (DirectX Raytracing 1.1), and the steady-sound thread priorities.
- **[BackseatDrivers-Unbound/VIctory-Flamingo-Drive](https://github.com/BackseatDrivers-Unbound/VIctory-Flamingo-Drive)**
  (GPL-3.0): VIda's lighting work, and the people it builds on.
- **AMD FidelityFX** (MIT): FSR 4 upscaling and frame generation.
