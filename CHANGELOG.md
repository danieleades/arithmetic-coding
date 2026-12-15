# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0](https://github.com/danieleades/arithmetic-coding/compare/arithmetic-coding-v0.5.0...arithmetic-coding-v0.6.0) - 2026-12-15

### Added

- [**breaking**] unify sequence coding and fix Order1 message starts ([#146](https://github.com/danieleades/arithmetic-coding/pull/146))
- [**breaking**] name Fenwick models Order0 and Order1 and re-export them behind `fenwick` ([#141](https://github.com/danieleades/arithmetic-coding/pull/141))
- [**breaking**] validate uniform and seeded Fenwick models ([#138](https://github.com/danieleades/arithmetic-coding/pull/138))
- [**breaking**] replace chain with scoped sequences and add one-shot fields ([#137](https://github.com/danieleades/arithmetic-coding/pull/137))
- bind a borrowed or owned model to an arithmetic stream ([#136](https://github.com/danieleades/arithmetic-coding/pull/136))
- [**breaking**] return precision errors before coding ([#134](https://github.com/danieleades/arithmetic-coding/pull/134))
- [**breaking**] return the bit writer from finish and skip unnecessary termination bits ([#130](https://github.com/danieleades/arithmetic-coding/pull/130))

### Other

- check docs and inherit workspace lints in fenwick-model ([#145](https://github.com/danieleades/arithmetic-coding/pull/145))
- *(deps)* bump actions-rs-plus/clippy-check from 2.8.0 to 2.8.1 ([#129](https://github.com/danieleades/arithmetic-coding/pull/129))
- *(deps)* bump criterion from 0.7.0 to 0.8.2 ([#144](https://github.com/danieleades/arithmetic-coding/pull/144))
- Encode isolated buffers with compact finalisation and bound decoded output ([#143](https://github.com/danieleades/arithmetic-coding/pull/143))
- Report deferred bit counter overflow before it corrupts the stream ([#135](https://github.com/danieleades/arithmetic-coding/pull/135))
- repair workspace rustdoc links and clarify one-shot models ([#133](https://github.com/danieleades/arithmetic-coding/pull/133))
- *(deps)* update serde_json to 1.0.157 for cargo-deny ([#131](https://github.com/danieleades/arithmetic-coding/pull/131))
- *(deps)* bump test-case ([#128](https://github.com/danieleades/arithmetic-coding/pull/128))
- *(deps)* bump actions-rs-plus/clippy-check from 2.7.1 to 2.8.0 ([#127](https://github.com/danieleades/arithmetic-coding/pull/127))
- *(deps)* bump thiserror ([#126](https://github.com/danieleades/arithmetic-coding/pull/126))
- *(deps)* bump test-case from 3.3.1 to 3.4.0 ([#125](https://github.com/danieleades/arithmetic-coding/pull/125))
- *(deps)* bump codecov/codecov-action from 6 to 7 ([#116](https://github.com/danieleades/arithmetic-coding/pull/116))
- *(deps)* bump thiserror ([#123](https://github.com/danieleades/arithmetic-coding/pull/123))
- *(deps)* bump actions/checkout from 6 to 7 ([#117](https://github.com/danieleades/arithmetic-coding/pull/117))
- *(deps)* bump actions-rs-plus/clippy-check from 2.7.0 to 2.7.1 ([#122](https://github.com/danieleades/arithmetic-coding/pull/122))
- *(deps)* bump thiserror in the patch-updates group ([#121](https://github.com/danieleades/arithmetic-coding/pull/121))
- *(deps)* bump actions-rs-plus/clippy-check from 2 to 2.7 ([#120](https://github.com/danieleades/arithmetic-coding/pull/120))

## [0.5.0](https://github.com/danieleades/arithmetic-coding/compare/arithmetic-coding-v0.4.0...arithmetic-coding-v0.5.0) - 2025-03-11

### Added

- [**breaking**] make 'flush' method on encoder consume self ([#79](https://github.com/danieleades/arithmetic-coding/pull/79))
- assert the chosen precision is valid when calling 'chain' in debug builds ([#80](https://github.com/danieleades/arithmetic-coding/pull/80))

### Other

- *(docs)* update CI badge in readme ([#75](https://github.com/danieleades/arithmetic-coding/pull/75))
- *(lints)* count string characters directly ([#74](https://github.com/danieleades/arithmetic-coding/pull/74))
- *(deps)* commit lock file to VCS ([#73](https://github.com/danieleades/arithmetic-coding/pull/73))
- *(deps)* update thiserror requirement from 1.0.30 to 2.0.3 ([#70](https://github.com/danieleades/arithmetic-coding/pull/70))
- *(deps)* bump codecov/codecov-action from 4 to 5 ([#71](https://github.com/danieleades/arithmetic-coding/pull/71))

## [0.4.0](https://github.com/danieleades/arithmetic-coding/compare/arithmetic-coding-v0.3.1...arithmetic-coding-v0.4.0) - 2024-09-12

### Added

- [**breaking**] Allow compiling with stable toolchain ([#64](https://github.com/danieleades/arithmetic-coding/pull/64))

### Other

- *(tests)* Allow compiling examples and tests with stable toolchain ([#63](https://github.com/danieleades/arithmetic-coding/pull/63))
- *(lints)* address clippy lint errors related to doc comments ([#65](https://github.com/danieleades/arithmetic-coding/pull/65))
- update dependabot config ([#62](https://github.com/danieleades/arithmetic-coding/pull/62))
- *(ci)* add cargo-deny check ([#60](https://github.com/danieleades/arithmetic-coding/pull/60))
- fix some documentation comments ([#52](https://github.com/danieleades/arithmetic-coding/pull/52))
- de-duplicate 'state' code ([#57](https://github.com/danieleades/arithmetic-coding/pull/57))
- *(ci)* add auto-release workflow ([#58](https://github.com/danieleades/arithmetic-coding/pull/58))
- address clippy lints ([#55](https://github.com/danieleades/arithmetic-coding/pull/55))
- add codecov token to CI ([#56](https://github.com/danieleades/arithmetic-coding/pull/56))
- Bump codecov/codecov-action from 3 to 4 ([#54](https://github.com/danieleades/arithmetic-coding/pull/54))
- Update bitstream-io requirement from 1.2.0 to 2.0.0 ([#53](https://github.com/danieleades/arithmetic-coding/pull/53))
- address all warnings ([#51](https://github.com/danieleades/arithmetic-coding/pull/51))
- update clippy job ([#50](https://github.com/danieleades/arithmetic-coding/pull/50))
- use newer cargo workspace features ([#49](https://github.com/danieleades/arithmetic-coding/pull/49))
- Bump actions/checkout from 3 to 4 ([#47](https://github.com/danieleades/arithmetic-coding/pull/47))
- Update criterion requirement from 0.4.0 to 0.5.1 ([#46](https://github.com/danieleades/arithmetic-coding/pull/46))
- add funding info ([#44](https://github.com/danieleades/arithmetic-coding/pull/44))
- update CI ([#42](https://github.com/danieleades/arithmetic-coding/pull/42))
- implement 'BitStore' for usize ([#41](https://github.com/danieleades/arithmetic-coding/pull/41))
- Update test-case requirement from 2.0.2 to 3.0.0 ([#40](https://github.com/danieleades/arithmetic-coding/pull/40))
- tidy and update ([#39](https://github.com/danieleades/arithmetic-coding/pull/39))
- Update fenwick requirement from 1.0.0 to 2.0.0 ([#38](https://github.com/danieleades/arithmetic-coding/pull/38))
- Update criterion requirement from 0.3.5 to 0.4.0 ([#37](https://github.com/danieleades/arithmetic-coding/pull/37))
