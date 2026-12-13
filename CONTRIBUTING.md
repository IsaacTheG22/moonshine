# Contributing to Moonshine

Thanks for helping. Moonshine is GPL-3.0-or-later; by contributing you agree your work is released under that licence.

## Before you start
- Read [CONTENT_POLICY.md](CONTENT_POLICY.md). Never include game files, dumps, keys, saves, caches or captures from a game, in code, issues or PRs.
- Look for an existing issue or open one describing the problem or idea first for larger changes.

## Sign your work (DCO)
Every commit must carry a `Signed-off-by:` line, added with `git commit -s`. It certifies the [Developer Certificate of Origin](https://developercertificate.org/): you wrote the change or have the right to submit it under the project's licence.

## Building and testing
See the "Build from source" section of the README. Before opening a PR:
```
cargo fmt --all
cargo clippy --workspace
cargo test --workspace
```
Run the checks for crates you touched at least.

## Rendering, controls and performance changes
- Rendering: include before/after screenshots of a scene **you** can legally share only if they contain no game content; otherwise describe the scene and attach frame-time numbers or the layer's own debug output.
- Performance: report p50, p99, worst frame and stalls above 100 ms per minute, with GPU, CPU, driver and settings. We accept changes that improve stability, not only average fps.
- Controls: new defaults must work with no user setup; add a test for binding logic where possible.

## Using code from other projects
Only bring in code under a GPL-3.0-compatible licence. Keep the original copyright and licence notices, name the source and licence in the PR, and add it to [THIRD_PARTY.md](THIRD_PARTY.md) and the README credits. Do not copy code from projects with no licence.

## Style
Rust 2024 conventions as set in `rustfmt.toml`. Keep comments short and factual; explain why, not what.

## Conduct
Be respectful. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
