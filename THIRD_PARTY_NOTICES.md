# 第三方组件许可清单

本项目 `x-gitlab-tool` 以 Business Source License 1.1（BSL 1.1）发布，并包含下列第三方 Rust crate。
除本项目自身外，全部依赖均为宽松许可（MIT / Apache-2.0 / ISC / BSD / Zlib / Unicode / CDLA 等），
不存在仅以 GPL / AGPL / MPL 等 copyleft 许可提供的组件，因此可以随本项目以
BSL 或经作者书面商业授权的方式分发。

> 本文件为便于阅读的概览，统计表可能滞后。完整、可复现的逐组件清单由
> `scripts/generate-third-party-licenses.py` 生成到 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)
> （已包含 UI/GPUI 依赖），请以其为准。
> 各组件版权归其作者所有；逐组件的完整许可文本见
> [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)。
> 其中 5 个平台相关 crate 未随源码包附带 LICENSE 文件，已在该文件的缺失清单中逐一列出。

## 许可分布

| 许可表达式 | 组件数 |
| --- | --- |
| `MIT OR Apache-2.0` | 127 |
| `MIT` | 27 |
| `Unicode-3.0` | 18 |
| `Apache-2.0 OR MIT` | 11 |
| `Apache-2.0 OR ISC OR MIT` | 3 |
| `Unlicense/MIT` | 2 |
| `Unlicense OR MIT` | 2 |
| `ISC` | 2 |
| `Zlib OR Apache-2.0 OR MIT` | 1 |
| `MIT/Apache-2.0` | 1 |
| `MIT OR Apache-2.0 OR Zlib` | 1 |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 1 |
| `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)` | 1 |
| `ISC AND (Apache-2.0 OR ISC)` | 1 |
| `CDLA-Permissive-2.0` | 1 |
| `CC0-1.0 OR MIT-0 OR Apache-2.0` | 1 |
| `BSD-3-Clause` | 1 |
| `Apache-2.0/MIT` | 1 |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 1 |
| `Apache-2.0 AND ISC` | 1 |
| `Apache-2.0 / MIT` | 1 |
| `Apache-2.0` | 1 |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 1 |
| `(Apache-2.0 OR MIT) AND BSD-3-Clause` | 1 |

## 组件清单

| 组件 | 版本 | 许可 | 仓库 |
| --- | --- | --- | --- |
| `anstream` | 1.0.0 | MIT OR Apache-2.0 | [github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle` | 1.0.14 | MIT OR Apache-2.0 | [github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle-parse` | 1.0.0 | MIT OR Apache-2.0 | [github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle-query` | 1.1.4 | MIT OR Apache-2.0 | [github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle-wincon` | 3.0.10 | MIT OR Apache-2.0 | [github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `atomic-waker` | 1.1.2 | Apache-2.0 OR MIT | [github.com/smol-rs/atomic-waker](https://github.com/smol-rs/atomic-waker) |
| `autocfg` | 1.5.0 | Apache-2.0 OR MIT | [github.com/cuviper/autocfg](https://github.com/cuviper/autocfg) |
| `aws-lc-rs` | 1.19.0 | ISC AND (Apache-2.0 OR ISC) | [github.com/aws/aws-lc-rs](https://github.com/aws/aws-lc-rs) |
| `aws-lc-sys` | 0.47.0 | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) | [github.com/aws/aws-lc-rs](https://github.com/aws/aws-lc-rs) |
| `base64` | 0.23.1 | MIT OR Apache-2.0 | [github.com/marshallpierce/rust-base64](https://github.com/marshallpierce/rust-base64) |
| `bitflags` | 2.9.4 | MIT OR Apache-2.0 | [github.com/bitflags/bitflags](https://github.com/bitflags/bitflags) |
| `bumpalo` | 3.19.0 | MIT OR Apache-2.0 | [github.com/fitzgen/bumpalo](https://github.com/fitzgen/bumpalo) |
| `bytes` | 1.10.1 | MIT | [github.com/tokio-rs/bytes](https://github.com/tokio-rs/bytes) |
| `cc` | 1.11.2 | MIT OR Apache-2.0 | [github.com/rust-lang/cc-rs](https://github.com/rust-lang/cc-rs) |
| `cfg-if` | 1.0.3 | MIT OR Apache-2.0 | [github.com/rust-lang/cfg-if](https://github.com/rust-lang/cfg-if) |
| `cfg_aliases` | 0.2.2 | MIT | [github.com/katharostech/cfg_aliases](https://github.com/katharostech/cfg_aliases) |
| `chacha20` | 0.10.2 | MIT OR Apache-2.0 | [github.com/RustCrypto/stream-ciphers](https://github.com/RustCrypto/stream-ciphers) |
| `clap` | 4.6.9 | MIT OR Apache-2.0 | [github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `clap_builder` | 4.6.7 | MIT OR Apache-2.0 | [github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `clap_derive` | 4.6.9 | MIT OR Apache-2.0 | [github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `clap_lex` | 1.1.2 | MIT OR Apache-2.0 | [github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `cmake` | 0.1.58 | MIT OR Apache-2.0 | [github.com/rust-lang/cmake-rs](https://github.com/rust-lang/cmake-rs) |
| `colorchoice` | 1.0.4 | MIT OR Apache-2.0 | [github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `combine` | 4.6.9 | MIT | [github.com/Marwes/combine](https://github.com/Marwes/combine) |
| `core-foundation` | 0.9.4 | MIT OR Apache-2.0 | [github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `core-foundation` | 0.10.1 | MIT OR Apache-2.0 | [github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `core-foundation-sys` | 0.8.7 | MIT OR Apache-2.0 | [github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `cpufeatures` | 0.3.1 | MIT OR Apache-2.0 | [github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `displaydoc` | 0.2.5 | MIT OR Apache-2.0 | [github.com/yaahc/displaydoc](https://github.com/yaahc/displaydoc) |
| `dunce` | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 | [gitlab.com/kornelski/dunce](https://gitlab.com/kornelski/dunce) |
| `encoding_rs` | 0.8.35 | (Apache-2.0 OR MIT) AND BSD-3-Clause | [github.com/hsivonen/encoding_rs](https://github.com/hsivonen/encoding_rs) |
| `equivalent` | 1.0.2 | Apache-2.0 OR MIT | [github.com/indexmap-rs/equivalent](https://github.com/indexmap-rs/equivalent) |
| `find-msvc-tools` | 0.1.15 | MIT OR Apache-2.0 | [github.com/rust-lang/cc-rs](https://github.com/rust-lang/cc-rs) |
| `fnv` | 1.0.7 | Apache-2.0 / MIT | [github.com/servo/rust-fnv](https://github.com/servo/rust-fnv) |
| `form_urlencoded` | 1.2.2 | MIT OR Apache-2.0 | [github.com/servo/rust-url](https://github.com/servo/rust-url) |
| `fs_extra` | 1.3.0 | MIT | [github.com/webdesus/fs_extra](https://github.com/webdesus/fs_extra) |
| `futures-channel` | 0.3.31 | MIT OR Apache-2.0 | [github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-core` | 0.3.31 | MIT OR Apache-2.0 | [github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-io` | 0.3.31 | MIT OR Apache-2.0 | [github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-sink` | 0.3.31 | MIT OR Apache-2.0 | [github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-task` | 0.3.31 | MIT OR Apache-2.0 | [github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-util` | 0.3.31 | MIT OR Apache-2.0 | [github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `getrandom` | 0.2.17 | MIT OR Apache-2.0 | [github.com/rust-random/getrandom](https://github.com/rust-random/getrandom) |
| `getrandom` | 0.4.3 | MIT OR Apache-2.0 | [github.com/rust-random/getrandom](https://github.com/rust-random/getrandom) |
| `h2` | 0.4.20 | MIT | [github.com/hyperium/h2](https://github.com/hyperium/h2) |
| `hashbrown` | 0.15.5 | MIT OR Apache-2.0 | [github.com/rust-lang/hashbrown](https://github.com/rust-lang/hashbrown) |
| `heck` | 0.5.0 | MIT OR Apache-2.0 | [github.com/withoutboats/heck](https://github.com/withoutboats/heck) |
| `http` | 1.5.0 | MIT OR Apache-2.0 | [github.com/hyperium/http](https://github.com/hyperium/http) |
| `http-body` | 1.1.0 | MIT | [github.com/hyperium/http-body](https://github.com/hyperium/http-body) |
| `http-body-util` | 0.1.5 | MIT | [github.com/hyperium/http-body](https://github.com/hyperium/http-body) |
| `httparse` | 1.10.1 | MIT OR Apache-2.0 | [github.com/seanmonstar/httparse](https://github.com/seanmonstar/httparse) |
| `hyper` | 1.12.0 | MIT | [github.com/hyperium/hyper](https://github.com/hyperium/hyper) |
| `hyper-rustls` | 0.27.10 | Apache-2.0 OR ISC OR MIT | [github.com/rustls/hyper-rustls](https://github.com/rustls/hyper-rustls) |
| `hyper-util` | 0.1.21 | MIT | [github.com/hyperium/hyper-util](https://github.com/hyperium/hyper-util) |
| `icu_collections` | 2.0.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_locale_core` | 2.0.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_normalizer` | 2.0.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_normalizer_data` | 2.0.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_properties` | 2.0.1 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_properties_data` | 2.0.1 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_provider` | 2.0.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `idna` | 1.1.0 | MIT OR Apache-2.0 | [github.com/servo/rust-url/](https://github.com/servo/rust-url/) |
| `idna_adapter` | 1.2.1 | Apache-2.0 OR MIT | [github.com/hsivonen/idna_adapter](https://github.com/hsivonen/idna_adapter) |
| `indexmap` | 2.11.0 | Apache-2.0 OR MIT | [github.com/indexmap-rs/indexmap](https://github.com/indexmap-rs/indexmap) |
| `ipnet` | 2.11.0 | MIT OR Apache-2.0 | [github.com/krisprice/ipnet](https://github.com/krisprice/ipnet) |
| `is_terminal_polyfill` | 1.70.1 | MIT OR Apache-2.0 | [github.com/polyfill-rs/is_terminal_polyfill](https://github.com/polyfill-rs/is_terminal_polyfill) |
| `itoa` | 1.0.15 | MIT OR Apache-2.0 | [github.com/dtolnay/itoa](https://github.com/dtolnay/itoa) |
| `jni` | 0.22.4 | MIT OR Apache-2.0 | [github.com/jni-rs/jni-rs](https://github.com/jni-rs/jni-rs) |
| `jni-macros` | 0.22.4 | MIT OR Apache-2.0 | [github.com/jni-rs/jni-rs](https://github.com/jni-rs/jni-rs) |
| `jni-sys` | 0.4.1 | MIT OR Apache-2.0 | [github.com/jni-rs/jni-sys](https://github.com/jni-rs/jni-sys) |
| `jni-sys-macros` | 0.4.1 | MIT OR Apache-2.0 | [github.com/jni-rs/jni-sys](https://github.com/jni-rs/jni-sys) |
| `jobserver` | 0.1.35 | MIT OR Apache-2.0 | [github.com/rust-lang/jobserver-rs](https://github.com/rust-lang/jobserver-rs) |
| `js-sys` | 0.3.78 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys) |
| `libc` | 0.2.191 | MIT OR Apache-2.0 | [github.com/rust-lang/libc](https://github.com/rust-lang/libc) |
| `litemap` | 0.8.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `lock_api` | 0.4.13 | MIT OR Apache-2.0 | [github.com/Amanieu/parking_lot](https://github.com/Amanieu/parking_lot) |
| `log` | 0.4.28 | MIT OR Apache-2.0 | [github.com/rust-lang/log](https://github.com/rust-lang/log) |
| `lru-slab` | 0.1.3 | MIT OR Apache-2.0 OR Zlib | [github.com/Ralith/lru-slab](https://github.com/Ralith/lru-slab) |
| `memchr` | 2.7.5 | Unlicense OR MIT | [github.com/BurntSushi/memchr](https://github.com/BurntSushi/memchr) |
| `mime` | 0.3.17 | MIT OR Apache-2.0 | [github.com/hyperium/mime](https://github.com/hyperium/mime) |
| `mio` | 1.2.5 | MIT | [github.com/tokio-rs/mio](https://github.com/tokio-rs/mio) |
| `once_cell` | 1.21.3 | MIT OR Apache-2.0 | [github.com/matklad/once_cell](https://github.com/matklad/once_cell) |
| `once_cell_polyfill` | 1.70.1 | MIT OR Apache-2.0 | [github.com/polyfill-rs/once_cell_polyfill](https://github.com/polyfill-rs/once_cell_polyfill) |
| `openssl-probe` | 0.2.2 | MIT OR Apache-2.0 | [github.com/rustls/openssl-probe](https://github.com/rustls/openssl-probe) |
| `parking_lot` | 0.12.4 | MIT OR Apache-2.0 | [github.com/Amanieu/parking_lot](https://github.com/Amanieu/parking_lot) |
| `parking_lot_core` | 0.9.11 | MIT OR Apache-2.0 | [github.com/Amanieu/parking_lot](https://github.com/Amanieu/parking_lot) |
| `percent-encoding` | 2.3.2 | MIT OR Apache-2.0 | [github.com/servo/rust-url/](https://github.com/servo/rust-url/) |
| `pin-project-lite` | 0.2.16 | Apache-2.0 OR MIT | [github.com/taiki-e/pin-project-lite](https://github.com/taiki-e/pin-project-lite) |
| `pin-utils` | 0.1.0 | MIT OR Apache-2.0 | [github.com/rust-lang-nursery/pin-utils](https://github.com/rust-lang-nursery/pin-utils) |
| `pkg-config` | 0.3.32 | MIT OR Apache-2.0 | [github.com/rust-lang/pkg-config-rs](https://github.com/rust-lang/pkg-config-rs) |
| `potential_utf` | 0.1.3 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | [github.com/dtolnay/proc-macro2](https://github.com/dtolnay/proc-macro2) |
| `quinn` | 0.11.12 | MIT OR Apache-2.0 | [github.com/quinn-rs/quinn](https://github.com/quinn-rs/quinn) |
| `quinn-proto` | 0.11.19 | MIT OR Apache-2.0 | [github.com/quinn-rs/quinn](https://github.com/quinn-rs/quinn) |
| `quinn-udp` | 0.5.16 | MIT OR Apache-2.0 | [github.com/quinn-rs/quinn](https://github.com/quinn-rs/quinn) |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | [github.com/dtolnay/quote](https://github.com/dtolnay/quote) |
| `r-efi` | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | [github.com/r-efi/r-efi](https://github.com/r-efi/r-efi) |
| `rand` | 0.10.4 | MIT OR Apache-2.0 | [github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand_core` | 0.10.1 | MIT OR Apache-2.0 | [github.com/rust-random/rand_core](https://github.com/rust-random/rand_core) |
| `rand_pcg` | 0.10.3 | MIT OR Apache-2.0 | [github.com/rust-random/rngs](https://github.com/rust-random/rngs) |
| `redox_syscall` | 0.5.17 | MIT | [gitlab.redox-os.org/redox-os/syscall](https://gitlab.redox-os.org/redox-os/syscall) |
| `reqwest` | 0.13.5 | MIT OR Apache-2.0 | [github.com/seanmonstar/reqwest](https://github.com/seanmonstar/reqwest) |
| `ring` | 0.17.14 | Apache-2.0 AND ISC | [github.com/briansmith/ring](https://github.com/briansmith/ring) |
| `rustc-hash` | 2.1.3 | Apache-2.0 OR MIT | [github.com/rust-lang/rustc-hash](https://github.com/rust-lang/rustc-hash) |
| `rustc_version` | 0.4.1 | MIT OR Apache-2.0 | [github.com/djc/rustc-version-rs](https://github.com/djc/rustc-version-rs) |
| `rustls` | 0.23.46 | Apache-2.0 OR ISC OR MIT | [github.com/rustls/rustls](https://github.com/rustls/rustls) |
| `rustls-native-certs` | 0.8.5 | Apache-2.0 OR ISC OR MIT | [github.com/rustls/rustls-native-certs](https://github.com/rustls/rustls-native-certs) |
| `rustls-pki-types` | 1.16.0 | MIT OR Apache-2.0 | [github.com/rustls/pki-types](https://github.com/rustls/pki-types) |
| `rustls-platform-verifier` | 0.7.1 | MIT OR Apache-2.0 | [github.com/rustls/rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier) |
| `rustls-platform-verifier-android` | 0.2.0 | MIT OR Apache-2.0 | [github.com/rustls/rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier) |
| `rustls-webpki` | 0.103.17 | ISC | [github.com/rustls/webpki](https://github.com/rustls/webpki) |
| `rustversion` | 1.0.22 | MIT OR Apache-2.0 | [github.com/dtolnay/rustversion](https://github.com/dtolnay/rustversion) |
| `same-file` | 1.0.6 | Unlicense/MIT | [github.com/BurntSushi/same-file](https://github.com/BurntSushi/same-file) |
| `schannel` | 0.1.27 | MIT | [github.com/steffengy/schannel-rs](https://github.com/steffengy/schannel-rs) |
| `scopeguard` | 1.2.0 | MIT OR Apache-2.0 | [github.com/bluss/scopeguard](https://github.com/bluss/scopeguard) |
| `security-framework` | 3.5.1 | MIT OR Apache-2.0 | [github.com/kornelski/rust-security-framework](https://github.com/kornelski/rust-security-framework) |
| `security-framework-sys` | 2.15.0 | MIT OR Apache-2.0 | [github.com/kornelski/rust-security-framework](https://github.com/kornelski/rust-security-framework) |
| `semver` | 1.0.28 | MIT OR Apache-2.0 | [github.com/dtolnay/semver](https://github.com/dtolnay/semver) |
| `serde` | 1.0.229 | MIT OR Apache-2.0 | [github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_core` | 1.0.229 | MIT OR Apache-2.0 | [github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_derive` | 1.0.229 | MIT OR Apache-2.0 | [github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_json` | 1.0.154 | MIT OR Apache-2.0 | [github.com/serde-rs/json](https://github.com/serde-rs/json) |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 | [github.com/comex/rust-shlex](https://github.com/comex/rust-shlex) |
| `signal-hook-registry` | 1.4.6 | Apache-2.0/MIT | [github.com/vorner/signal-hook](https://github.com/vorner/signal-hook) |
| `simd_cesu8` | 1.2.0 | Apache-2.0 OR MIT | [github.com/seancroach/simd_cesu8](https://github.com/seancroach/simd_cesu8) |
| `simdutf8` | 0.1.5 | MIT OR Apache-2.0 | [github.com/rusticstuff/simdutf8](https://github.com/rusticstuff/simdutf8) |
| `slab` | 0.4.11 | MIT | [github.com/tokio-rs/slab](https://github.com/tokio-rs/slab) |
| `smallvec` | 1.15.1 | MIT OR Apache-2.0 | [github.com/servo/rust-smallvec](https://github.com/servo/rust-smallvec) |
| `socket2` | 0.6.5 | MIT OR Apache-2.0 | [github.com/rust-lang/socket2](https://github.com/rust-lang/socket2) |
| `stable_deref_trait` | 1.2.0 | MIT/Apache-2.0 | [github.com/storyyeller/stable_deref_trait](https://github.com/storyyeller/stable_deref_trait) |
| `strsim` | 0.11.1 | MIT | [github.com/rapidfuzz/strsim-rs](https://github.com/rapidfuzz/strsim-rs) |
| `subtle` | 2.6.1 | BSD-3-Clause | [github.com/dalek-cryptography/subtle](https://github.com/dalek-cryptography/subtle) |
| `syn` | 2.0.106 | MIT OR Apache-2.0 | [github.com/dtolnay/syn](https://github.com/dtolnay/syn) |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | [github.com/dtolnay/syn](https://github.com/dtolnay/syn) |
| `sync_wrapper` | 1.0.2 | Apache-2.0 | [github.com/Actyx/sync_wrapper](https://github.com/Actyx/sync_wrapper) |
| `synstructure` | 0.13.2 | MIT | [github.com/mystor/synstructure](https://github.com/mystor/synstructure) |
| `system-configuration` | 0.7.0 | MIT OR Apache-2.0 | [github.com/mullvad/system-configuration-rs](https://github.com/mullvad/system-configuration-rs) |
| `system-configuration-sys` | 0.6.0 | MIT OR Apache-2.0 | [github.com/mullvad/system-configuration-rs](https://github.com/mullvad/system-configuration-rs) |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 | [github.com/dtolnay/thiserror](https://github.com/dtolnay/thiserror) |
| `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 | [github.com/dtolnay/thiserror](https://github.com/dtolnay/thiserror) |
| `tinystr` | 0.8.1 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `tinyvec` | 1.13.3 | Zlib OR Apache-2.0 OR MIT | [github.com/Lokathor/tinyvec](https://github.com/Lokathor/tinyvec) |
| `tokio` | 1.54.1 | MIT | [github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `tokio-macros` | 2.7.2 | MIT | [github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `tokio-rustls` | 0.26.6 | MIT OR Apache-2.0 | [github.com/rustls/tokio-rustls](https://github.com/rustls/tokio-rustls) |
| `tokio-util` | 0.7.16 | MIT | [github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `tower` | 0.5.3 | MIT | [github.com/tower-rs/tower](https://github.com/tower-rs/tower) |
| `tower-http` | 0.6.11 | MIT | [github.com/tower-rs/tower-http](https://github.com/tower-rs/tower-http) |
| `tower-layer` | 0.3.3 | MIT | [github.com/tower-rs/tower](https://github.com/tower-rs/tower) |
| `tower-service` | 0.3.3 | MIT | [github.com/tower-rs/tower](https://github.com/tower-rs/tower) |
| `tracing` | 0.1.41 | MIT | [github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `tracing-core` | 0.1.34 | MIT | [github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `try-lock` | 0.2.5 | MIT | [github.com/seanmonstar/try-lock](https://github.com/seanmonstar/try-lock) |
| `unicode-ident` | 1.0.18 | (MIT OR Apache-2.0) AND Unicode-3.0 | [github.com/dtolnay/unicode-ident](https://github.com/dtolnay/unicode-ident) |
| `untrusted` | 0.9.0 | ISC | [github.com/briansmith/untrusted](https://github.com/briansmith/untrusted) |
| `url` | 2.5.7 | MIT OR Apache-2.0 | [github.com/servo/rust-url](https://github.com/servo/rust-url) |
| `utf8_iter` | 1.0.4 | Apache-2.0 OR MIT | [github.com/hsivonen/utf8_iter](https://github.com/hsivonen/utf8_iter) |
| `utf8parse` | 0.2.2 | Apache-2.0 OR MIT | [github.com/alacritty/vte](https://github.com/alacritty/vte) |
| `walkdir` | 2.5.0 | Unlicense/MIT | [github.com/BurntSushi/walkdir](https://github.com/BurntSushi/walkdir) |
| `want` | 0.3.2 | MIT | [github.com/seanmonstar/want](https://github.com/seanmonstar/want) |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [github.com/bytecodealliance/wasi](https://github.com/bytecodealliance/wasi) |
| `wasm-bindgen` | 0.2.101 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) |
| `wasm-bindgen-backend` | 0.2.101 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/backend](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/backend) |
| `wasm-bindgen-futures` | 0.4.51 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures) |
| `wasm-bindgen-macro` | 0.2.101 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro) |
| `wasm-bindgen-macro-support` | 0.2.101 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro-support](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro-support) |
| `wasm-bindgen-shared` | 0.2.101 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared) |
| `web-sys` | 0.3.78 | MIT OR Apache-2.0 | [github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys) |
| `web-time` | 1.1.0 | MIT OR Apache-2.0 | [github.com/daxpedda/web-time](https://github.com/daxpedda/web-time) |
| `webpki-root-certs` | 1.0.12 | CDLA-Permissive-2.0 | [github.com/rustls/webpki-roots](https://github.com/rustls/webpki-roots) |
| `winapi-util` | 0.1.11 | Unlicense OR MIT | [github.com/BurntSushi/winapi-util](https://github.com/BurntSushi/winapi-util) |
| `windows-link` | 0.1.3 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-link` | 0.2.1 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-registry` | 0.6.1 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-result` | 0.4.1 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-strings` | 0.5.1 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | 0.52.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | 0.59.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | 0.60.2 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | 0.61.2 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-targets` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-targets` | 0.53.3 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_aarch64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_aarch64_gnullvm` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_aarch64_msvc` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_aarch64_msvc` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_gnu` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_gnu` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_gnullvm` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_msvc` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_msvc` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_gnu` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_gnu` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_gnullvm` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_msvc` | 0.52.6 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_msvc` | 0.53.0 | MIT OR Apache-2.0 | [github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `writeable` | 0.6.1 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `yoke` | 0.8.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `yoke-derive` | 0.8.0 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerofrom` | 0.1.6 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerofrom-derive` | 0.1.6 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zeroize` | 1.9.2 | Apache-2.0 OR MIT | [github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `zerotrie` | 0.2.2 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerovec` | 0.11.4 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerovec-derive` | 0.11.1 | Unicode-3.0 | [github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zmij` | 1.0.23 | MIT | [github.com/dtolnay/zmij](https://github.com/dtolnay/zmij) |

## 合规说明

- MIT、Apache-2.0、BSD、ISC 等许可要求在分发副本时保留版权声明与许可声明。
  发布二进制包时应随包附带本文件、`THIRD_PARTY_LICENSES.md` 与 `LICENSE`；
  `cargo-dist` 配置已包含这些文件。
- `THIRD_PARTY_LICENSES.md` 收录各组件随包附带的完整许可文本，由
  `scripts/generate-third-party-licenses.py` 生成。
- Apache-2.0 组件如自带 `NOTICE` 文件，分发时应一并保留，具体以各组件仓库为准。
- `r-efi` 采用 `MIT OR Apache-2.0 OR LGPL-2.1-or-later` 三选一，本项目按 MIT/Apache-2.0
  使用，不触发 LGPL 义务。
- `webpki-root-certs` 采用 `CDLA-Permissive-2.0`，属于宽松数据许可，可商用。
- 依赖变更后应重新生成本清单，确保版本与许可信息同步。
