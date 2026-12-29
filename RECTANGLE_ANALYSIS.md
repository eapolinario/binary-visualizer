# Analysis: The `[60–75]` Cube and Coordinate Slabs in Binary Visualizations

## Executive Summary

When visualizing sliding 3-byte triplets `(b[i], b[i+1], b[i+2])` of Linux ELF binaries in `[0, 255]³`, it is essential to distinguish **two different regions** associated with byte values `60–75` (`0x3C–0x4B`):

1. **The 3D cube `[60–75]³`** (all three coordinates in `[60, 75]`):
   - Requires three *consecutive* bytes in `0x3C–0x4B`.
   - **Not dominated by REX prefixes.** Across the binaries in this repository, `0/6` (`0%`) of cube triplet occurrences in `minimal-dynamic`, `0/8` (`0%`) in `minimal32`, and only `60/347` (`17.3%`, always at most one REX byte paired with two non-REX bytes) in `minimal-static` involve a decoded REX prefix. The cube is predominantly populated by ASCII strings and read-only data (`.rodata`, `.dynstr`, `.strtab`, `.comment`, `.shstrtab`).

2. **The union of three coordinate slabs** (`x ∈ [60,75] ∪ y ∈ [60,75] ∪ z ∈ [60,75]`, i.e. ≥1 coordinate in `[60, 75]`):
   - Every single byte in `[60, 75]` touches up to three consecutive sliding triplets, forming three orthogonal planar bands across the `256³` plot.
   - **Decoded REX prefixes (`0x40–0x4B`) dominate this slab union in large, code-heavy x86-64 binaries** such as `minimal-static` (`65.4%` executable code), where `139,448 / 211,217` (`66.0%`) of slab-union triplet occurrences involve at least one decoded REX prefix in `[60–75]`.
   - **In tiny dynamically linked binaries** such as `minimal-dynamic` (`2.0%` executable code), non-executable metadata and strings dominate even the slab union: `375 / 465` (`80.6%`) of slab-union occurrences contain no decoded REX prefix at all, and only `90 / 465` (`19.4%`) involve a decoded REX prefix.

All counts below are measured directly from the three binaries committed in this branch (`minimal-dynamic`, `minimal-static`, `minimal32`) using ELF section headers (`readelf -SW`) and full instruction disassembly (`objdump -d -w`).

---

## Methodology & Definitions

For a binary file of length `N` bytes, `visualize.py --mode 3d` scans all `N - 2` consecutive byte triplets `(b[i], b[i+1], b[i+2])` and plots each **unique** triplet `(x, y, z)` once (capped at `max_points = 100,000` highest-frequency unique triplets in the HTML output). Accordingly, we report three distinct counts:

- **Triplet occurrences**: total sliding-window positions (`N - 2`) matching a region predicate.
- **Unique triplets**: distinct `(x, y, z)` coordinates present in the file.
- **Plotted points**: unique triplets actually rendered in the generated HTML (`min(unique, 100,000)`).

We measure two geometric predicates separately:

- **Cube `[60–75]³`**: `60 <= x <= 75 and 60 <= y <= 75 and 60 <= z <= 75`.
- **Slab union (≥1 coord in `[60–75]`)**: `60 <= x <= 75 or 60 <= y <= 75 or 60 <= z <= 75`.

To distinguish **decoded REX prefixes** from **raw whole-file byte frequencies**, every executable section (`SHF_EXECINSTR`: `.init`, `.plt`, `.plt.got`, `.text`, `.fini`) in the x86-64 binaries is disassembled with `objdump -d -w` (`0` unparsed bytes or continuation lines). For each decoded instruction, legacy x86 prefixes (`0x26, 0x2E, 0x36, 0x3E, 0x64, 0x65, 0x66, 0x67, 0xF0, 0xF2, 0xF3`) are skipped; if the next byte is in `0x40–0x4F` and followed by an opcode byte, that exact file offset is classified as a **decoded REX prefix**. All other `0x40–0x4F` bytes—whether in non-executable sections/headers or inside instruction opcodes, ModRM/SIB bytes, displacements, or immediates—are counted as non-REX.

> **Note on byte range boundaries:** x86-64 REX prefixes span `0x40–0x4F` (`64–79`), so `0x4C–0x4F` (`76–79`, e.g., `REX.WR = 0x4C`) lie **outside** `[60–75]`. Likewise, in the 4-byte ELF magic `\x7fELF` (`0x7F 0x45 0x4C 0x46`), `'E'` (`69`) and `'F'` (`70`) are inside `[60–75]`, while `'L'` (`76`) is outside `[60–75]`—so the ELF magic contributes to the slab union, not to the `[60–75]³` cube.

---

## Experimental Measurements: Cube vs. Slab Union

### Overview Across Test Binaries

| Binary | Arch / Link | File Size | Triplet Occurrences (`N - 2`) | Unique Triplets | Plotted Points | Exec Code Share |
|--------|-------------|-----------|-------------------------------|-----------------|----------------|-----------------|
| `minimal-dynamic` | x86-64 / dynamic | 15,776 B | 15,774 | 1,387 | 1,387 | 320 B (2.03%) |
| `minimal-static` | x86-64 / static | 785,240 B | 785,238 | 150,370 | 100,000 | 513,560 B (65.40%) |
| `minimal32` | i386 / dynamic | 14,592 B | 14,590 | 1,417 | 1,417* | 409 B (2.80%) |

*\*`minimal-dynamic.html` and `minimal-static.html` are committed in this branch; `minimal32` has no generated `.html` file, and since `1,417 < 100,000` all unique triplets would be plotted without sampling.*

### Region 1: The 3D Cube `[60–75]³` (All 3 Coordinates in Range)

| Binary | Cube Occurrences (% of `N - 2`) | Unique Cube Triplets (% of unique) | Plotted Cube Points (% of plotted) | Cube Occurrences Involving ≥1 Decoded REX | Primary Sections Contributing to Cube |
|--------|---------------------------------|------------------------------------|------------------------------------|-------------------------------------------|---------------------------------------|
| `minimal-dynamic` | 6 (0.0380%) | 3 (0.2163%) | 3 (0.2163%) | 0 / 6 (0.0%) | `.dynstr` (2), `.strtab` (2), `.comment` (1), `.shstrtab` (1) |
| `minimal-static` | 347 (0.0442%) | 121 (0.0805%) | 67 (0.0670%) | 60 / 347 (17.3%) | `.rodata` (216), `.text` (69), `rodata.cst32` (30), `.strtab` (17), `.data.rel.ro` (10) |
| `minimal32` | 8 (0.0548%) | 3 (0.2117%) | 3 (0.2117%) | 0 / 8 (0.0%, i386 has no REX) | `.dynstr` (4), `.strtab` (2), `.comment` (1), `.shstrtab` (1) |

In `minimal-dynamic`, all 6 cube occurrences are ASCII substrings in non-executable sections: `IBC` (4×, from `GLIBC_2.2.5`/`GLIBC_2.34` in `.dynstr` and `.strtab`), `GCC` (1×, `.comment`), and `ABI` (1×, `.shstrtab`). In `minimal32`, cube occurrences actually *increase* from 6 to 8 because `.dynstr` contains `GLIBC_ABI_GNU_TLS` (contributing both `IBC` and `ABI`) in addition to `GLIBC_2.1.3` and `GLIBC_2.34`. Even in `minimal-static`, `.text` accounts for only `69 / 347` (`19.9%`) of cube occurrences, and `0` triplets anywhere contain two or three REX prefixes—all 60 REX-involving cube triplets pair a single REX byte with two non-REX instruction bytes (e.g., `48 3d 3f` from `cmp $0xc3f, %rax`).

### Region 2: Union of Three Coordinate Slabs (≥1 Coordinate in `[60–75]`)

| Binary | Slab Occurrences (% of `N - 2`) | Unique Slab Triplets (% of unique) | Plotted Slab Points (% of plotted) | Exclusively Decoded REX (`[60–75]`) | Mixed REX + Non-REX (`[60–75]`) | Exclusively Non-REX (`[60–75]`) | Unique Slab Points Seen with REX |
|--------|---------------------------------|------------------------------------|------------------------------------|-------------------------------------|---------------------------------|---------------------------------|----------------------------------|
| `minimal-dynamic` | 465 (2.95%) | 254 (18.31%) | 254 (18.31%) | 83 (17.8%) | 7 (1.5%) | 375 (80.6%) | 64 / 254 (25.2%) |
| `minimal-static` | 211,217 (26.90%) | 38,285 (25.46%) | 26,989 (26.99%) | 129,504 (61.3%) | 9,944 (4.7%) | 71,769 (34.0%) | 17,029 / 38,285 (44.5%) |
| `minimal32` | 335 (2.30%) | 173 (12.21%) | 173 (12.21%) | 0 (0.0%) | 0 (0.0%) | 335 (100.0%) | 0 / 173 (0.0%) |

This separation clarifies why the two regions behave differently:

- In **`minimal-static`** (large x86-64 code footprint), decoded REX prefixes in `[60–75]` are indeed the largest single contributor to the **slab union** (`61.3%` exclusively REX, `66.0%` including mixed REX/non-REX triplets), while still contributing only `17.3%` of occurrences in the **`[60–75]³` cube**.
- In **`minimal-dynamic`** (very small x86-64 code footprint), non-executable sections and headers dominate **both** the cube (`100%` non-REX) and the slab union (`80.6%` exclusively non-REX).

---

## Raw Byte Frequencies vs. Decoded REX Prefixes

Raw whole-file counts of bytes in `0x40–0x4F` cannot be treated as REX prefix counts because the same byte values appear in ASCII strings (`'@'`, `'A'–'O'`), ELF headers/offsets, symbol tables, relocations, and non-prefix instruction bytes (opcodes, ModRM, immediates, displacements).

### Breakdown of Raw `[60–75]` Bytes by Decoded Role

| Binary | Raw Bytes in `[60–75]` | Decoded REX in `[60–75]` (`0x40–0x4B`) | Non-REX Bytes in Decoded Exec Instructions (`[60–75]`) | Non-Executable Sections & Headers (`[60–75]`) |
|--------|------------------------|----------------------------------------|-------------------------------------------------------|----------------------------------------------|
| `minimal-dynamic` | 177 | 30 (16.9%) | 10 (5.6%) | 137 (77.4%) |
| `minimal-static` | 75,638 | 47,157 (62.3%) | 16,445 (21.7%) | 12,036 (15.9%) |
| `minimal32` | 134 | 0 (0.0%) | 0 (0.0%) | 134 (100.0%) |

### Sub-Range Breakdown (`[60–75]` and Neighboring REX `76–79`)

| Byte Range | Hex | `minimal-dynamic` Raw / Decoded REX | `minimal-static` Raw / Decoded REX | `minimal32` Raw / Decoded REX |
|------------|-----|-------------------------------------|------------------------------------|-------------------------------|
| 60–63 | `0x3C–0x3F` | 36 / 0 | 4,426 / 0 | 26 / 0 |
| 64 | `0x40` | 28 / 0 | 3,575 / 415 | 25 / 0 |
| 65–75 | `0x41–0x4B` | 113 / 30 | 67,637 / 46,742 | 83 / 0 |
| *76–79 (outside `[60–75]`)* | *`0x4C–0x4F`* | *30 / 0* | *14,130 / 9,348* | *34 / 0* |

### Selected Byte Values: Raw Whole-File Count vs. Decoded REX Count

| Byte | Meaning as REX (x86-64) | `minimal-dynamic` Raw / Decoded REX | `minimal-static` Raw / Decoded REX | `minimal32` Raw / Decoded REX |
|------|-------------------------|-------------------------------------|------------------------------------|-------------------------------|
| `0x48` (72) | `REX.W` | 31 / 28 | 31,571 / 29,337 | 2 / 0 |
| `0x40` (64) | `REX` (base) | 28 / 0 | 3,575 / 415 | 25 / 0 |
| `0x41` (65) | `REX.B` | 6 / 0 | 8,702 / 6,813 | 9 / 0 |
| `0x49` (73) | `REX.WB` | 14 / 1 | 7,389 / 6,220 | 15 / 0 |
| `0x44` (68) | `REX.R` | 11 / 0 | 5,686 / 2,512 | 5 / 0 |
| `0x45` (69) | `REX.RB` | 12 / 1 | 5,815 / 1,403 | 7 / 0 |
| `0x4C` (76)* | `REX.WR` | 8 / 0 | 8,503 / 7,174 | 10 / 0 |
| `0x4D` (77)* | `REX.WRB` | 12 / 0 | 3,308 / 2,021 | 12 / 0 |
| **Total `0x40–0x4F`** | **All REX values** | **171 / 30** | **85,342 / 56,505** | **142 / 0** |

*\*Outside the `[60–75]` range, included for completeness across the full `0x40–0x4F` REX range.*

In `minimal-dynamic`, **none** of the 28 raw `0x40` bytes and **none** of the 11 raw `0x44` bytes are decoded REX prefixes:
- The 28 raw `0x40` bytes come from `.symtab` (9), section headers (6), ELF header (4 — e.g. `e_ehsize = 64`, `e_phoff = 64`, `e_shentsize = 64`, and entry low byte `0x40`), program headers (3), `.rela.dyn` (2), `.strtab` (2), `.data` (1), and one ModRM byte in `.plt` (`0f 1f 40 00` = `nopl 0x0(%rax)`).
- Inside `minimal-dynamic`'s executable sections (`83` decoded instructions), only `30` bytes are decoded REX prefixes (`28× 0x48`, `1× 0x49`, `1× 0x45`), while `10` other `[60–75]` bytes are non-REX instruction bytes: ModRM `0x40` and `0x44` in multi-byte NOPs (`nopl`/`nopw`), ModRM `0x3D` in RIP-relative instructions (`lea`, `cmpb`, `cmpq`, `mov`), and immediate `0x3F` in `shr $0x3f, %rsi`.

---

## Instruction-Specific REX Requirements vs. Compiler Output

REX prefixes are **not** architecturally required by every x86-64 function or by RIP-relative addressing. It is important to separate **instruction-level encoding rules** from what GCC and glibc's CRT startup objects happened to emit in these specific builds:

1. **Operand-size rules (`REX.W = 0x48`):**
   - Many x86-64 ALU and `mov`/`lea` instructions default to 32-bit operand size and require `REX.W` only when operating on a 64-bit register (for example, `sub $0x8, %rsp` → `48 83 ec 08`, or `mov %rsp, %rbp` → `48 89 e5`).
   - By contrast, stack and control-flow instructions (`push`, `pop`, `call`, `ret`) already default to 64-bit operand size in 64-bit mode and need **no** REX prefix (`55` = `push %rbp`, `5d` = `pop %rbp`, `c3` = `ret`).

2. **Extended registers (`REX.R/X/B`):**
   - Needed only when an instruction accesses `r8–r15` (or byte registers `sil`, `dil`, `bpl`, `spl`). Functions using only `eax–edi` / `rax–rdi` do not need them.

3. **RIP-relative addressing does *not* require REX:**
   - RIP-relative addressing is a ModRM encoding (`mod=00, rm=101`) available without any REX prefix. `minimal-dynamic` itself contains several RIP-relative instructions with **zero REX bytes**:
     ```assembly
     1020: ff 35 a2 2f 00 00       push   0x2fa2(%rip)
     1026: ff 25 a4 2f 00 00       jmp    *0x2fa4(%rip)
     105f: ff 15 73 2f 00 00       call   *0x2f73(%rip)
     10e4: 80 3d 25 2f 00 00 00    cmpb   $0x0,0x2f25(%rip)
     110c: c6 05 fd 2e 00 00 01    movb   $0x1,0x2efd(%rip)
     ```
   - `lea 0xca(%rip), %rdi` (`48 8d 3d ca 00 00 00`) carries `0x48` because its destination is a 64-bit register (`%rdi`), not because it uses RIP-relative addressing.

4. **Functions and executables without REX prefixes:**
   - Even inside `minimal-dynamic`, `frame_dummy` (`f3 0f 1e fa; e9 77 ff ff ff`) uses **0 REX prefixes**.
   - In `minimal-dynamic`, `main` (`push %rbp; mov %rsp, %rbp; mov $0, %eax; pop %rbp; ret`) has a single `0x48` byte only because it was compiled unoptimized (`-O0`) with a frame pointer. Compiling `minimal.c` with `gcc -O2` emits a fully System V x86-64 ABI-compliant leaf function with **0 REX prefixes**:
     ```assembly
     <main>:
       31 c0    xor %eax,%eax
       c3       ret
     ```
   - A freestanding x86-64 Linux ELF binary (`_start: mov $60, %eax; xor %edi, %edi; syscall`, assembled/linked with `gcc -nostdlib -static -Wl,--build-id=none -s`, `8,536` bytes) executes cleanly (exit status `0`) with **0 REX prefixes** and **0 `[60–75]³` cube triplets** (leaving 61 slab-union occurrences from ELF headers/section headers and the `$0x3c` = `60` `SYS_exit` immediate).

In short, REX prefixes are **widespread in typical GCC/glibc x86-64 binaries**—especially in CRT startup routines (`_init`, `_start`, `register_tm_clones`, `deregister_tm_clones`) and general 64-bit pointer/register code—rather than architecturally mandatory for every function.

---

## Observed Comparison: `minimal-dynamic` (x86-64) vs. `minimal32` (i386)

Comparing `minimal-dynamic` and `minimal32` is an **observed cross-build comparison**, not an isolated measurement of REX overhead. Switching from ELF64 x86-64 to ELF32 i386 simultaneously changes:
- The ISA and instruction encodings (i386 has no REX prefixes, uses 32-bit registers/stack instructions and PIC thunks such as `__x86.get_pc_thunk.bx`; all four executable sections of `minimal32` happen to contain `0` bytes in `[60–75]`, vs. `30` decoded REX + `10` non-REX bytes in `minimal-dynamic`).
- ELF32 vs. ELF64 binary metadata (52-byte vs. 64-byte ELF header, `EM_386 = 0x03` vs. `EM_X86_64 = 0x3E`, program/section header entry sizes and counts, `.rel.dyn` vs. `.rela.dyn` relocation records, and different `.dynstr` symbol-version entries such as `GLIBC_ABI_GNU_TLS`).

### Metric-by-Metric Comparison (Count vs. Density)

| Region & Metric | `minimal-dynamic` (x86-64) | `minimal32` (i386) | Relative Change (`x86-64 → i386`) |
|-----------------|----------------------------|--------------------|-----------------------------------|
| **Slab union — occurrence count** | 465 | 335 | **-28.0%** (count) |
| **Slab union — occurrence density** (`occ / (N - 2)`) | 2.95% | 2.30% | **-22.1%** (relative density) |
| **Slab union — unique plotted points** | 254 (18.31% of 1,387) | 173 (12.21% of 1,417) | **-31.9%** count / **-33.3%** share |
| **Cube `[60–75]³` — occurrence count** | 6 | 8 | **+33.3%** (count) |
| **Cube `[60–75]³` — occurrence density** (`occ / (N - 2)`) | 0.0380% | 0.0548% | **+44.2%** (relative density) |
| **Cube `[60–75]³` — unique plotted points** | 3 (0.2163%) | 3 (0.2117%) | **0.0%** count |

Notice that:
- The `-22.1%` figure applies only to **slab-union triplet density** (`2.95% → 2.30%`); the **slab-union occurrence count** drops by `-28.0%` (`465 → 335`), and **unique slab points** drop by `-31.9%` (`254 → 173`).
- Meanwhile, **`[60–75]³` cube occurrences increase** (`6 → 8`, `+33.3%`), confirming that this cross-architecture comparison does not isolate REX overhead or prove a fixed remainder.

### Top Regions Contributing Raw `[60–75]` Bytes in the Two Dynamic Builds

| Region | `minimal-dynamic` (`[60–75]` bytes) | `minimal32` (`[60–75]` bytes) | Category |
|--------|-------------------------------------|-------------------------------|----------|
| `.strtab` | 44 | 39 | Optional/strippable toolchain symbol strings |
| `.text` + `.init` + `.plt*` + `.fini` | 40 (30 REX + 10 non-REX) | 0 | Executable machine code |
| `.symtab` | 16 | 12 | Optional/strippable static symbol table |
| `.dynstr` | 12 | 21 | Dynamic-linkage metadata (glibc version strings) |
| Program headers | 13 | 6 | Mandatory loader metadata |
| Section headers | 12 | 17 | Optional for execution (used by linkers/tools) |
| `.rela.dyn` / `.rel.dyn` | 9 | 8 | Dynamic-linkage relocations |
| ELF header | 7 | 3 | Mandatory ELF header (some fields build-dependent) |
| `.eh_frame` | 7 | 6 | Unwind metadata |

---

## Mandatory ELF Fields vs. Optional Toolchain & Linkage Metadata

The `[60–75]` bytes observed in `minimal-dynamic` and `minimal32` are **not** a lower bound imposed by the ELF specification. They combine three distinct categories:

1. **Mandatory ELF header / loader fields:**
   - Every ELF file begins with the magic `\x7fELF` (`0x7F 0x45 0x4C 0x46`), of which `'E'` (`69`) and `'F'` (`70`) fall in `[60–75]` (creating slab-union triplets, not cube triplets).
   - For ELF64 x86-64 specifically, fixed header fields also fall in `[60–75]`: `e_machine = EM_X86_64` (`0x3E = 62`) and `e_ehsize = 64` (`0x40`). (In ELF32 i386, `EM_386 = 0x03` and `e_ehsize = 52` are outside `[60–75]`.)

2. **Linkage-dependent metadata (not required by ELF):**
   - `.dynstr`, `.dynsym`, `.gnu.version_r`, and `.rela.dyn`/`.rel.dyn`—which introduce strings like `GLIBC_2.34` and `GLIBC_ABI_GNU_TLS`—are present only because these binaries are dynamically linked against glibc. Static or freestanding (`-nostdlib`) ELF executables do not require them.

3. **Optional / strippable toolchain metadata (not required for execution):**
   - `.symtab`, `.strtab`, `.comment` (`GCC: ...`), `.note.*`, and even section headers (`.shstrtab`) are emitted by GCC/binutils by default, but are not required by the Linux kernel to execute an ELF binary.

Running `strip --strip-all` on copies of the committed binaries removes `.symtab` and `.strtab` while preserving working executables (verified exit code `0`):

| Binary (after `strip --strip-all`) | Size | Cube `[60–75]³` Occurrences / Unique | Slab Union Occurrences (Density) | Unique Slab Points |
|------------------------------------|------|--------------------------------------|----------------------------------|--------------------|
| `minimal-dynamic` (unstripped → stripped) | 15,776 → 14,328 B | 6 → 4 occ / 3 → 3 uniq | 465 (2.95%) → 318 (2.22%) (**-31.6%** count) | 254 → 183 (**-28.0%**) |
| `minimal32` (unstripped → stripped) | 14,592 → 13,708 B | 8 → 6 occ / 3 → 3 uniq | 335 (2.30%) → 217 (1.58%) (**-35.2%** count) | 173 → 112 (**-35.3%**) |

---

## Conclusions

1. **Separate the cube from the slabs:** The `[60–75]³` cube (all 3 coordinates in range) and the `[60–75]` slab union (≥1 coordinate in range) are distinct geometric regions with different dominant causes.
2. **Cube `[60–75]³` is primarily non-code strings/data:** Across `minimal-dynamic` (`0%` REX), `minimal32` (`0%` REX), and `minimal-static` (`17.3%` involving 1 REX byte, `0%` all-REX), consecutive 3-byte sequences in `[60–75]` come overwhelmingly from ASCII strings and read-only data (`.rodata`, `.dynstr`, `.strtab`, `.comment`, `.shstrtab`).
3. **Slab union (`≥1` coord in `[60–75]`) scales with x86-64 code volume:** Decoded REX prefixes in `0x40–0x4B` account for `62.3%` of raw `[60–75]` bytes and touch `66.0%` of slab-union triplet occurrences in `minimal-static` (`65.4%` code), but only `16.9%` of raw `[60–75]` bytes and `19.4%` of slab-union occurrences in tiny `minimal-dynamic` (`2.0%` code).
4. **Neither REX prefixes nor glibc/symbol strings are format-wide absolutes:** Individual x86-64 functions (e.g., `-O2` `xor %eax,%eax; ret`, `frame_dummy`) and freestanding x86-64 ELF binaries need no REX prefixes, RIP-relative addressing does not require REX, and `.symtab`/`.strtab`/glibc version strings depend on stripping and linkage rather than ELF format mandates.
