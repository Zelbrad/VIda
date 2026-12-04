<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/vida/vida-logo.png">
    <img src="docs/vida/vida-logo-on-dark.png" alt="VIda" width="360">
  </picture>
</p>

# VIda

An everyday play build of **ReVIctory-Plus**: [ReVIctory](https://github.com/ReTerryDavis/ReVIctory)
(a fork of [VIctory](https://github.com/Marvisak/VIctory)) with fixes picked from several
other forks and some of its own. VIctory runs the Xbox Series version of a game you own
natively on Windows, from files you supply yourself.

> **This repository and its releases contain no game files, code or assets.** You need
> your own copy of the game. The project is not affiliated with or endorsed by the game's
> developer or publisher.

The full ReVIctory documentation is in [README.md](README.md). This page covers only
what VIda adds and how to play the release.

## What's new in v1.2 (2026-12-04)

**Faster.** VIda now includes ReVIctory's latest speed work (14 upstream commits):
- 29 of the game's hottest functions replaced by faster ones (`VICTORY_RECOMP=2`);
- faster pipeline warming, a packed shader cache and a two-tier pipeline library;
- half-precision shader math where it is safe;
- AMD GPU memory pool and lock fixes.

**Steadier sound at low frame rates.** The game's worker threads are held at normal
priority while its time-critical audio mixer stays on top (`VICTORY_TITLE_PRIORITY_MAX=0`,
the idea from [Darner](https://git.gtahub.st/TrustNo1/Darner)). Before, ten busy worker
threads at "highest" priority could starve the sound when the frame rate dropped.

**Measured on the author's PC:**
- Intel Core i5-13500, AMD Radeon RX 9070 16 GB, 32 GB DDR5-6000;
- 3440x1440, FSR 4 Quality plus frame generation;
- city driving and walking, gameplay averaged over 10-second windows.

| Frames the game draws (before frame generation) | v1.1 | v1.2 |
|---|---|---|
| Average | 25-27 fps | 30.5 fps (33 ms) |
| Median frame | 23-26 fps (38-43 ms) | 31 fps (32 ms) |
| 1% low | about 15 fps (67 ms) | 19.2 fps (52 ms) |
| Frames over 1.5x the median | 5-8% | 4.6% |

With frame generation the screen shows about twice that: around 60 fps in v1.2, with
peaks of 84 fps. The two runs did not take the same route, so treat the numbers as a
rough guide, not a benchmark.

**First start after updating:** this build's shader translator changed, so the first
start translates every shader again and builds its pipelines. That takes several
minutes and uses a lot of CPU; later starts are quick. The game still commits about
30 GB of memory, so close browsers and other big programs before playing.

## What's new in v1.1.1 (2026-12-02)

The launcher finds your screen's resolution by itself. v1.1's launcher started at
3440x1440 (ultrawide) unless edited, which looked stretched tall on 16:9 screens.

## What's new in v1.1 (2026-12-02)

**Interiors lit without ray tracing**, with the lighting of
[Flamingo Drive](https://github.com/BackseatDrivers-Unbound/VIctory-Flamingo-Drive)
(its "fallback lighting V4", ported whole):

- Wood floors reflect the room instead of a white shimmer of the sky.
- Beds and pillows no longer glow chrome-white by day or blue-white at night.
- Rooms get an estimate of their indirect light, and it settles over two seconds
  instead of jumping as the camera turns.
- The air indoors is held to the light around it, with soft contact shade
  (arms, folds, pillows).

Known issues in v1.1: white smoke, a grey haze on some dark glass doors, and windows
seen from inside that can look purple or flicker.

## What is different from ReVIctory

| Problem | Fix in VIda |
|---|---|
| Trees and props vanish for a frame or pop while driving | Descriptor tables that hold writable views (the game's GPU culling output) are copied when recorded instead of read from the title's slots frames later (`VICTORY_SNAPSHOT_UAV_TABLES`). Buffer views with no width are sized by their view (`VICTORY_PLACED_BY_VIEW`). A missing occlusion image reads far instead of near (`VICTORY_OCCLUSION_FAR`). |
| Road puddles pop in and out at speed | The decal heap's defragmentation pass runs again (`VICTORY_RUN_LEFT_OUT`). |
| Cars with black bodywork, missing doors or panels | Root views reach vertex blocks past a 4 MiB line (`VICTORY_ROOT_REACH_KB`); queued texture slots the game rewrites every frame still become due (`VICTORY_TABLED_FIRST_DUE`). |
| Hot-tub foam and particles blinking with fewer GPU waits on | Shaders that write through views picked from the heap now end an indirect batch. |
| Memory running short | Idle scratch memory is cut while free RAM is low, and an allocation Windows refuses is retried once after letting idle memory go (`VICTORY_SCRATCH_BY_COMMIT`, `VICTORY_SHED_RETRY`). |
| Sound chopping | The game's sound memory is kept in RAM and its audio mixer may use any core. The game's worker threads are held at normal priority, with the audio mixer kept on top (`VICTORY_TITLE_PRIORITY_MAX`). |
| Stutter | The game is told it runs at 30 (its console rate) while frames are paced at 60 with frame generation. Fewer full GPU waits between indirect draws (`VICTORY_BATCH_TRUST`, `VICTORY_BATCH_EXACT`). |
| Picture | Ultrawide output, no vignette or aim vignette, no dark screen edges, sun shadows reach 1.2x. Lens flare and depth of field are kept. |
| Interiors without ray tracing: white floor shimmer, glowing beds, dark gloom | Flamingo Drive's fallback lighting V4 (`VICTORY_LIGHT_FALLBACK=4`, `crates/victory-gpu/src/fallback.rs`). Reflections and the screen probes' rays that find nothing are held to the light around them instead of the sky's. `VICTORY_LIGHT_FALLBACK=0` with `VICTORY_AMBIENT=1.0` gives v1.0's lighting. |
| Background test tools | The release exe is built without the flash watch. The launcher turns off the F1 menu and the F4 marker, and logs warnings only. |

Every switch named above can be changed or turned off in `Play-VIda.cmd`.

## Requirements

- Windows 10 or 11, 64-bit.
- An AMD **Radeon RX 9000** card (RDNA 4). FSR 4 needs it, and the build is tuned for it.
- 32 GB of RAM. The game commits about 30 GB, so close browsers and other big programs first.
- Your own copy of the Xbox Series version of the game (the folder with `game_scarlett_master.exe`).

## Play the release

1. Download `VIda-<version>.zip` from [Releases](../../releases) and unpack it into a folder
   of its own, ideally on a fast SSD.
2. Open `Play-VIda.cmd` in a text editor and edit the line marked `EDIT`:
   `game=`, the full path of your `game_scarlett_master.exe`.

   The picture size follows your screen by itself (`VICTORY_OUTPUT=auto`): 16:9, 21:9
   ultrawide or 32:9. To choose one yourself, put `1920x1080`, `2560x1440`, `3840x2160`,
   `2560x1080`, `3440x1440`, `3840x1080` or `5120x1440` in place of `auto`. A size of
   another shape than your screen's looks squeezed.
3. Double-click `Play-VIda.cmd`.
   - The first start translates every shader into `cache` (a few minutes).
   - Each start then makes ahead the pipelines earlier runs used, then plays.

Saves go to `data`, the log to `logs\vida.log`. Everything stays beside the launcher.

To translate the shaders again, run `Play-VIda.cmd fresh`. To prepare shaders and
pipelines without playing, run `Play-VIda.cmd prepare`.

**Controls:** F3 shows the FPS panel; F2 or `~` toggles mouse look.

## Build it yourself

```powershell
cargo build --locked --release -p victory
```

Put `target\release\victory.exe` beside `Play-VIda.cmd` and `bin\fidelityfx-2.4.0`.

## Credits

VIda is other people's work with some fixes on top. The git history is kept.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors: the project itself.
- **[ReVIctory](https://github.com/ReTerryDavis/ReVIctory)** by ReTerryDavis: the base of this tree. See its [credits](README.md#credits).
- **[MTrv0/VIctory-AMD-UM](https://github.com/MTrv0/VIctory-AMD-UM)**: the root-view reach fix (car panels), the memory saver, and buffer views sized by their view.
- **[eikkapine/victory-amd](https://github.com/eikkapine/victory-amd)**, from [crossducking/RAZDA4A-XEN](https://github.com/crossducking/RAZDA4A-XEN): indirect batches kept open (trust/exact) and smaller scratch chunks.
- **[BackseatDrivers-Unbound/VIctory-Flamingo-Drive](https://github.com/BackseatDrivers-Unbound/VIctory-Flamingo-Drive)** (GPL-3.0): the fallback lighting without ray tracing (V4), and through it the work of beloooo (VIctory-Belobug-AMD), Proudnoob4 and 1mosce (VIctory-NVIDIA) it builds on.
- **[Darner](https://git.gtahub.st/TrustNo1/Darner)** by TrustNo1: the idea of capping the game's thread priorities while keeping its audio mixer on top (steady sound at low frame rates).
- The PS5 **VI-Patch** set: the ideas behind the vignette and dark-edge removals.
- **AMD [FidelityFX SDK 2.4.0](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/v2.4.0/Kits/FidelityFX/signedbin)**: the FSR DLLs, MIT licence (`bin\fidelityfx-2.4.0\LICENSE.txt`).

## License

GPL-3.0, as VIctory and ReVIctory. See [LICENSE](LICENSE).
