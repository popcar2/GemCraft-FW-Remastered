# Third-party licenses

The main components:

| Component | Used for | License |
|-----------|----------|---------|
| [Ruffle](https://github.com/ruffle-rs/ruffle) (`swf` crate, pinned rev `37482e35`), and algorithms ported from Ruffle's source | SWF/ABC parsing; reference behaviour for Flash APIs (frame phases, width/height setters, Flash's un-premultiply table) | MIT or Apache-2.0 (used under MIT, notice in `LICENSE`) |
| [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift) | Native code generation in the recompiler | Apache-2.0 WITH LLVM-exception |
| [miniquad](https://github.com/not-fl3/miniquad) (patched copy in `vendor/miniquad`) | Window, input and OpenGL | MIT or Apache-2.0 |
| [cpal](https://github.com/RustAudio/cpal) | Sound output | Apache-2.0 |
| [nanomp3](https://crates.io/crates/nanomp3) | Decoding the game's MP3 sounds | MIT or Apache-2.0 |
| [zune-jpeg](https://github.com/etemesi254/zune-image) | Decoding the game's JPEG images | MIT or Apache-2.0 or Zlib |
| [h263-rs](https://github.com/ruffle-rs/h263-rs) | Decoding the game's video clips | MIT or Apache-2.0 |
| [mimalloc](https://github.com/microsoft/mimalloc) | Memory allocation | MIT |

Every Rust crate the Linux and Windows builds use (some only while building):

| Crate | Version | License |
|-------|---------|---------|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| allocator-api2 | 0.2.22 | MIT OR Apache-2.0 |
| alsa | 0.9.1 | Apache-2.0 OR MIT |
| alsa-sys | 0.3.1 | MIT |
| arbitrary | 1.5.0 | MIT OR Apache-2.0 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| bitstream-io | 4.10.0 | MIT OR Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 |
| byteorder | 1.5.1 | Unlicense OR MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| core_detect | 1.0.0 | MIT OR Apache-2.0 |
| cpal | 0.16.0 | Apache-2.0 |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| cranelift-assembler-x64 | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-bforest | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-bitset | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-codegen | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-codegen-shared | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-control | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-entity | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| cranelift-frontend | 0.138.1 | Apache-2.0 WITH LLVM-exception |
| crc | 3.4.0 | MIT OR Apache-2.0 |
| crc-catalog | 2.5.0 | MIT OR Apache-2.0 |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| dasp_sample | 0.11.0 | MIT OR Apache-2.0 |
| deranged | 0.5.9 | MIT OR Apache-2.0 |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| enum-map | 2.7.3 | MIT OR Apache-2.0 |
| enum-map-derive | 0.17.0 | MIT OR Apache-2.0 |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| fnv | 1.0.7 | Apache-2.0  OR  MIT |
| foldhash | 0.2.0 | Zlib |
| generic-array | 0.14.7 | MIT |
| gimli | 0.33.0 | MIT OR Apache-2.0 |
| h263-rs | 0.1.0 | MIT OR Apache-2.0 |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| libm | 0.2.16 | MIT |
| libmimalloc-sys | 0.1.49 | MIT |
| log | 0.4.35 | MIT OR Apache-2.0 |
| lzma-rs | 0.3.0 | MIT |
| memchr | 2.8.4 | Unlicense OR MIT |
| mimalloc | 0.1.52 | MIT |
| miniquad | 0.4.11 | MIT OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| multiversion_no_op | 1.0.0 | Apache-2.0 OR MIT |
| nanomp3 | 0.2.0 | MIT OR Apache-2.0 |
| nanomp3-core | 0.2.0 | MIT OR Apache-2.0 |
| no_std_io2 | 0.9.4 | Apache-2.0 OR MIT |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 |
| num-conv | 0.2.2 | MIT OR Apache-2.0 |
| num-derive | 0.4.2 | MIT OR Apache-2.0 |
| num-integer | 0.1.47 | MIT OR Apache-2.0 |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| regalloc2 | 0.15.4 | Apache-2.0 WITH LLVM-exception |
| region | 4.0.2 | MIT |
| rustc-hash | 2.1.4 | Apache-2.0 OR MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | MIT |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 |
| simple_asn1 | 0.6.4 | ISC |
| smallvec | 1.16.6 | MIT OR Apache-2.0 |
| swf | 0.4.0 | MIT OR Apache-2.0 |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| target-lexicon | 0.13.6 | Apache-2.0 WITH LLVM-exception |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| time | 0.3.55 | MIT OR Apache-2.0 |
| time-core | 0.1.9 | MIT OR Apache-2.0 |
| time-macros | 0.2.32 | MIT OR Apache-2.0 |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| wasmtime-internal-core | 51.0.1 | Apache-2.0 WITH LLVM-exception |
| winapi | 0.3.9 | MIT OR Apache-2.0 |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | MIT OR Apache-2.0 |
| windows | 0.54.0 | MIT OR Apache-2.0 |
| windows-core | 0.54.0 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-result | 0.1.2 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 |
| zune-core | 0.5.4 | MIT OR Apache-2.0 OR Zlib |
| zune-jpeg | 0.5.15 | MIT OR Apache-2.0 OR Zlib |
