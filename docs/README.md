# awhile documentation

| Document | What it covers |
|---|---|
| [API.md](./API.md) | Every public item with examples |
| [ARCHITECTURE.md](./ARCHITECTURE.md) | How the crate is built: the two layers, the parser, the formatter, the tests |
| [PLATFORM-NOTES.md](./PLATFORM-NOTES.md) | What differs by platform: the range and resolution of `SystemTime`, 32-bit, `no_std` |
| [PERFORMANCE.md](./PERFORMANCE.md) | Measured speed against humantime and against the previous version, and the method |
| [SECURITY.md](./SECURITY.md) | What the crate guarantees on hostile input, how it is checked, and how to report a problem |
| [release/](./release/) | The notes for each release |

The README has the [compatibility statement](../README.md#compatibility-with-humantime) and the
[migration guide](../README.md#migrating-from-humantime). Changes are in
[CHANGELOG.md](../CHANGELOG.md).
