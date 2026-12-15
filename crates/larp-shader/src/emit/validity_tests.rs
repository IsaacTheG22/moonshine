//! Translation-validity harness: random console programs (vector ALU, compares, selects,
//! lane reads, EXEC-skipped regions) go through the whole translator on hosts of 32- and
//! 64-lane waves. Each must translate without panicking (or fail with a named error),
//! translate to the same bytes twice, and pass the DXIL validator where `dxil.dll` is found
//! (`LARP_DXIL`, or the Windows SDK). No game data: the programs are generated.

use super::partial_wave_tests::translated_on;
use super::validator::Validator;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

const V: u32 = 256;
/// VOP2 `op vdst, src0, vsrc1`.
fn vop2(op: u32, dst: u32, src0: u32, vsrc1: u32) -> u32 {
    op << 25 | dst << 17 | vsrc1 << 9 | src0
}
/// VOP1 `op vdst, src0`.
fn vop1(op: u32, dst: u32, src0: u32) -> u32 {
    0b0111111 << 25 | dst << 17 | op << 9 | src0
}
/// VOPC `op vcc, src0, vsrc1`.
fn vopc(op: u32, src0: u32, vsrc1: u32) -> u32 {
    0b0111110 << 25 | op << 17 | vsrc1 << 9 | src0
}
/// SOP2 `op sdst, ssrc0, ssrc1`.
fn sop2(op: u32, dst: u32, a: u32, b: u32) -> u32 {
    0b10 << 30 | op << 23 | dst << 16 | b << 8 | a
}

/// A vector register among v2..v8 (v1 is the stored result, v0 the thread number).
fn vreg(r: &mut Rng) -> u32 {
    2 + r.below(7)
}
fn vsrc(r: &mut Rng) -> u32 {
    match r.below(4) {
        0 => 128 + r.below(64), // inline integer
        1 => 240 + r.below(8),  // inline float constants
        _ => V + vreg(r),
    }
}

fn vector_op(r: &mut Rng, out: &mut Vec<u32>) {
    match r.below(6) {
        0 => {
            // v_add_f32, v_sub_f32, v_mul_f32, v_min_f32, v_max_f32
            const OPS: [u32; 5] = [0x03, 0x04, 0x08, 0x0f, 0x10];
            out.push(vop2(OPS[r.below(5) as usize], vreg(r), vsrc(r), vreg(r)));
        }
        1 => {
            // v_and_b32, v_or_b32, v_xor_b32, v_add_nc_u32, v_sub_nc_u32
            const OPS: [u32; 5] = [0x1b, 0x1c, 0x1d, 0x25, 0x26];
            out.push(vop2(OPS[r.below(5) as usize], vreg(r), vsrc(r), vreg(r)));
        }
        2 => {
            // v_mov_b32, v_cvt_f32_i32, v_cvt_f32_u32, v_cvt_u32_f32
            const OPS: [u32; 4] = [0x01, 0x05, 0x06, 0x07];
            out.push(vop1(OPS[r.below(4) as usize], vreg(r), vsrc(r)));
        }
        3 => {
            // v_cmp_gt_u32 vcc, then v_cndmask_b32 vdst, src0, vsrc1, vcc
            out.push(vopc(0xC4, vsrc(r), vreg(r)));
            out.push(vop2(0x01, vreg(r), vsrc(r), vreg(r)));
        }
        4 => out.push(vop2(0x1a, vreg(r), vsrc(r), vreg(r))), // v_lshlrev_b32
        _ => out.push(sop2(0x00, 12 + r.below(6), 12 + r.below(6), 128 + r.below(32))), // s_add_u32
    }
}

fn body(r: &mut Rng) -> Vec<u32> {
    let mut code = Vec::new();
    for _ in 0..2 + r.below(10) {
        if r.below(5) == 0 {
            // a region run by some lanes: `v_cmp_gt_u32 vcc`, `s_and_saveexec_b64 s[20:21], vcc`, the
            // lanes' code, `s_or_b64 exec, exec, s[20:21]` (what compilers write for an `if`)
            code.push(vopc(0xC4, vsrc(r), vreg(r)));
            code.push(0b1011_1110_1 << 23 | 20 << 16 | 0x24 << 8 | 106);
            for _ in 0..1 + r.below(3) {
                vector_op(r, &mut code);
            }
            code.push(sop2(0x11, 126, 126, 20));
        } else {
            vector_op(r, &mut code);
        }
    }
    code.push(vop1(0x01, 1, V + 2 + r.below(7))); // v_mov_b32 v1, v<n>: what the program stores
    code
}

fn validate(dxil: &[u8]) {
    match Validator::load(Validator::default_path().as_deref()) {
        Ok(mut v) => v.validate(&mut dxil.to_vec()).expect("DXIL validation"),
        Err(e) if std::env::var_os("LARP_DXIL").is_some() => panic!("LARP_DXIL: {e}"),
        Err(_) => {}
    }
}

#[test]
fn random_programs_translate_stably_and_validate() {
    let mut r = Rng(0xD1B5_4A32_D192_ED03);
    let (mut ok, mut refused) = (0, 0);
    for seed in 0..120 {
        let code = body(&mut r);
        for wave32 in [false, true] {
            let first = translated_on(&code, wave32);
            let again = translated_on(&code, wave32);
            match (first, again) {
                (Ok(a), Ok(b)) => {
                    assert_eq!(a.dxil, b.dxil, "seed {seed} wave32={wave32}: translation is not deterministic");
                    validate(&a.dxil);
                    ok += 1;
                }
                (Err(a), Err(b)) => {
                    assert_eq!(format!("{a:?}"), format!("{b:?}"), "seed {seed}: refusal is not stable");
                    refused += 1;
                    if std::env::var_os("VALIDITY_WHY").is_some() { eprintln!("seed {seed} w32={wave32}: {a:?}"); }
                }
                _ => panic!("seed {seed} wave32={wave32}: one translation worked and the other did not"),
            }
        }
    }
    assert!(ok > refused * 3, "too few programs translate: {ok} ok, {refused} refused");
}

/// Golden emission of wave-wide reads: which `dx.op` calls a translation holds, on hosts of
/// 32- and 64-lane waves.
mod golden {
    use super::super::partial_wave_tests::{ops_of, translated_on};
    use super::*;

    fn ops(body: &[u32], wave32: bool) -> Vec<String> {
        ops_of(&translated_on(body, wave32).expect("translates").dxil)
    }

    fn has(ops: &[String], name: &str) -> bool {
        ops.iter().any(|o| o == name)
    }

    /// v2 = v0 + v0 (per lane), then `v_readfirstlane_b32 s12, v2; v_mov_b32 v1, s12`.
    fn read_first() -> Vec<u32> {
        vec![vop2(0x25, 2, V, 0), 0x7E00_0000 | 12 << 17 | 0x02 << 9 | V + 2, vop1(0x01, 1, 12)]
    }

    #[test]
    fn a_first_lane_read_with_every_lane_on_is_one_wave_read() {
        for wave32 in [false, true] {
            let o = ops(&read_first(), wave32);
            assert!(has(&o, "dx.op.waveReadLaneFirst.i32"), "wave32={wave32}: {o:?}");
            assert!(!has(&o, "dx.op.waveActiveBallot"), "wave32={wave32}: needless ballot: {o:?}");
        }
    }

    #[test]
    fn a_first_lane_read_where_lanes_are_off_finds_the_first_lane_here() {
        // behind `v_cmp_gt_u32 vcc` / `s_and_saveexec_b64`: the console's first lane in EXEC, which
        // a bare readfirstlane of a 32-lane warp does not give for the lanes of the other half
        let mut masked = vec![vopc(0xC4, 130, 0), 0b1011_1110_1 << 23 | 20 << 16 | 0x24 << 8 | 106];
        masked.extend(read_first());
        masked.push(sop2(0x11, 126, 126, 20));
        for wave32 in [false, true] {
            let o = ops(&masked, wave32);
            assert!(has(&o, "dx.op.waveActiveBallot"), "wave32={wave32}: {o:?}");
            assert!(has(&o, "dx.op.waveGetLaneIndex"), "wave32={wave32}: {o:?}");
        }
    }
}
