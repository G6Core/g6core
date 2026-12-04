# Credits and origins

G6 Runtime is a modified version of earlier work released under GPL-3.0-or-later. This copy remains under the same licence; see [LICENSE](LICENSE).

**Modified on 2026-11-25:** the names of the project, crates, programs, environment variables, folders and shortcuts were changed to G6. The historical upstream README was removed and its credits were gathered here. The format-table script now reads its source address from this file.

**Modified on 2026-11-26:** changes for the Series S mode on NVIDIA cards, listed below.

## Where this code comes from

- **VIctory**, by Marvisak and its contributors, is the original runtime and the base of everything here: the loader, the runtime services, the Direct3D 12 back end and the shader recompiler. GPL-3.0-or-later. [Marvisak/VIctory](https://github.com/Marvisak/VIctory)
- **fxceless/victory-fork**, a fork of VIctory. [Repository](https://github.com/fxceless/victory-fork)
- **victory-amd**, a fork of victory-fork. [myokex/victory-amd](https://github.com/myokex/victory-amd) (at `070df42`) · [JoshuaO22/victory-amd](https://github.com/JoshuaO22/victory-amd)
- **victory-world line**, by ZSlayerHQ and its contributors, provided the rendering baseline, including the Radeon work from triippywhale and asdaasdsaddf. [victory-world-runtime](https://github.com/ZSlayerHQ/victory-world-runtime) · [Integrated revision](https://github.com/ZSlayerHQ/victory-world-runtime/commit/99f8834aa16b98d7f3943b8de262a8d4857bda7b)
- **DexNom Runtime**, the fork this copy was renamed from. [DexNom/VIctory](https://github.com/DexNom/VIctory)

## Contributions taken in or reworked

- The guard over all the views of a page is code of [victory-fork #115](https://github.com/fxceless/victory-fork/pull/115) by Spexivus, with [its correction](https://github.com/Spexivus/victory-fork/pull/1) by joroyt, and a part of [VIctory #1122](https://github.com/Marvisak/VIctory/pull/1122) by tightfall.
- The second look at textures is fxceless's idea (victory-fork `a803c87`), written anew.
- The loading waits in `crates/g6-gpu/src/pipeline/make.rs` are ported from `joshuu/victory-amd` commit `4436f8f1`.
- The texture catch-up pace in `crates/g6-gpu/src/draw.rs` follows `joshuu/victory-amd`.
- Series S support, ported on 2026-11-26 from [Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD) and adapted:
  - reading the AMD upscaler's precompiled programs (`ACCC`), with the descriptor and instruction forms they need (commit `66afb2b`, which credits VIctory `0b35b7f`);
  - parked scalars, "some lane is left" and one-channel counter stores (part of commit `389db9e`);
  - one lane read after a whole-wave section (`wave.rs` and its use, part of commit `e5841a0`);
  - two presented planes composed into one picture (commit `85a663d`, from codec-d/cool_fox by Graham, commits `641835a4` and `581b0cb9`).
- Grouped argument passes for indirect draws (on by default since 2026-11-28, `G6_INDIRECT_BATCH=0` turns them off), added on 2026-11-27, follow the idea of commit `ce3c03a` of [readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound) (GPL-3.0-or-later, read in [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)). The pass over a table of jobs filled while the list is recorded is theirs; the code is written anew around G6's own argument clamp (`crates/g6-gpu/src/indirect/batch.rs`).
- Three savings in the copies of title memory (off by default), added on 2026-11-28, are adapted from [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) (GPL-3.0-or-later, read at commit `923e38c`): taking only the written 4 KiB parts of a page (`G6_PAGE_PARTS`), remembering ranges taken whole (`G6_RANGE_MEMO`) and counting copies as taken after our own writes (`G6_TAKEN_AFTER_OURS`).
- Removing the title's 30 frames a second (`crates/g6-loader/src/frame_rate.rs`, on by default since 2026-11-28, `G6_FPS=30` keeps the console's rate) is adapted from the same project and commit: the three places in the title's code, their hashes and what replaces them are its findings.
- Not asking the write watch about view memory already known (`G6_LIGHT_VIEWS`, added on 2026-12-03) follows an idea seen in [ReTerryDavis/ReVIctory](https://github.com/ReTerryDavis/ReVIctory) (GPL-3.0-or-later); the code is written anew.
- Lower draw distances and quality levels set in memory (`crates/g6-loader/src/quality.rs`, added on 2026-12-03) are adapted from [ReTerryDavis/ReVIctory](https://github.com/ReTerryDavis/ReVIctory) (GPL-3.0-or-later; `victory-loader`'s `detail.rs` and `title_quality.rs`): the places in the title's code, the layout of its settings and the names of its levels are its findings. G6 compares hashes and keeps no bytes of the title.
- Other parts were prompted by pull requests and issues of VIctory and victory-fork, with their code written anew.
- Earlier forks report that their changes were developed with [Claude Code](https://claude.com/claude-code).

## References

- The first constants of the quick checksum in `crates/g6-gpu/src/fast.rs` are those of [wyhash](https://github.com/wangyi-fudan/wyhash), which is in the public domain.
- **XCL**, by ivall and its contributors (GPL-2.0-only), served as a reference for how the same title behaves under another compatibility layer. Fixes inspired by it were written anew. [ivall/xcl](https://github.com/ivall/xcl) · [xcl-dev/xcl](https://github.com/xcl-dev/xcl)

Third-party notices for code derived from other projects are kept in the headers of the files concerned.

## BCPack format tables

The upstream project supplies the BCPack format tables as separate data outside the GPL licence. They are not part of this repository. `Initialize-FormatTables.ps1` downloads them from the address below and checks their SHA-256 before use.

Format tables address: https://raw.githubusercontent.com/Marvisak/VIctory/2849477415a46f5a079c85cf3e64a3dff32f713c/crates/victory-formats/src/bcpack-tables.bin
