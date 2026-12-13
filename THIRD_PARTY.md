# Third-party software

## Bundled source
| Component | Location | Licence |
|---|---|---|
| libdeflate 1.27 | `third-party/libdeflate-1.27` | MIT |
| Opus 1.5.2 | `third-party/opus-1.5.2` | BSD-3-Clause |
| D3D12 Memory Allocator | `crates/larp-gpu/d3d12ma` | MIT |
| VI-Ultrawide (outcome) | `crates/larp-ultrawide` | see `crates/larp-ultrawide/CREDITS.txt` |

Each directory keeps its own licence file; check it before reuse.

## Downloaded by the user, not redistributed here
NVIDIA DLSS / Streamline / Reflex, AMD FidelityFX, Intel XeSS, SDL3, the Microsoft Direct3D 12 Agility SDK and the Universal MFG-Unlocker are fetched from their publishers (with pinned SHA-256 checks) under the publishers' own licences. They are not stored in this repository.

## Rust dependencies
See `Cargo.lock`. Licences are checked in CI with `cargo deny` once it is enabled (planned).

If you find a component missing from this list, open an issue.
