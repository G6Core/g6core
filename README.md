# G6Core

**Beyond the Game. Beyond Limits.**

An independent project building a platform for GTA 6 modding and multiplayer. The PC port comes first; custom servers, modding tools and developer APIs build on it.

[Website and live roadmap](https://g6core.com) · [X](https://x.com/G6Core) · [Discord](https://discord.gg/g6core)

> **Modified version, 2026-11-25.** G6 Runtime is derived from earlier GPL-3.0-or-later work and remains under that licence. Authors, origins and changes are listed in [CREDITS.md](CREDITS.md).

## Status

**Early development: the game runs, but it is not playable yet.** Performance and stability are objectives, not current achievements. Milestones are published on the [live roadmap](https://g6core.com/#roadmap).

**How we publish:** we push to GitHub only once or twice a day. Rather than publishing every small change, as some projects do, we favour a push when there is a substantial improvement.

First in-game tests, 2026-11-25, on one development machine (NVIDIA RTX 2000 Ada, 16 GB of RAM, 4K display mode):

| Area | State |
|------|-------|
| Boot and first-time setup screens | work, about 30 fps |
| Story scenes and first missions | start and are displayed |
| Controls | respond |
| Frame rate in game | about 2 to 4 fps; 2.5 fps on average in the last minutes measured |
| Rendering | incomplete: some elements are missing |
| Stability | one crash at the first story scene, then a 21-minute session without one after the setting described below |

Series S mode, 2026-11-26, same machine, 1920×1080 output:

| Area | State |
|------|-------|
| Start screen and first story scene | displayed |
| The AMD upscaler's precompiled programs | all 29 translate |
| Frame rate in game | median 3.3 fps in a hand-played session, with drops below 1 fps |
| Stability | a hand-played session of about 13 minutes and an automated run of about 10 minutes, with no error logged |
| Memory | about 22 GB committed |

Performance work of 2026-11-28, same machine, Series S mode, 1920×1080 output, automated runs in the prison scene at the start of the game. Each line adds to the one above; resolution and effects are unchanged:

| Change | Time per frame | Frames per second |
|--------|----------------|-------------------|
| Before | 251 ms | 4.0 |
| Every title buffer's copy in the card's memory | 230 ms | 4.3 |
| Indirect draws bounded in groups, their budget in the card's memory | 157 ms | 6.4 |
| Only the card copies that changed are looked at | 151 ms | 6.6 |

Two runs of the same build differ by about 5 ms. A run of the published build, with nothing set, took 149 ms (6.7 fps). In Series X mode at the same output, one run each: 351 ms (2.9 fps) with the earlier behaviour and 225 ms (4.5 fps) with the new defaults; patchy light on a character's hair shows there with both. A hand-played session of the start of the game with these changes showed no visual defect to the player and logged no error, with a median of 5.7 fps in game. **It is still far from playable.** All three changes are on by default; to compare, or to go back: `G6_CARD_BUFFERS_MIN_MB=1` with `G6_CARD_BUFFERS_MB=1024`, `G6_CLAMP_BUDGET=pc` and `G6_INDIRECT_BATCH=0`. They have been tried on one NVIDIA card only.

Later the same day, same machine, scene and mode:

| Three savings in the copies of title memory | Time per frame | Frames per second |
|---------------------------------------------|----------------|-------------------|
| Off (two runs) | 154 ms | 6.5 |
| On (five runs of that evening's builds) | 144 to 149 ms | 6.7 to 6.9 |

A small gain, about 5 %, now on by default: a refresh takes only the written 4 KiB parts of a page, does not take the ends of a range again until they are written, and does not take again what the runtime itself just wrote. `G6_PAGE_PARTS=0`, `G6_RANGE_MEMO=0` and `G6_TAKEN_AFTER_OURS=0` go back. The runs with them showed no difference in the captured pictures and logged no error; a blocky patch on a character's hair showed in one capture of a run without them (seen before, cause not established). Not yet played by hand.

Performance work of 2026-12-03, same machine, Series S mode, 1920×1080 output, automated runs in the same prison scene; nothing removed from the picture:

| Build | Time per frame | Frames per second |
|-------|----------------|-------------------|
| Before (three runs) | 147 to 148 ms | 6.8 |
| Title memory read with streaming loads, results fetched on a copy queue, a wait avoided | 119 to 127 ms (several runs of that evening's builds) | 7.9 to 8.4 |

Most of the memory the game's graphics read is write-combined, which Windows' own read fetches very slowly; reading it with the processor's streaming loads is about 24 times faster in an offline test. `G6_STREAM_READS=0`, `G6_FETCH_QUEUE=direct` and `G6_STALE_RUNS=512` go back. The captured pictures looked as before. Not yet played by hand. **It is still far from playable**: the processor's share of each frame is the limit on this four-core virtual machine.

Optional, off by default, lower detail for the open world (the prison scene gains nothing from the distances): `G6_LOD_SCALE=0.35`, `G6_SMALL_CULL=2.5`, `G6_VEHICLE_LOD_BIAS=1.5` draw detailed models less far; `G6_TITLE_QUALITY=name=value,...` holds the game's quality levels (the names are in `crates/g6-loader/src/quality.rs`, `G6_QUALITY_LOG=1` prints the current ones). Lowering volumetrics, water, lighting, hair, mirror and decal levels by a step saved about 4 ms of card time in the prison scene.

| Phase | Goal |
|-------|------|
| 1 | PC porting and initial boot (in progress) |
| 2 | Core development |
| 3 | Developer tools |
| 4 | Multiplayer platform |
| 5 | Public release |

## What is in this repository

G6 Runtime is a Windows x64 compatibility runtime. It runs the Xbox Series executable of your own game installation and translates its GPU work to Direct3D 12.

**No game files, code or assets are included, and none are distributed. The Xbox build is not provided: you must have your own.** Shaders are translated on your computer, and saves and shader caches stay there.

## Requirements

- 64-bit Windows and a current Direct3D 12 driver, with mesh shaders and Shader Model 6.6
- A large Windows commit limit: set a bigger page file if your computer has 32 GB of RAM or less
- [Rust](https://rustup.rs/) (the version is pinned in `rust-toolchain.toml`)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++**, including the x64 MSVC toolset and a Windows 10 or 11 SDK
- A controller for the game's first-time setup: an Xbox-type (XInput) pad, or a DualSense connected over USB. On a cloud PC, a PlayStation pad may need to be presented as an Xbox pad. Without a recognised pad, the keyboard stands in: Enter is A, Backspace is B, the arrows are the D-pad, Esc is Menu
- About 28 GB of memory was committed during play, so the page file matters

## Build and run

1. In the source folder, run **Setup.cmd** and select the game executable inside your own installation. Keep its accompanying files together. From PowerShell:

   ```powershell
   .\Setup.cmd -GamePath "D:\My Games\Series X\game_scarlett_master.exe"
   ```

   Setup verifies the BCPack format tables, builds the programs and installs them in `%LOCALAPPDATA%\G6 Runtime`.

2. Recommended: run `g6-warm.exe` from that folder to translate shaders ahead of time. This takes several minutes, and has to be done again after the shader translator changes.
3. Open **G6 Runtime** from the Start menu. Logs are in `logs`; `logs\latest.txt` names the latest one.

### Series S mode

The Start menu shortcuts use the Series X mode. To start the Series S mode at 1920×1080, after Setup:

```powershell
$env:G6_DISPLAY_MODE = '1920x1080'
Set-Location "$env:LOCALAPPDATA\G6 Runtime"
.\g6.exe run "D:\My Games\Series X\game_scarlett_master.exe" --execute --console series-s --unimplemented trap
```

It was tested on a copy of the saves without the Series X settings file. To keep your Series X saves and settings apart, set `G6_DATA_DIR` to another folder first.

### Frame rate limit

The console runs the game at 30 frames a second at most. Since 2026-11-28 G6 Runtime removes that limit by default: three places in the game's code are changed in memory when it starts (the file on disk is not touched), and only if all three hold the bytes expected from version 1.0.2.1; otherwise the game keeps its 30. Loading screens then ran at 80 to 780 fps on the test machine. The game scenes measured there are far below 30 fps, so the limit costs them nothing. Without a limit the game halves some amounts it adds once a frame, as it does from 60 frames a second on. If something behaves oddly, `$env:G6_FPS = '30'` restores the console's limit; `60` limits to 60.

### Experimental: early fetching

`G6_FETCH_AHEAD=on`, off by default, fetches some of the card's results before they are asked for. In one hand-played comparison in Series X mode the frame rate went from 2.45 to 3.1 fps, in a run that also had slightly fewer draws. In alternated Series S runs on 2026-11-26 it gained about 1 %, less than two equal runs differ by, and black blocks on a character's hair showed in some captures with it (cause not established). Leave it off.

### If the game stops at the first story scene

While pipelines are still being compiled, a frame can take longer than the game tolerates, and it ends itself (exit code `0xc0000005`). Shorten the time each frame waits for them, then start the game again:

```powershell
[Environment]::SetEnvironmentVariable('G6_PIPELINE_WAIT_MS', '2000', 'User')
```

Some objects may then be missing or appear late. Compiled pipelines are kept, so later runs wait less. Remove the variable to restore the default.

**G6 Runtime (Experimental RT)** starts the game with ray tracing enabled. It is unfinished and can be very slow. See the [ray-tracing notes](docs/fork-ray-tracing.md).

## NVIDIA graphics cards

The console runs some programs in groups of 64 lanes; NVIDIA cards run 32. The translator rewrites those programs, and detects the card by itself.

Development machine: NVIDIA RTX 2000 Ada (16 GB), driver 621.40. The automated tests, shader translation and the first in-game sessions run there. No loss of the graphics device was logged in those sessions.

Known limitations on 32-lane cards:

- A few compute shaders still cannot be translated or are refused by the driver, so some effects can be missing. Most need thread groups spanning several 64-lane waves; others belong to the ray-tracing structure builder.
- Programs that have no other 32-lane form use wave-wide branches as a last resort. This form has caused the graphics device to be lost in earlier testing. Set `G6_WAVE_WIDE=0` to leave those programs out; shaders are then translated again.
- Overlapping pixels are not ordered for the shaders that ask for it, which can cause visual artefacts.

## Development

```powershell
.\Initialize-FormatTables.ps1
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo xtask install-hooks        # asset-policy check on every commit
```

Configuration is described in [g6.example.toml](g6.example.toml). Nothing from the game or any other proprietary source may be committed: see the [asset policy](docs/asset-policy.md).

## Licence and credits

G6 source is licensed under [GPL-3.0-or-later](LICENSE). Authors, origins, contributions and references are listed in [CREDITS.md](CREDITS.md). The BCPack format tables are supplied separately, outside that licence; the setup script downloads and verifies them.

G6Core is an independent project and is not affiliated with, endorsed by, or sponsored by Rockstar Games or Take-Two Interactive.
