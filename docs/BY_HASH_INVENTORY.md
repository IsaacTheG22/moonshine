# by_hash inventory

Generated from `crates/larp-shader/src/emit/by_hash.rs` and `by_hash/*.rs`. Each table keys translator behaviour on a program hash. Column "Class" says what a general fix has to replace it with. Entries = hash-sized hex literals in the included file.

| Table | Entries | What it is (first doc line) | Class |
|---|---:|---|---|
| `CODE` (`code.rs`) | 82 | The table. | machine-code patch; needs a general rule per pattern (M1.6) |
| `DEFRAG_SCAN` (`defrag_scan.rs`) | 0 | The replacement of CS_DefragHeap_ComputeRelocations' scan (0xcc..0x5dc), for the two builds | ? |
| `LDS_BYTES` (`lds_bytes.rs`) | 2 | Shared memory required by replacement code on every host, keyed by the same | LDS size table |
| `TABLE` (`rules.rs`) | 11 | (code hash, the saved container and the program's name, what is overridden). | rule flags per program |
| `WHOLE` (`whole.rs`) | 40 |  | whole-program rule; replace by precondition check |
| `PROFILES` (`profiles.rs`) | 53 |  | optimiser profile; general cost model |
| `IDLE_LDS_READS` (`idle_lds_reads.rs`) | 32 |  | allow-list of an analysis; check the precondition instead |
| `ALIKE` (`alike.rs`) | 3 | Programs that are one console wave per group and keep wave-uniform data in VGPRs: the | allow-list of an analysis |
| `HALF_WAVE_LDS` (`half_wave_lds.rs`) | 1 | Programs whose LDS is read and written in one lane-branch region that only lanes of one | wave32/64 hazard; WaveModel |
| `BATCHED_LANE_READS` (`batched_lane_reads.rs`) | 1 | Programs whose lane reads (`v_readlane_b32` at a lane of the other host wave, in a block | wave32/64 hazard; WaveModel |
| `COUNTED_VIEWS` (`counted_views.rs`) | 1 | Programs that load a 4-dword buffer view from their table only to read its record count | allow-list |
| `CHOSEN_SAMPLERS` (`chosen_samplers.rs`) | 40 | Programs whose immediate sampler is one of two constants by the branch the wave took | allow-list of an analysis |
| `OWN_BARRIERS` (`own_barriers.rs`) | 4 | Programs of several console waves per group, on a host of 32-lane waves, whose LDS needs no | barrier analysis |
| `ORDERED_VIEWS` (`ordered_views.rs`) | 10 | Pixel programs whose unordered views are all rasterizer ordered on the console (its | allow-list |
| `EXCHANGED_ADDS` (`exchanged_adds.rs`) | 1 | Compute programs whose LDS atomic adds (`ds_add_u32`, `ds_add_rtn_u32`) are emitted as a | allow-list |
| `BOUNDED_SCALAR_READS` (`bounded_scalar_reads.rs`) | 2 | Programs whose scalar buffer reads (`s_buffer_load_dword*`) of a table's SRV at an offset | allow-list (promoted-binding hazard) |
| total | 283 | | |
