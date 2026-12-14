//! Corpus-free fuzz of the IR builder: random scalar programs with if/else
//! diamonds are built into SSA, and the structural invariants every later
//! pass relies on are checked (single definition per value, every read defined,
//! phi arity, predecessor/successor agreement). No game data, no translator output.

use larp_shader::ir::{self, Reg, Value};
use std::collections::{HashMap, HashSet};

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

fn sop2(op: u32, dst: u32, a: u32, b: u32) -> u32 {
    0b10 << 30 | op << 23 | dst << 16 | b << 8 | a
}
fn sopc(op: u32, a: u32, b: u32) -> u32 {
    0b1011_1111_0 << 23 | op << 16 | b << 8 | a
}
const S_ENDPGM: u32 = 0xBF81_0000;

/// One ALU word on s0..s7 (add, sub, and, or, xor, shifts, addc reading SCC).
fn alu(r: &mut Rng) -> u32 {
    const OPS: [u32; 8] = [0x00, 0x01, 0x04, 0x0e, 0x10, 0x12, 0x1e, 0x20];
    sop2(OPS[r.below(8) as usize], r.below(8), r.below(8), r.below(8))
}

fn program(r: &mut Rng) -> Vec<u32> {
    let mut code = Vec::new();
    for _ in 0..1 + r.below(6) {
        if r.below(3) == 0 {
            let (then_n, else_n) = (1 + r.below(3), 1 + r.below(3));
            code.push(sopc(0x07, r.below(8), r.below(8))); // s_cmp_lg_u32
            code.push(0xBF85_0000 | (else_n + 1)); // s_cbranch_scc1 over the else arm and its jump
            for _ in 0..else_n {
                code.push(alu(r));
            }
            code.push(0xBF82_0000 | then_n); // s_branch over the then arm
            for _ in 0..then_n {
                code.push(alu(r));
            }
        } else {
            for _ in 0..1 + r.below(4) {
                code.push(alu(r));
            }
        }
    }
    code.push(S_ENDPGM);
    code
}

fn check(p: &ir::Program, seed: u64) {
    let mut defined: HashMap<Value, &'static str> = HashMap::new();
    let mut def = |v: Value, what: &'static str| {
        assert!(defined.insert(v, what).is_none(), "seed {seed}: {v:?} defined twice");
    };
    for (_, v) in &p.inputs {
        def(*v, "input");
    }
    for b in &p.blocks {
        for phi in &b.phis {
            def(phi.value, "phi");
            assert_eq!(phi.args.len(), b.preds.len(), "seed {seed}: phi arity");
        }
        for i in &b.insts {
            for (_, v) in &i.writes {
                def(*v, "inst");
            }
        }
    }
    let known: HashSet<Value> = defined.keys().copied().collect();
    for b in &p.blocks {
        for phi in &b.phis {
            for a in &phi.args {
                assert!(known.contains(a), "seed {seed}: phi arg {a:?} undefined");
            }
        }
        for i in &b.insts {
            for (_, v) in &i.reads {
                assert!(known.contains(v), "seed {seed}: read of undefined {v:?} in {}", i.name());
            }
        }
    }
    for (n, b) in p.blocks.iter().enumerate() {
        for s in b.exit.successors() {
            assert!(p.blocks[s].preds.contains(&n), "seed {seed}: edge {n}->{s} missing from preds");
        }
        for &q in &b.preds {
            assert!(p.blocks[q].exit.successors().contains(&n), "seed {seed}: pred {q} of {n} does not branch to it");
        }
    }
    let _ = Reg::Scc;
}

#[test]
fn random_scalar_programs_build_valid_ssa() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut diamonds, mut phis) = (0, 0);
    for seed in 0..2000u64 {
        let code = program(&mut r);
        let bytes: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();
        for wave64 in [false, true] {
            let p = ir::build(&bytes, wave64, 0).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
            check(&p, seed);
            diamonds += usize::from(p.blocks.len() > 2);
            phis += p.blocks.iter().map(|b| b.phis.len()).sum::<usize>();
        }
    }
    assert!(diamonds > 500 && phis > 500, "fuzz too tame: {diamonds} branching programs, {phis} phis");
}
