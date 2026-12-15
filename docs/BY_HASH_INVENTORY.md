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

## Per hash

Heuristic extraction: program name and first comment line are the nearest ones above the literal; check against the source before relying on a row. Hash column: program hash for keyed tables, machine-code FNV for `code`.

| Table | Hash | Program | Stage | Nearest comment | Suspected gap |
|---|---|---|---|---|---|
| alike | `0x0a5d4f9047b3dce4` | CS_IrradianceCache_IntegrateIrradianceSH | compute | CS_IrradianceCache_IntegrateIrradianceSH (64 x 1 x 1, one lane per sample of the probe's | analysis allow-list; derive wave-uniformity |
| alike | `0xa53a7977fe762268` | CS_IrradianceCache_Shade | compute | CS_IrradianceCache_Shade and _ShadeSecondary ([`WHOLE`]): reciprocals and records of the | analysis allow-list; derive wave-uniformity |
| alike | `0xbe14e72d86362031` | CS_IrradianceCache_Shade | compute | CS_IrradianceCache_Shade and _ShadeSecondary ([`WHOLE`]): reciprocals and records of the | analysis allow-list; derive wave-uniformity |
| batched_lane_reads | `0x0a5d4f9047b3dce4` | CS_IrradianceCache_IntegrateIrradianceSH | compute | CS_IrradianceCache_IntegrateIrradianceSH: 27 x `v_readlane_b32 s, v, 0` at 0x2878-0x2a3c, | wave32/64 hazard; WaveModel |
| bounded_scalar_reads | `0xfd67a8f1ed9dbd52` | ? | ? | The mirror makeup's decoration blur, horizontal then vertical (1024x1024 viewport into | promoted-binding hazard |
| bounded_scalar_reads | `0x99c77b686a2d332c` | ? | ? | The mirror makeup's decoration blur, horizontal then vertical (1024x1024 viewport into | promoted-binding hazard |
| chosen_samplers | `0x925d917ce78662eb` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xefce39ec51c443c0` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xf4fd42dc10ebd74d` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x028198219db43888` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x386771306a526f9e` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x433fb2aeec8a63f2` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x4909ccd69ef29ded` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x6c3a24ab3406c760` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x95d14fac2a5b5840` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xcbfeba8fce1dd1ae` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x023e53b08ce01357` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x5a94c88f2ee40bc8` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x86c214405bf22736` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xa7dc32bf2185e215` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xbc78a82ba2382a71` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xd54ba0ff001dabdd` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x006267451f43e7de` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x103ee468bb36e9f7` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x45fa76191e66c3ce` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x481ab63a1473061d` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x54fac5d3e86f9aa3` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x70b1e733c912c8e9` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x7da1402abc1d4af4` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x91321f9948435001` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xce86cdeea9f1b2c7` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xf70d4e2a8eb354a6` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x17cb5f1075a00ef9` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x5ff5fd0611b044d1` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x70cb520ef8275799` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x71f318decc1233b0` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xbb23eaac564f1d86` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xc8bf259e98736faf` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xd7f87775f42fab9f` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x36fcfa1f850bdcf1` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x4336a35992d1fa4b` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x58899977d59e95c9` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x676c77fe81c73ce6` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0x8f0871129b4f3061` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xcbf2f85a3c0e5043` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| chosen_samplers | `0xe2f95452ecaeb5e6` | PS_TexturedDeferred | pixel | What the console code does (PS_TexturedDeferred 006267451f43e7de): `s_buffer_load_dword s0 | analysis allow-list; derive from branch-selected immediates |
| code | `0x50dd1599dd208467` | CS_TemporalResolve2_Water | compute | CS_TemporalResolve2_Water (9a33a94e28209a2f). Nerr/larp-nerr | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x425f4f8eab8c7578` | CS_TemporalResolve2_Opaque_FrameStatistics | compute | Full-resolution reflections (temporal resolves and spatial filters) by zeldapkmn, | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x4a913b36d8c4f41d` | CS_TemporalResolve2_Opaque_FrameStatistics | compute | 34992f2b65a789a5: the fill's (x, y). | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x576082ffa6c8171c` | CS_TemporalResolve2_Opaque_FrameStatistics | compute | The reflections' spatial filters, SpatialFilter_Std (63381c3250b287fa) and SpatialFilter | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x0af38db405c59ec3` | CS_TemporalResolve2_Opaque_FrameStatistics | compute | ff6fdf23ce0b9048: the same. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xbb0a7864d4805479` | CS_DefragHeap_ComputeRelocations | compute | CS_DefragHeap_ComputeRelocations: thread groups of 128, two console waves, LDS. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xd18d1f34952702ae` | CS_DefragHeap_ComputeRelocations | compute | The same program in another build, 22338086ea4c5364: 2880 bytes too, and outside | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x89a2528db86659d0` | CS_DefragHeap_ComputeRelocations | compute | CalcChunkOffsets (the tessellation's compute pass): the mesh dispatch record it writes. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xc0b5fee48189eac6` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's lowering of rasterizer-ordered | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x0d3da701c3142bfc` | PS_PedTexturedCutOutTint_Zero | pixel | The same, a76619e2dcb45652. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x9dae2159b3baf2da` | PS_PedTexturedCutOutTint_Zero | pixel | The same, aafcf40b30b9df18. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x360cf888fda3ba53` | PS_PedTexturedCutOutTint_Zero | pixel | The same, c1dacd75698a5db8. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xb9e3521375126957` | PS_PedTexturedCutOutTint_Zero | pixel | The same, c94ff21793ffd81e. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x6e52c079642e05b6` | PS_PedTexturedCutOutTint_Zero | pixel | The same, f0296ce9fbe481cb. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xafe8a8dec021bf16` | PS_PedTexturedCutOutTint_Zero | pixel | The same, 09cee52e3ebbdf51. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x666de27d4f9dbbb1` | PS_PedTexturedCutOutTint_Zero | pixel | The same, 1b1bee1ab00a82b5. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x05f97ee133cf94b3` | PS_PedTexturedCutOutTint_Zero | pixel | The same, 5ac9e7769a54e90c. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x3865f3189dcbbaa7` | PS_PedTexturedCutOutTint_Zero | pixel | The same, bb3f113d13bd2788. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xa936ffd2ae9059be` | PS_VoxelizeVisiblity | pixel | PS_VoxelizeVisiblity: v56 is a park for scalars, lanes 0-4 (`v_writelane_b32` / | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0xdd96a4a916a162b7` | CS_TV_Tiled | compute | CS_TV_Tiled (transmission volumetrics for water): thread groups of 8x8, one console | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x8ea43934218a8a8f` | CS_TV_Tiled | compute | TV_Tiled_LocalLights 6f225b641c5b0708: the same tile and the same words as | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x19f95310bb6c3a94` | CS_TV_Tiled | compute | CS_TransmissionVolumetrics 6871d6e4b3ac9a10, the transmission volumetrics for water | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x31678bb596b1579e` | CS_TransmissionVolumetrics_VolumePortalsOnly | compute | CS_TransmissionVolumetrics_VolumePortalsOnly a10179ab7eda0dc3: the same program with | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x38bf6bf8a1762414` | PS_ResolveDeferred_0 | pixel | VS_WaterResolveTiled_Variant 24abbd85477b8da6, the vertex program of the four water surfac | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x377a8d974fb8631f` | PS_ResolveDeferred_0 | pixel | TV_GenerateTiles (#1aa247ed3653b616), the water's tile lists: dark blocks on the water. | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x40c310aabce182f4` | CS_TraceShadowRays_ScreenSpaceOnlyFullRes | compute | The shadow-mask atlas of the ray-traced local shadows' constant-cost path (issue #2806): | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x342a9848c7dc1377` | CS_TraceShadowRays_ScreenSpaceOnlyCheckerboard | compute | e6ac855a4cddb16d, CS_TraceShadowRays_ScreenSpaceOnlyCheckerboard (it reads the atlas | hand-patched machine code; needs the general rule the patch stands in for |
| code | `0x344d95a200f626b7` | CS_GenerateRayCoords | compute | geektechniquestudios (larpcity/larp #2998), via rinsrevenge (VODKA #404). | hand-patched machine code; needs the general rule the patch stands in for |
| counted_views | `0xceb5eb68cd99cb07` | CS_MinTimestepReduce | compute | ShallowWaterSim CS_MinTimestepReduce: before anything it loads the view at table +0 (its | analysis allow-list |
| exchanged_adds | `0x7f61193d2c0e5f22` | CS_BeginUpdate | compute | CS_BeginUpdate, the first step of the particle update. Its last block, which every | analysis allow-list |
| half_wave_lds | `0x0a5d4f9047b3dce4` | CS_IrradianceCache_IntegrateIrradianceSH | compute | CS_IrradianceCache_IntegrateIrradianceSH: the 64 lanes' SH terms are summed through LDS | wave32/64 hazard; WaveModel |
| idle_lds_reads | `0x3c196d81eca7ff15` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xacf14a70f37fb012` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xf79824724d8e2daf` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xf0aa2b1e79275592` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x71883e40620a567a` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x0a5ecfee6b79e13b` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xbc76c37f9fa3672b` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x12b0005a30bc18a9` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x2cc4c197ee29e291` | CS_Tiling_Generate_Opaque | compute | - CS_ScanMip0-3: the lanes with an odd x or y at the reads of the 2 x 2 reduction | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xeb9a057a81d18c42` | CS_TraceShadowRays_ScreenSpaceOnlyFullRes | compute | - CS_TraceShadowRays_ScreenSpaceOnlyFullRes (whole.rs, WaveWide): the read of LDS[0] at | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x5b2ce592c3a5dd09` | CS_DensityShadowMapMips | compute | - CS_DensityShadowMapMips: three reductions through LDS, each under an EXEC that a | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x5dc3b25986622949` | CS_TV_Tiled | compute | - CS_TV_Tiled and TV_Tiled_LocalLights: the read of the tile's max and min words (LDS[0] | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x6f225b641c5b0708` | CS_TV_Tiled | compute | - CS_TV_Tiled and TV_Tiled_LocalLights: the read of the tile's max and min words (LDS[0] | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x03e3e26783a5799b` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x119ee96f602f1668` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x55679a0547649d0b` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x647443e8b7b68415` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x7168dd781ca7efb9` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x78c04f8d197a2904` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x7c4002c5baa28f33` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x89d08e561897d4e5` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xd2b169b82f67ec5b` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xdd411d22d78b3625` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xdf3cf10a274e26ca` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xe24dff38794241ab` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xeae3498e6553afa8` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xe798cc38df9dabc0` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xf8f50ab85e7b10bb` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xcbf9b65f2249ba96` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0xbad01f53f53248e5` | CS_TV_Tiled | compute | The other programs that read LDS in a form with skips or early-outs left out and have no | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x34992f2b65a789a5` | CS_CalcRTClassificationListCounts | compute | TemporalResolve1_Alpha and CS_CalcRTClassificationListCounts: a group-memory read from | analysis allow-list; derive from LDS dataflow |
| idle_lds_reads | `0x67353810417f6c19` | CS_CalcRTClassificationListCounts | compute | TemporalResolve1_Alpha and CS_CalcRTClassificationListCounts: a group-memory read from | analysis allow-list; derive from LDS dataflow |
| lds_bytes | `0x425f4f8eab8c7578` | CS_TemporalResolve2_Opaque_FrameStatistics | compute | The reflections' temporal resolves, whose cache of reflection texels `by_hash::CODE` | LDS size table |
| lds_bytes | `0x4a913b36d8c4f41d` | CS_TemporalResolve2_Opaque_FrameStatistics | compute | 34992f2b65a789a5, TemporalResolve1_Alpha | LDS size table |
| ordered_views | `0x8c5ae9ea0f2158eb` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0xa76619e2dcb45652` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0xaafcf40b30b9df18` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0xc1dacd75698a5db8` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0xc94ff21793ffd81e` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0xf0296ce9fbe481cb` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0x09cee52e3ebbdf51` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0x1b1bee1ab00a82b5` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0x5ac9e7769a54e90c` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| ordered_views | `0xbb3f113d13bd2788` | PS_PedTexturedCutOutTint_Zero | pixel | PS_PedTexturedCutOutTint_Zero, ten builds: the console's rasterizer-ordered views | analysis allow-list; derive ROV order |
| own_barriers | `0x6b82bc7d22016cb5` | CS_CollectTriangles_Meshlets | compute | CS_CollectTriangles_Meshlets (1024 x 1 x 1: sixteen console waves; 32 KiB of LDS | barrier analysis |
| own_barriers | `0x6832a9da15c2e584` | CS_CollectTriangles | compute | CS_CollectTriangles (1024 x 1 x 1; 32 KiB of LDS allocated): the program above in another | barrier analysis |
| own_barriers | `0x1d434307d981352a` | CS_BuildProjDecalTrailVertexBufferFromNodes | compute | CS_BuildProjDecalTrailVertexBufferFromNodes (512 x 1 x 1: eight console waves; 5248 dwords | barrier analysis |
| own_barriers | `0x3b02415f67c6b0d8` | CS_BuildProjDecalTrailProjectionBoxInstances | compute | CS_BuildProjDecalTrailProjectionBoxInstances (512 x 1 x 1; 5248 dwords of LDS allocated): | barrier analysis |
| profiles | `0x922e1d0ee1e19a85` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x5cf00dc39042edaf` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xbe6ce5d849d51127` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x6bb493a39685ddcc` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x919bafe017d59512` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xf133e35efed2a48a` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xdf11dcd012cd7382` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x0a5ecfee6b79e13b` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xa3d1a26ad0c8c2cd` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x1c8165626a581de4` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x20b78ee12ecdb57d` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xcf7a9d328289d2a8` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x348e1e8c414c7eca` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x9938c251a313fe28` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xab5455fc6abb804f` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x9c15f00bc28065f6` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x5a51983c7d66607b` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xd6dba265fd10bc2b` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x7a071f906f98311b` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x407e2119439e40e1` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x9be0368502fe75a0` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xb6df66af105d8b2d` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xbba90b2f0ff2eada` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x5b6eed17c131f881` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x231d2daa66789312` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xd9978c76c746d809` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x9a6eb0b35e956927` | ? | ? | --- Compute Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x48e74d16cbfa45e3` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xa944b2f732760372` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xe5a6ec7657990b89` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x21e71a8255a23fba` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x94d281151ca58b4f` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xef5409053e14aa82` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x6695d7f5e3f6d351` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x818a9a0ec6a53abb` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x093c64546c55554e` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x78a7a69c077ecfdc` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xb36c288fccc767b0` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x3488a0567a9d10df` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x8fc72d8fa74c12f0` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xa0f0a3c97bd2074d` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x4ee6e34d8e008c63` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x398971d1222d8f95` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x1cd9bc634417a981` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0x3711fdad456538a1` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xea2eadde55090b27` | ? | ? | --- Pixel & Paired Mesh Shader Profiles --- | optimiser profile; general cost model |
| profiles | `0xbad01f53f53248e5` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| profiles | `0x117143a278e9a631` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| profiles | `0x6318f669e4f17d65` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| profiles | `0x1af4a50c7fb40c97` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| profiles | `0x8cb27ccf2d50c606` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| profiles | `0x982f3cccd5c04294` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| profiles | `0x488b12f581b37bfc` | ? | ? | --- Explicit Standard Pins (prevent Auto Balanced heuristic from hurting hot-loop shaders) | optimiser profile; general cost model |
| rules | `0xcdbef7a4c5a6bfb2` | CS_AlphTransmissionPrefilterMip | compute | CS_AlphTransmissionPrefilterMip: a mip chain reduced within the wave. Each lane's quad | rule flags |
| rules | `0x1009d1166a927375` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | CS_RaytracingResolve_ae7b7f3c_Wrapped and CS_RaytracingResolve_b1139868_Wrapped: the layer | rule flags |
| rules | `0x49d42693dffe5a15` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | (the same layer code 8 bytes on) | rule flags |
| rules | `0xc0252be536973bb0` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | (the same layers at other offsets: the first test with the record's first dword, the | rule flags |
| rules | `0x3e8378347ebfd6ef` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | to 0x4bf0 | rule flags |
| rules | `0x2888ef2125613a27` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | to 0x4d68 | rule flags |
| rules | `0xf2e4d715aed9aaa5` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | to 0x4d30 | rule flags |
| rules | `0x3c892f752a0ec7b1` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | to 0x47b0 | rule flags |
| rules | `0xa9b16f07d49b0865` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | to 0x48e8 | rule flags |
| rules | `0x21f414fca24daada` | CS_RaytracingResolve_ae7b7f3c_Wrapped | compute | (the layer test without the index: `s_andn2_b32 vcc, exec, s47` 0x271c skips the record's | rule flags |
| rules | `0x7dbc0571bb32c1b7` | CS_PrescalarizeLightLoop | compute | CS_PrescalarizeLightLoop: per pixel a bit mask per depth bin, an array of 12 dwords in | rule flags |
| stripped_gone | `0xe75ab410050ae3e0` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x5c6224a6bc3a4066` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x9bdd33d77fb8ca0f` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xe24dff38794241ab` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x78c04f8d197a2904` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xeae3498e6553afa8` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x058b0f6379a8e312` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x5b2ce592c3a5dd09` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xa1f6cdf8874960a9` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xf8f50ab85e7b10bb` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xdf3cf10a274e26ca` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x92c12c7a7d607a9a` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x7c4002c5baa28f33` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x647443e8b7b68415` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x9d1d228b02e56a96` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x2809db6c31de483d` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xdd411d22d78b3625` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xbfad8c6743ac5977` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xe07a678d3f79d4cd` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xe798cc38df9dabc0` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x119ee96f602f1668` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x14264103296aa43a` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x0e90505eff274aa4` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x1f1fbd86759b3da2` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xb96880482a17f632` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x03e3e26783a5799b` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xd2b169b82f67ec5b` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0x7168dd781ca7efb9` | CS_TV_Tiled | compute | What in the console code asks for it is the same in each: an `s_cbranch_execz` that the | allow-list of stripped instructions |
| stripped_gone | `0xf133e35efed2a48a` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x20b78ee12ecdb57d` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xce79e9eba7ae0348` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xfa0bd10a35bfef3c` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x922e1d0ee1e19a85` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xbe6ce5d849d51127` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xd7db57731ada919b` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xab5455fc6abb804f` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x191ecaed66eea3b1` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x31d703207b51549a` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x56f3bf2d9388e5a7` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x804b342cb4b9d1e9` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xabd7a22106898c66` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x1d44a723bdebbf27` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xb4b0427232707598` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x240cb516c1af0bc3` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x466ec41d3f9d24c0` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x65de113e23fa4fdd` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x0c028454b58543f0` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xa1bf269d5b19f025` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x5dc3b25986622949` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x2b17036bf3a1d615` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xf8a6133bfedc5759` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xb22a16a178976e1b` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x89d08e561897d4e5` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x55679a0547649d0b` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0x369cbe906ea72764` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xb8f3f7979d6bbc50` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| stripped_gone | `0xc9da71da40af2e28` | CS_TV_Tiled | compute | The tiled shadow programs that took lane pairs (`Rule::LanePairs`) before: there each | allow-list of stripped instructions |
| whole | `0x804b342cb4b9d1e9` | CS_ShadowRenderTiledMiscCB | compute | CS_ShadowRenderTiledMiscCB (8 x 16 threads: one 16 x 16-pixel tile of checkerboarded | whole-program override; replace by checked precondition |
| whole | `0xab5455fc6abb804f` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x31d703207b51549a` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x1d44a723bdebbf27` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x65de113e23fa4fdd` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x466ec41d3f9d24c0` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x56f3bf2d9388e5a7` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x240cb516c1af0bc3` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0xb4b0427232707598` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0xabd7a22106898c66` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0xd7db57731ada919b` | CS_ShadowRenderTiledMiscCB | compute | These ten unreplaced tile writers have independent console waves and no guest LDS. | whole-program override; replace by checked precondition |
| whole | `0x922e1d0ee1e19a85` | CS_ShadowRenderTiledCascadesAlphaCB | compute | Adapted from @frizzynero (nerofrizzy/Whiskey v0.1.1). | whole-program override; replace by checked precondition |
| whole | `0xbe6ce5d849d51127` | CS_ShadowRenderTiledCascadesAlphaCB | compute | Adapted from @frizzynero (nerofrizzy/Whiskey v0.1.1). | whole-program override; replace by checked precondition |
| whole | `0x0a5ecfee6b79e13b` | CS_GenerateShadowMasks_HairOnly | compute | CS_GenerateShadowMasks_HairOnly (8 x 8 threads: one 8 x 8-pixel tile per console wave). | whole-program override; replace by checked precondition |
| whole | `0xbc76c37f9fa3672b` | CS_GenerateShadowMasks_HairOnly | compute | CS_GenerateShadowMasks and CS_GenerateShadowMasks_Raytraced: the wave-wide values of | whole-program override; replace by checked precondition |
| whole | `0x12b0005a30bc18a9` | CS_GenerateShadowMasks_HairOnly | compute | CS_GenerateShadowMasks and CS_GenerateShadowMasks_Raytraced: the wave-wide values of | whole-program override; replace by checked precondition |
| whole | `0xc4183d3cbee28e8e` | CS_ProjDecalResolve_Vectorized | compute | CS_ProjDecalResolve_Vectorized (64 x 1 x 1: an 8 x 8 pixel tile). 0x398: s80 is the | whole-program override; replace by checked precondition |
| whole | `0xe4a9f58e3acfcf7b` | CS_ProjDecalResolve_Scalarized | compute | CS_ProjDecalResolve_Scalarized (64 x 1 x 1). The whole tile goes by its first lane's | whole-program override; replace by checked precondition |
| whole | `0x136986812880cead` | CS_GatherDensityAreaForReadBack | compute | CS_GatherDensityAreaForReadBack (4 x 4 x 4). Each step of the march (0x5e8-0x13e4, left | whole-program override; replace by checked precondition |
| whole | `0x8dd8d739047fe557` | CS_GenerateShaderBinOffsets | compute | CS_GenerateShaderBinOffsets (64 x 1 x 1). Thread t holds bin 64 g + t and its two | whole-program override; replace by checked precondition |
| whole | `0xce2378e5e8711aad` | CS_GatherDiffusion | compute | CS_GatherDiffusion (4 x 4 x 4, one voxel a lane). As the density program: 0xc5c ORs the | whole-program override; replace by checked precondition |
| whole | `0x2561af9577c47289` | CS_GatherDiffusion | compute | ptfx_CS_lightAtlas_Sprite (64 x 1 x 1). Wave-wide values: the minimum and maximum of the | whole-program override; replace by checked precondition |
| whole | `0xb7953a05b189dfc1` | CS_DeferredFallbacksAlpha_SkyProbe | compute | CS_DeferredFallbacksAlpha_SkyProbe (8 x 8 x 1). Wave-wide values: the OR over the wave of | whole-program override; replace by checked precondition |
| whole | `0x40bc5fd052acfdf4` | CS_DeferredFallbacksAlpha_SkyProbe | compute | CS_DeferredFallback_Fallback (8 x 8 x 1: one console wave, one 8 x 8-pixel tile). As | whole-program override; replace by checked precondition |
| whole | `0xf8f712930c606707` | CS_DeferredFallback_BVH | compute | CS_DeferredFallback_BVH and _Voxels: the same code at other offsets (BVH: ORs at 0x2e40 an | whole-program override; replace by checked precondition |
| whole | `0x294e7cdd91ebd1f1` | CS_DeferredFallback_BVH | compute | CS_DeferredFallback_BVH and _Voxels: the same code at other offsets (BVH: ORs at 0x2e40 an | whole-program override; replace by checked precondition |
| whole | `0xb2711644ca5566cc` | CS_Gather | compute | CS_Gather (8 x 8 x 1). The OR over the wave of the lanes' word masks (3D `image_load` 0x25 | whole-program override; replace by checked precondition |
| whole | `0x0903802745985664` | CS_Gather_Reference | compute | CS_Gather_Reference: the same walks (word ORs at 0x23b4, cell ORs at 0x2464, bit walk to | whole-program override; replace by checked precondition |
| whole | `0xa893b565f10994b2` | CS_ResolveVBuffer_Voxels | compute | CS_ResolveVBuffer_Voxels (8 x 8 x 1). Two probe walks as CS_DeferredFallback_*: 3D cell wo | whole-program override; replace by checked precondition |
| whole | `0xd3e5b737ea7cc150` | CS_ClusterLightsWorldSpace | compute | CS_ClusterLightsWorldSpace (4 x 4 x 4). The wave is used as 64 workers: lane n tests | whole-program override; replace by checked precondition |
| whole | `0x55d2bce91ec9abcc` | CS_ClusterLightsWorldSpaceIntensityBased | compute | CS_ClusterLightsWorldSpaceIntensityBased: the code of CS_ClusterLightsWorldSpace | whole-program override; replace by checked precondition |
| whole | `0xa53a7977fe762268` | CS_IrradianceCache_Shade | compute | CS_IrradianceCache_Shade (64 x 1 x 1: one console wave per group, one lane per texel of | whole-program override; replace by checked precondition |
| whole | `0xbe14e72d86362031` | CS_IrradianceCache_ShadeSecondary | compute | CS_IrradianceCache_ShadeSecondary: the same code at other offsets (volume ORs at 0x8c20, | whole-program override; replace by checked precondition |
| whole | `0x2cc4c197ee29e291` | CS_Tiling_Generate_Opaque | compute | CS_Tiling_Generate_Opaque (64 x 1 x 1: one 8 x 8 half-resolution tile per console wave). | whole-program override; replace by checked precondition |
| whole | `0x6f225b641c5b0708` | CS_Tiling_Generate_Opaque | compute | TV_Tiled_LocalLights (8 x 8 x 1: one console wave, one 8 x 8-pixel tile). Wave-wide | whole-program override; replace by checked precondition |
| whole | `0x1aa247ed3653b616` | CS_Tiling_Generate_Opaque | compute | TV_GenerateTiles (8 x 8 x 1: one lane per water tile). Its wave-wide values are the two | whole-program override; replace by checked precondition |
| whole | `0x2620618869072a85` | CS_RTConstantCostShadowsTileClassificationNormalCones | compute | megafist-dragon, VODKA #468, via recompdev/tequila 94e3ef88; paired-lane route | whole-program override; replace by checked precondition |
| whole | `0xeb9a057a81d18c42` | CS_TraceShadowRays_ScreenSpaceOnlyFullRes | compute | CS_TraceShadowRays_ScreenSpaceOnlyFullRes (8 x 8 threads: one 8 x 8-pixel tile per console | whole-program override; replace by checked precondition |
| whole | `0x7168dd781ca7efb9` | CS_RayPrePass_Opaque_SSR | compute | VGLALALA/vodka-rdna #39 (c72843e4). | whole-program override; replace by checked precondition |
| whole | `0xd2b169b82f67ec5b` | CS_RayPrePass_Opaque_SSR | compute | VGLALALA/vodka-rdna #39 (c72843e4). | whole-program override; replace by checked precondition |
