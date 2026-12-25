# lexibit-runtime

The `runtime` crate of [LexiBit-Yomi](https://github.com/sizumita/lexibit-yomi) v0.1.1
(`dec1eee153dd7f4d9178674b88a3db9667156a59`) by sizumita, Apache-2.0 (`LICENSE`), without its web page and lock file.
`NOTICE.txt` says what its tables in `data/` and its models were made from.

One change: on aarch64, `src/network/simd.rs` is built for native targets too, with `src/network/neon.rs` giving its
WebAssembly operations on NEON. Readings and accents stay the same (checked on 496 sentences against `lexibit.wasm`);
on a Raspberry Pi 5 the median sentence takes 14 ms instead of 100 ms. Back to a dependency on LexiBit-Yomi itself if it
gets such kernels.
