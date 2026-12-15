//! A reference interpreter for GFX10 machine code, written from the ISA's semantics and
//! sharing no code with the translator (it uses only the public decoder, [`larp_shader::gfx10`]).
//!
//! It is the *specification side* of the corpus-free validation plan
//! (`docs/TRANSLATION_REWRITE_PLAN.md`, 1.1): programs are built from words in the test, run
//! here, and the results pinned by hand-derived expectations. A later step compares the same
//! programs against the emitted module. Lives in `tests/` so that it is never part of the
//! translator's identity (`larp_shader::sources`).
//!
//! Modelled: scalar ALU and compares (SOP1/SOP2/SOPC/SOPK), branches, VALU integer and f32
//! arithmetic, compares writing a lane mask, `v_cndmask_b32`, `v_readfirstlane_b32`,
//! `v_readlane_b32`, `v_mbcnt_*`, EXEC masking and a write-back that leaves disabled lanes
//! alone. Everything else is reported as [`Unmodelled`] by name, so the coverage table
//! (`coverage_of_the_opcode_tables`) is the list of work left, and adding an opcode to the
//! tests without modelling it fails loudly instead of passing by accident.

use larp_shader::gfx10::{self, Encoding, Fields, Instruction, Operand, Valu};

const VCC_LO: usize = 106;
const EXEC_LO: usize = 126;

#[derive(Debug, PartialEq, Eq)]
pub struct Unmodelled(pub String);

/// One wave: scalar file, SCC and a vector file per lane.
pub struct Wave {
    pub wave64: bool,
    pub s: [u32; 128],
    pub scc: bool,
    pub v: Vec<[u32; 64]>,
    pub steps: usize,
}

impl Wave {
    pub fn new(wave64: bool) -> Wave {
        let lanes = if wave64 { 64 } else { 32 };
        let mut w = Wave { wave64, s: [0; 128], scc: false, v: vec![[0; 64]; lanes], steps: 0 };
        w.set_exec(if wave64 { u64::MAX } else { u64::from(u32::MAX) });
        w
    }

    pub fn lanes(&self) -> usize {
        self.v.len()
    }

    pub fn exec(&self) -> u64 {
        let lo = u64::from(self.s[EXEC_LO]);
        if self.wave64 { lo | u64::from(self.s[EXEC_LO + 1]) << 32 } else { lo }
    }

    pub fn set_exec(&mut self, m: u64) {
        self.s[EXEC_LO] = m as u32;
        self.s[EXEC_LO + 1] = if self.wave64 { (m >> 32) as u32 } else { 0 };
    }

    pub fn vcc(&self) -> u64 {
        let lo = u64::from(self.s[VCC_LO]);
        if self.wave64 { lo | u64::from(self.s[VCC_LO + 1]) << 32 } else { lo }
    }

    fn lane_mask(&self) -> u64 {
        if self.wave64 { u64::MAX } else { u64::from(u32::MAX) }
    }

    fn inline(code: u8) -> Option<u32> {
        Some(match code {
            128 => 0,
            129..=192 => u32::from(code) - 128,
            193..=208 => (-(i32::from(code) - 192)) as u32,
            240 => 0.5f32.to_bits(),
            241 => (-0.5f32).to_bits(),
            242 => 1.0f32.to_bits(),
            243 => (-1.0f32).to_bits(),
            244 => 2.0f32.to_bits(),
            245 => (-2.0f32).to_bits(),
            246 => 4.0f32.to_bits(),
            247 => (-4.0f32).to_bits(),
            248 => 0.15915494f32.to_bits(),
            _ => return None,
        })
    }

    /// A 32-bit source as lane `lane` sees it.
    fn src(&self, op: Operand, lane: usize) -> Result<u32, Unmodelled> {
        Ok(match op {
            Operand::Scalar { code, .. } if code == 125 => 0,
            Operand::Scalar { code, .. } => self.s[usize::from(code)],
            Operand::Vector { reg, .. } => self.v[lane][usize::from(reg)],
            Operand::Literal(l) => l,
            Operand::Const(251) => u32::from(self.vcc() & self.lane_mask() == 0),
            Operand::Const(252) => u32::from(self.exec() == 0),
            Operand::Const(253) => u32::from(self.scc),
            Operand::Const(c) => Self::inline(c).ok_or_else(|| Unmodelled(format!("const {c}")))?,
            Operand::Attr { .. } => return Err(Unmodelled("attribute source".into())),
        })
    }

    /// A 64-bit scalar source (a register pair, or an inline constant sign-extended).
    fn src64(&self, op: Operand) -> Result<u64, Unmodelled> {
        Ok(match op {
            Operand::Scalar { code, dwords: 2 } if code != 125 => {
                let c = usize::from(code);
                u64::from(self.s[c]) | u64::from(self.s[c + 1]) << 32
            }
            Operand::Const(c) if (128..=208).contains(&c) => i64::from(Self::inline(c).unwrap() as i32) as u64,
            Operand::Literal(l) => u64::from(l),
            other => u64::from(self.src(other, 0)?),
        })
    }

    fn put32(&mut self, op: Operand, value: u32) {
        match op {
            Operand::Scalar { code, .. } if code != 125 => self.s[usize::from(code)] = value,
            Operand::Scalar { .. } => {}
            other => panic!("not a scalar destination: {other:?}"),
        }
    }

    fn put64(&mut self, op: Operand, value: u64) {
        match op {
            Operand::Scalar { code, .. } if code != 125 => {
                let c = usize::from(code);
                self.s[c] = value as u32;
                self.s[c + 1] = (value >> 32) as u32;
            }
            Operand::Scalar { .. } => {}
            other => panic!("not a scalar destination: {other:?}"),
        }
    }

    /// Runs `code` from offset 0 to `s_endpgm`.
    pub fn run(&mut self, code: &[u32]) -> Result<(), Unmodelled> {
        let bytes: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();
        let program = gfx10::decode(&bytes).map_err(|e| Unmodelled(format!("decode: {e}")))?;
        let mut at = 0usize;
        loop {
            self.steps += 1;
            assert!(self.steps < 100_000, "program does not stop");
            let Some(i) = program.iter().find(|i| i.offset == at) else {
                return Err(Unmodelled(format!("no instruction at {at:#x}")));
            };
            let next = at + 4 * i.words.len();
            let name = i.name().unwrap_or("?");
            at = match self.step(i, name, next)? {
                Some(to) => to,
                None => return Ok(()),
            };
        }
    }

    /// One instruction; the next offset, or `None` at the end.
    fn step(&mut self, i: &Instruction, name: &str, next: usize) -> Result<Option<usize>, Unmodelled> {
        let fields = i.fields(self.wave64);
        match (&fields, i.encoding) {
            (Fields::Sopp { imm }, _) => {
                let target = (next as i64 + 4 * i64::from(*imm as i16)) as usize;
                let (vccz, execz) = (self.vcc() & self.lane_mask() == 0, self.exec() == 0);
                Ok(match name {
                    "s_endpgm" => None,
                    "s_nop" | "s_waitcnt" | "s_barrier" | "s_inst_prefetch" | "s_clause" | "s_waitcnt_vscnt" => Some(next),
                    "s_branch" => Some(target),
                    "s_cbranch_scc0" => Some(if !self.scc { target } else { next }),
                    "s_cbranch_scc1" => Some(if self.scc { target } else { next }),
                    "s_cbranch_vccz" => Some(if vccz { target } else { next }),
                    "s_cbranch_vccnz" => Some(if !vccz { target } else { next }),
                    "s_cbranch_execz" => Some(if execz { target } else { next }),
                    "s_cbranch_execnz" => Some(if !execz { target } else { next }),
                    other => return Err(Unmodelled(other.into())),
                })
            }
            (Fields::Sop { dst, src, imm }, _) => {
                self.scalar(name, *dst, src, *imm)?;
                Ok(Some(next))
            }
            (Fields::Valu(v), _) => {
                self.vector(name, v)?;
                Ok(Some(next))
            }
            _ => Err(Unmodelled(name.into())),
        }
    }

    fn scalar(&mut self, name: &str, dst: Option<Operand>, src: &[Operand], imm: Option<u16>) -> Result<(), Unmodelled> {
        let un = || Unmodelled(name.into());
        let a32 = |w: &Wave, k: usize| w.src(src[k], 0);
        let d = dst;
        let set = |w: &mut Wave, v: u32| w.put32(d.expect("destination"), v);
        // 32-bit logic ops set SCC to "result is not zero".
        macro_rules! logic32 {
            ($f:expr) => {{
                let (a, b) = (a32(self, 0)?, a32(self, 1)?);
                let f: fn(u32, u32) -> u32 = $f;
                let r = f(a, b);
                set(self, r);
                self.scc = r != 0;
            }};
        }
        macro_rules! logic64 {
            ($f:expr) => {{
                let (a, b) = (self.src64(src[0])?, self.src64(src[1])?);
                let f: fn(u64, u64) -> u64 = $f;
                let r = f(a, b);
                self.put64(d.expect("destination"), r);
                self.scc = r != 0;
            }};
        }
        match name {
            "s_mov_b32" => {
                let v = a32(self, 0)?;
                set(self, v)
            }
            "s_mov_b64" => {
                let v = self.src64(src[0])?;
                self.put64(d.unwrap(), v)
            }
            "s_not_b32" => {
                let r = !a32(self, 0)?;
                set(self, r);
                self.scc = r != 0;
            }
            "s_abs_i32" => {
                let r = (a32(self, 0)? as i32).wrapping_abs() as u32;
                set(self, r);
                self.scc = r != 0;
            }
            "s_brev_b32" => {
                let r = a32(self, 0)?.reverse_bits();
                set(self, r)
            }
            "s_bcnt1_i32_b32" => {
                let r = a32(self, 0)?.count_ones();
                set(self, r);
                self.scc = r != 0;
            }
            "s_bcnt0_i32_b32" => {
                let r = a32(self, 0)?.count_zeros();
                set(self, r);
                self.scc = r != 0;
            }
            "s_ff1_i32_b32" => {
                let a = a32(self, 0)?;
                set(self, if a == 0 { u32::MAX } else { a.trailing_zeros() })
            }
            "s_flbit_i32_b32" => {
                let a = a32(self, 0)?;
                set(self, if a == 0 { u32::MAX } else { a.leading_zeros() })
            }
            "s_sext_i32_i8" => {
                let a = a32(self, 0)?;
                set(self, a as u8 as i8 as i32 as u32)
            }
            "s_sext_i32_i16" => {
                let a = a32(self, 0)?;
                set(self, a as u16 as i16 as i32 as u32)
            }
            "s_cmov_b32" => {
                if self.scc {
                    let v = a32(self, 0)?;
                    set(self, v)
                }
            }
            "s_add_u32" => {
                let (a, b) = (a32(self, 0)?, a32(self, 1)?);
                let (r, c) = a.overflowing_add(b);
                set(self, r);
                self.scc = c;
            }
            "s_sub_u32" => {
                let (a, b) = (a32(self, 0)?, a32(self, 1)?);
                let (r, c) = a.overflowing_sub(b);
                set(self, r);
                self.scc = c;
            }
            "s_add_i32" => {
                let (a, b) = (a32(self, 0)? as i32, a32(self, 1)? as i32);
                let (r, o) = a.overflowing_add(b);
                set(self, r as u32);
                self.scc = o;
            }
            "s_sub_i32" => {
                let (a, b) = (a32(self, 0)? as i32, a32(self, 1)? as i32);
                let (r, o) = a.overflowing_sub(b);
                set(self, r as u32);
                self.scc = o;
            }
            "s_addc_u32" => {
                let (a, b, c) = (a32(self, 0)?, a32(self, 1)?, u32::from(self.scc));
                let wide = u64::from(a) + u64::from(b) + u64::from(c);
                set(self, wide as u32);
                self.scc = wide >> 32 != 0;
            }
            "s_subb_u32" => {
                let (a, b, c) = (a32(self, 0)?, a32(self, 1)?, u32::from(self.scc));
                let wide = i64::from(a) - i64::from(b) - i64::from(c);
                set(self, wide as u32);
                self.scc = wide < 0;
            }
            "s_min_i32" | "s_max_i32" => {
                let (a, b) = (a32(self, 0)? as i32, a32(self, 1)? as i32);
                let r = if name == "s_min_i32" { a.min(b) } else { a.max(b) };
                set(self, r as u32);
                self.scc = r == a;
            }
            "s_min_u32" | "s_max_u32" => {
                let (a, b) = (a32(self, 0)?, a32(self, 1)?);
                let r = if name == "s_min_u32" { a.min(b) } else { a.max(b) };
                set(self, r);
                self.scc = r == a;
            }
            "s_cselect_b32" => {
                let (a, b) = (a32(self, 0)?, a32(self, 1)?);
                set(self, if self.scc { a } else { b })
            }
            "s_cselect_b64" => {
                let (a, b) = (self.src64(src[0])?, self.src64(src[1])?);
                self.put64(d.unwrap(), if self.scc { a } else { b })
            }
            "s_and_b32" => logic32!(|a, b| a & b),
            "s_or_b32" => logic32!(|a, b| a | b),
            "s_xor_b32" => logic32!(|a, b| a ^ b),
            "s_andn2_b32" => logic32!(|a, b| a & !b),
            "s_orn2_b32" => logic32!(|a, b| a | !b),
            "s_nand_b32" => logic32!(|a: u32, b| !(a & b)),
            "s_nor_b32" => logic32!(|a: u32, b| !(a | b)),
            "s_xnor_b32" => logic32!(|a: u32, b| !(a ^ b)),
            "s_and_b64" => logic64!(|a, b| a & b),
            "s_or_b64" => logic64!(|a, b| a | b),
            "s_xor_b64" => logic64!(|a, b| a ^ b),
            "s_andn2_b64" => logic64!(|a, b| a & !b),
            "s_orn2_b64" => logic64!(|a, b| a | !b),
            "s_nand_b64" => logic64!(|a: u64, b| !(a & b)),
            "s_nor_b64" => logic64!(|a: u64, b| !(a | b)),
            "s_xnor_b64" => logic64!(|a: u64, b| !(a ^ b)),
            "s_lshl_b32" => logic32!(|a: u32, b: u32| a << (b & 31)),
            "s_lshr_b32" => logic32!(|a: u32, b: u32| a >> (b & 31)),
            "s_ashr_i32" => logic32!(|a: u32, b: u32| ((a as i32) >> (b & 31)) as u32),
            "s_bfm_b32" => {
                let (w, o) = (a32(self, 0)? & 31, a32(self, 1)? & 31);
                set(self, ((1u32 << w).wrapping_sub(1)) << o)
            }
            "s_mul_i32" => {
                let r = a32(self, 0)?.wrapping_mul(a32(self, 1)?);
                set(self, r)
            }
            "s_mul_hi_u32" => {
                let r = (u64::from(a32(self, 0)?) * u64::from(a32(self, 1)?) >> 32) as u32;
                set(self, r)
            }
            "s_mul_hi_i32" => {
                let r = (i64::from(a32(self, 0)? as i32) * i64::from(a32(self, 1)? as i32) >> 32) as u32;
                set(self, r)
            }
            "s_absdiff_i32" => {
                let (a, b) = (a32(self, 0)? as i32, a32(self, 1)? as i32);
                let r = a.wrapping_sub(b).wrapping_abs() as u32;
                set(self, r);
                self.scc = r != 0;
            }
            "s_bfe_u32" | "s_bfe_i32" => {
                let (a, spec) = (a32(self, 0)?, a32(self, 1)?);
                let (off, width) = (spec & 31, (spec >> 16) & 0x7f);
                let field = if width == 0 { 0 } else if width >= 32 { a >> off } else { (a >> off) & ((1 << width) - 1) };
                let r = if name == "s_bfe_i32" && width != 0 && width < 32 {
                    ((field << (32 - width)) as i32 >> (32 - width)) as u32
                } else {
                    field
                };
                set(self, r);
                self.scc = r != 0;
            }
            "s_lshl1_add_u32" | "s_lshl2_add_u32" | "s_lshl3_add_u32" | "s_lshl4_add_u32" => {
                let n = name.as_bytes()[6] - b'0';
                let wide = (u64::from(a32(self, 0)?) << n) + u64::from(a32(self, 1)?);
                set(self, wide as u32);
                self.scc = wide >> 32 != 0;
            }
            "s_pack_ll_b32_b16" => {
                let r = (a32(self, 0)? & 0xffff) | (a32(self, 1)? << 16);
                set(self, r)
            }
            "s_pack_hh_b32_b16" => {
                let r = (a32(self, 0)? >> 16) | (a32(self, 1)? & 0xffff_0000);
                set(self, r)
            }
            "s_and_saveexec_b64" | "s_or_saveexec_b64" => {
                let (old, s) = (self.exec(), self.src64(src[0])?);
                self.put64(d.unwrap(), old);
                let new = if name == "s_and_saveexec_b64" { s & old } else { s | old } & self.lane_mask();
                self.set_exec(new);
                self.scc = new != 0;
            }
            "s_movk_i32" => set(self, imm.ok_or_else(un)? as i16 as i32 as u32),
            "s_addk_i32" => {
                let a = self.src(dst.ok_or_else(un)?, 0)?;
                let (r, o) = (a as i32).overflowing_add(imm.ok_or_else(un)? as i16 as i32);
                set(self, r as u32);
                self.scc = o;
            }
            "s_cmp_eq_u32" | "s_cmp_lg_u32" | "s_cmp_gt_u32" | "s_cmp_ge_u32" | "s_cmp_lt_u32" | "s_cmp_le_u32" => {
                let (a, b) = (a32(self, 0)?, a32(self, 1)?);
                self.scc = compare(&name[6..8], a.cmp(&b));
            }
            "s_cmp_eq_i32" | "s_cmp_lg_i32" | "s_cmp_gt_i32" | "s_cmp_ge_i32" | "s_cmp_lt_i32" | "s_cmp_le_i32" => {
                let (a, b) = (a32(self, 0)? as i32, a32(self, 1)? as i32);
                self.scc = compare(&name[6..8], a.cmp(&b));
            }
            _ => return Err(un()),
        }
        Ok(())
    }

    fn vector(&mut self, name: &str, v: &Valu) -> Result<(), Unmodelled> {
        let un = || Unmodelled(name.into());
        let exec = self.exec();
        // Lane-mask results and cross-lane reads first.
        if let Some(rest) = name.strip_prefix("v_cmp") {
            let (rest, writes_exec) = match rest.strip_prefix('x') {
                Some(r) => (r, true),
                None => (rest, false),
            };
            let rest = rest.strip_prefix('_').ok_or_else(un)?;
            let (op, ty) = rest.split_once('_').ok_or_else(un)?;
            let mut mask = 0u64;
            for lane in 0..self.lanes() {
                if exec >> lane & 1 == 0 {
                    continue;
                }
                let a = self.vsrc(v, 0, lane)?;
                let b = self.vsrc(v, 1, lane)?;
                let hit = match ty {
                    "u32" => compare(op, a.cmp(&b)),
                    "i32" => compare(op, (a as i32).cmp(&(b as i32))),
                    "f32" => float_compare(op, f32::from_bits(a), f32::from_bits(b)).ok_or_else(un)?,
                    _ => return Err(un()),
                };
                mask |= u64::from(hit) << lane;
            }
            if writes_exec {
                self.set_exec(mask);
            }
            let to = match (writes_exec, v.dst) {
                (_, Some(Operand::Scalar { code, .. })) if !writes_exec || code != 125 => Some(usize::from(code)),
                _ => None,
            };
            if let Some(c) = to.filter(|_| !writes_exec || v.dst.is_some()) {
                if c != 125 {
                    self.s[c] = mask as u32;
                    if self.wave64 {
                        self.s[c + 1] = (mask >> 32) as u32;
                    }
                }
            }
            return Ok(());
        }
        match name {
            "v_readfirstlane_b32" => {
                // With no lane enabled the first lane is lane 0.
                let lane = if exec == 0 { 0 } else { exec.trailing_zeros() as usize };
                let value = self.vsrc(v, 0, lane)?;
                self.put32(v.dst.ok_or_else(un)?, value);
                return Ok(());
            }
            "v_readlane_b32" => {
                let select = self.vsrc(v, 1, 0)? as usize & if self.wave64 { 63 } else { 31 };
                let value = self.vsrc(v, 0, select)?;
                self.put32(v.dst.ok_or_else(un)?, value);
                return Ok(());
            }
            _ => {}
        }
        for lane in 0..self.lanes() {
            if exec >> lane & 1 == 0 {
                continue;
            }
            let a = || self.vsrc(v, 0, lane);
            let b = || self.vsrc(v, 1, lane);
            let c = || self.vsrc(v, 2, lane);
            let f = |x: u32| f32::from_bits(x);
            let r: u32 = match name {
                "v_mov_b32" => a()?,
                "v_not_b32" => !a()?,
                "v_add_nc_u32" => a()?.wrapping_add(b()?),
                "v_sub_nc_u32" => a()?.wrapping_sub(b()?),
                "v_subrev_nc_u32" => b()?.wrapping_sub(a()?),
                "v_and_b32" => a()? & b()?,
                "v_or_b32" => a()? | b()?,
                "v_xor_b32" => a()? ^ b()?,
                "v_lshlrev_b32" => b()? << (a()? & 31),
                "v_lshrrev_b32" => b()? >> (a()? & 31),
                "v_ashrrev_i32" => ((b()? as i32) >> (a()? & 31)) as u32,
                "v_min_u32" => a()?.min(b()?),
                "v_max_u32" => a()?.max(b()?),
                "v_min_i32" => (a()? as i32).min(b()? as i32) as u32,
                "v_max_i32" => (a()? as i32).max(b()? as i32) as u32,
                "v_mul_lo_u32" => a()?.wrapping_mul(b()?),
                "v_mul_hi_u32" => (u64::from(a()?) * u64::from(b()?) >> 32) as u32,
                "v_mul_hi_i32" => (i64::from(a()? as i32) * i64::from(b()? as i32) >> 32) as u32,
                "v_mul_u32_u24" => (a()? & 0xff_ffff).wrapping_mul(b()? & 0xff_ffff),
                "v_add_f32" => (f(a()?) + f(b()?)).to_bits(),
                "v_sub_f32" => (f(a()?) - f(b()?)).to_bits(),
                "v_subrev_f32" => (f(b()?) - f(a()?)).to_bits(),
                "v_mul_f32" => (f(a()?) * f(b()?)).to_bits(),
                "v_fma_f32" => f(a()?).mul_add(f(b()?), f(c()?)).to_bits(),
                "v_cvt_f32_u32" => (a()? as f32).to_bits(),
                "v_cvt_f32_i32" => (a()? as i32 as f32).to_bits(),
                "v_cvt_u32_f32" => f(a()?) as u32,
                "v_cvt_i32_f32" => f(a()?) as i32 as u32,
                "v_cndmask_b32" => {
                    let mask = match v.src.get(2) {
                        Some(Operand::Scalar { code, .. }) => {
                            let c = usize::from(*code);
                            u64::from(self.s[c]) | if self.wave64 { u64::from(self.s[c + 1]) << 32 } else { 0 }
                        }
                        _ => self.vcc(),
                    };
                    if mask >> lane & 1 != 0 { b()? } else { a()? }
                }
                "v_bfe_u32" => {
                    let (off, width) = (b()? & 31, c()? & 31);
                    (a()? >> off) & ((1u32 << width).wrapping_sub(1))
                }
                "v_bfi_b32" => (a()? & b()?) | (!a()? & c()?),
                "v_mbcnt_lo_u32_b32" => {
                    let below = if lane >= 32 { u32::MAX } else { (1u32 << lane).wrapping_sub(1) };
                    (a()? & below).count_ones() + b()?
                }
                "v_mbcnt_hi_u32_b32" => {
                    let below = if lane >= 32 { (1u32 << (lane - 32)).wrapping_sub(1) } else { 0 };
                    (a()? & below).count_ones() + b()?
                }
                _ => return Err(un()),
            };
            let r = if v.clamp && name.ends_with("_f32") { f(r).clamp(0.0, 1.0).to_bits() } else { r };
            match v.dst {
                Some(Operand::Vector { reg, .. }) => self.v[lane][usize::from(reg)] = r,
                _ => return Err(un()),
            }
        }
        Ok(())
    }

    /// Source `k` of a VALU instruction with its negate and absolute modifiers applied to floats.
    fn vsrc(&self, v: &Valu, k: usize, lane: usize) -> Result<u32, Unmodelled> {
        let op = *v.src.get(k).ok_or_else(|| Unmodelled("missing source".into()))?;
        let raw = self.src(op, lane)?;
        let (neg, abs) = (v.neg >> k & 1 != 0, v.abs >> k & 1 != 0);
        Ok(match (neg, abs) {
            (false, false) => raw,
            (n, a) => {
                let mut x = f32::from_bits(raw);
                if a {
                    x = x.abs();
                }
                if n {
                    x = -x;
                }
                x.to_bits()
            }
        })
    }
}

fn compare(op: &str, ord: std::cmp::Ordering) -> bool {
    use std::cmp::Ordering::*;
    match op {
        "eq" => ord == Equal,
        "lg" | "ne" => ord != Equal,
        "gt" => ord == Greater,
        "ge" => ord != Less,
        "lt" => ord == Less,
        "le" => ord != Greater,
        _ => false,
    }
}

/// The ordered float compares (false when either is NaN) and their unordered "n" forms.
fn float_compare(op: &str, a: f32, b: f32) -> Option<bool> {
    Some(match op {
        "eq" => a == b,
        "lg" => a < b || a > b,
        "gt" => a > b,
        "ge" => a >= b,
        "lt" => a < b,
        "le" => a <= b,
        "neq" => !(a == b),
        "nlt" => !(a < b),
        "ngt" => !(a > b),
        "nge" => !(a >= b),
        "nle" => !(a <= b),
        "nlg" => !(a < b || a > b),
        "o" => !(a.is_nan() || b.is_nan()),
        "u" => a.is_nan() || b.is_nan(),
        _ => return None,
    })
}

// ---- encoders (the minimum the tests need) -------------------------------------------------

const S_ENDPGM: u32 = 0xBF81_0000;
/// SOP2: `s_<op> sdst, ssrc0, ssrc1`.
fn sop2(op: u32, dst: u32, a: u32, b: u32) -> u32 {
    0b10 << 30 | op << 23 | dst << 16 | b << 8 | a
}
/// SOP1: `s_<op> sdst, ssrc0`.
fn sop1(op: u32, dst: u32, a: u32) -> u32 {
    0b1011_1110_1 << 23 | dst << 16 | op << 8 | a
}
/// SOPC: `s_cmp_<op> ssrc0, ssrc1`.
fn sopc(op: u32, a: u32, b: u32) -> u32 {
    0b1011_1111_0 << 23 | op << 16 | b << 8 | a
}
/// VOP2: `v_<op> vdst, src0, vsrc1`.
fn vop2(op: u32, dst: u32, src0: u32, vsrc1: u32) -> u32 {
    op << 25 | dst << 17 | vsrc1 << 9 | src0
}
/// VOP1: `v_<op> vdst, src0`.
fn vop1(op: u32, dst: u32, src0: u32) -> u32 {
    0b0111111 << 25 | dst << 17 | op << 9 | src0
}
/// VOPC: `v_cmp_<op> vcc, src0, vsrc1`.
fn vopc(op: u32, src0: u32, vsrc1: u32) -> u32 {
    0b0111110 << 25 | op << 17 | vsrc1 << 9 | src0
}
const S: u32 = 0;
const V: u32 = 256;
const INLINE: u32 = 128;

fn run(wave64: bool, setup: impl FnOnce(&mut Wave), mut code: Vec<u32>) -> Wave {
    code.push(S_ENDPGM);
    let mut w = Wave::new(wave64);
    setup(&mut w);
    w.run(&code).unwrap_or_else(|e| panic!("{e:?}"));
    w
}

// opcode numbers are checked against the decoder's names in `encoders_name_what_they_mean`.
const SOP2_ADD_U32: u32 = 0x00;
const SOP2_SUB_U32: u32 = 0x01;
const SOP2_ADD_I32: u32 = 0x02;
const SOP2_ADDC_U32: u32 = 0x04;
const SOP2_AND_B32: u32 = 0x0e;
const SOP2_LSHL_B32: u32 = 0x1e;
const SOP2_LSHR_B32: u32 = 0x20;
const SOP2_ASHR_I32: u32 = 0x22;
const SOP2_BFE_U32: u32 = 0x27;
const SOP1_MOV_B32: u32 = 0x03;

fn name_of(word: u32, wave64: bool) -> String {
    let bytes = word.to_le_bytes();
    let mut code = bytes.to_vec();
    code.extend_from_slice(&S_ENDPGM.to_le_bytes());
    gfx10::decode(&code).unwrap()[0].text(wave64).split_whitespace().next().unwrap().to_owned()
}

#[test]
fn encoders_name_what_they_mean() {
    for (word, want) in [
        (sop2(SOP2_ADD_U32, 0, 1, 2), "s_add_u32"),
        (sop2(SOP2_ADDC_U32, 0, 1, 2), "s_addc_u32"),
        (sop2(SOP2_ASHR_I32, 0, 1, 2), "s_ashr_i32"),
        (sop2(SOP2_BFE_U32, 0, 1, 2), "s_bfe_u32"),
        (sop1(SOP1_MOV_B32, 0, 1), "s_mov_b32"),
        (sopc(0x0a, 0, 1), "s_cmp_lt_u32"),
        (vop2(0x25, 1, 2, 3), "v_add_nc_u32"),
        (vop1(0x01, 1, 2), "v_mov_b32"),
        (vopc(0xc4, 0, 1), "v_cmp_gt_u32"),
    ] {
        assert_eq!(name_of(word, true), want, "{word:#010x}");
    }
}

#[test]
fn scalar_carries_and_logic_flags() {
    // s0 = 0xffffffff + 1: result 0, carry out in SCC.
    let w = run(true, |w| w.s[0] = u32::MAX, vec![sop2(SOP2_ADD_U32, 1, S, INLINE + 1)]);
    assert_eq!((w.s[1], w.scc), (0, true));
    // signed overflow sets SCC, unsigned subtraction borrow too.
    let w = run(true, |w| w.s[0] = i32::MAX as u32, vec![sop2(SOP2_ADD_I32, 1, S, INLINE + 1)]);
    assert_eq!((w.s[1], w.scc), (0x8000_0000, true));
    let w = run(true, |w| w.s[0] = 0, vec![sop2(SOP2_SUB_U32, 1, S, INLINE + 1)]);
    assert_eq!((w.s[1], w.scc), (u32::MAX, true));
    // addc consumes SCC; AND sets SCC to "non zero".
    let w = run(true, |w| (w.s[0], w.s[2], w.scc) = (5, 7, true), vec![sop2(SOP2_ADDC_U32, 1, S, S + 2)]);
    assert_eq!((w.s[1], w.scc), (13, false));
    let w = run(true, |w| (w.s[0], w.s[2]) = (0xf0, 0x0f), vec![sop2(SOP2_AND_B32, 1, S, S + 2)]);
    assert_eq!((w.s[1], w.scc), (0, false));
}

#[test]
fn scalar_shifts_use_the_low_five_bits() {
    let w = run(true, |w| (w.s[0], w.s[2]) = (1, 33), vec![sop2(SOP2_LSHL_B32, 1, S, S + 2)]);
    assert_eq!(w.s[1], 2);
    let w = run(true, |w| (w.s[0], w.s[2]) = (0x8000_0000, 35), vec![sop2(SOP2_LSHR_B32, 1, S, S + 2)]);
    assert_eq!(w.s[1], 0x1000_0000);
    let w = run(true, |w| (w.s[0], w.s[2]) = (0x8000_0000, 31), vec![sop2(SOP2_ASHR_I32, 1, S, S + 2)]);
    assert_eq!(w.s[1], u32::MAX);
}

#[test]
fn bitfield_extract_edges() {
    // offset 4, width 8 from 0xabcd1234 -> 0x23; width 0 -> 0; width 32 -> everything above the offset.
    let spec = |off: u32, width: u32| off | width << 16;
    for (off, width, want) in [(4, 8, 0x23), (0, 0, 0), (0, 32, 0xabcd_1234), (8, 32, 0x00ab_cd12), (28, 8, 0xa)] {
        let w = run(true, |w| (w.s[0], w.s[2]) = (0xabcd_1234, spec(off, width)), vec![sop2(SOP2_BFE_U32, 1, S, S + 2)]);
        assert_eq!(w.s[1], want, "off {off} width {width}");
    }
}

#[test]
fn compares_and_branches_follow_scc() {
    // if (s0 < s1) s2 = 1 else s2 = 2, written with a branch over the first move.
    let prog = |a: u32, b: u32| {
        run(
            true,
            |w| (w.s[0], w.s[1]) = (a, b),
            vec![
                sopc(0x0a, S, S + 1),                // s_cmp_lt_u32 s0, s1
                0xBF85_0002,                          // s_cbranch_scc1 +2
                sop1(SOP1_MOV_B32, 2, INLINE + 2),   // s_mov_b32 s2, 2
                0xBF82_0001,                          // s_branch +1
                sop1(SOP1_MOV_B32, 2, INLINE + 1),   // s_mov_b32 s2, 1
            ],
        )
        .s[2]
    };
    assert_eq!(prog(1, 2), 1);
    assert_eq!(prog(2, 1), 2);
    assert_eq!(prog(3, 3), 2);
}

#[test]
fn vector_write_back_leaves_disabled_lanes_alone() {
    let w = run(
        true,
        |w| {
            for l in 0..64 {
                w.v[l][0] = l as u32;
                w.v[l][1] = 1000;
            }
            w.set_exec(0x00ff_00ff_00ff_00ff);
        },
        vec![vop2(0x25, 1, V, 1)], // v_add_nc_u32 v1, v0, v1
    );
    for l in 0..64 {
        let on = (l / 8) % 2 == 0;
        assert_eq!(w.v[l][1], if on { 1000 + l as u32 } else { 1000 }, "lane {l}");
    }
}

#[test]
fn compare_writes_a_mask_that_cndmask_uses() {
    // vcc = lanes whose v0 > 3; v2 = vcc ? v0 : 99.
    let w = run(
        false,
        |w| {
            for l in 0..32 {
                w.v[l][0] = l as u32;
                w.v[l][1] = 99;
            }
        },
        vec![vopc(0xc4, INLINE + 3, 0), vop2(0x01, 2, V + 1, 0)],
    );
    // v_cmp_gt_u32 vcc, 3, v0 is true where 3 > v0: lanes 0..=2.
    assert_eq!(w.vcc(), 0b111);
    for l in 0..32 {
        assert_eq!(w.v[l][2], if l < 3 { l as u32 } else { 99 }, "lane {l}");
    }
}

#[test]
fn readfirstlane_with_empty_exec_reads_lane_zero() {
    // The case behind the RTX 50 block corruption (larp #5793): no lane is enabled, the first
    // lane is lane 0 (not an unspecified lane).
    let setup = |w: &mut Wave| {
        for l in 0..w.lanes() {
            w.v[l][0] = 100 + l as u32;
        }
    };
    let w = run(true, |w| { setup(w); w.set_exec(0); }, vec![vop1(0x02, 5, V)]);
    assert_eq!(w.s[5], 100);
    let w = run(true, |w| { setup(w); w.set_exec(1 << 37); }, vec![vop1(0x02, 5, V)]);
    assert_eq!(w.s[5], 137, "the first enabled lane, here in the upper half");
    let w = run(false, |w| { setup(w); w.set_exec(0b1000); }, vec![vop1(0x02, 5, V)]);
    assert_eq!(w.s[5], 103);
}

#[test]
fn saveexec_masks_and_reports() {
    // s_and_saveexec_b64 s[2:3], vcc: exec &= vcc, old exec saved, SCC = new exec != 0.
    let w = run(
        true,
        |w| {
            w.s[VCC_LO] = 0xf0f0_f0f0;
            w.s[VCC_LO + 1] = 0;
        },
        vec![sop1(0x24, 2, 106)],
    );
    assert_eq!(w.exec(), 0xf0f0_f0f0);
    assert_eq!((w.s[2], w.s[3]), (u32::MAX, u32::MAX));
    assert!(w.scc);
}

#[test]
fn float_compares_treat_nan_as_unordered() {
    let nan = f32::NAN;
    for (op, a, b, want) in [
        ("lt", 1.0, 2.0, true),
        ("lt", nan, 2.0, false),
        ("nlt", nan, 2.0, true),
        ("neq", nan, nan, true),
        ("eq", nan, nan, false),
        ("o", nan, 1.0, false),
        ("u", nan, 1.0, true),
        ("ge", 2.0, 2.0, true),
        ("lg", 0.0, -0.0, false),
    ] {
        assert_eq!(float_compare(op, a, b), Some(want), "{op} {a} {b}");
    }
}

/// The coverage table of the plan's M1.1: for every named opcode, whether the reference models
/// it. Printed with `--nocapture`; the test pins only that the modelled set never shrinks.
#[test]
fn coverage_of_the_opcode_tables() {
    let probe = |name: &str| -> bool {
        // An opcode is modelled when the interpreter has a case for its name: ask it with
        // operands that would panic or fail only if the case did not exist.
        let mut w = Wave::new(true);
        let dst = if name.contains("readfirstlane") { Operand::Scalar { code: 0, dwords: 1 } } else { Operand::Vector { reg: 0, dwords: 1 } };
        let v = Valu { src: vec![Operand::Const(128), Operand::Const(128), Operand::Const(128)], dst: Some(dst), ..Valu::default() };
        let scalar = w.scalar(name, Some(Operand::Scalar { code: 0, dwords: 1 }), &[Operand::Const(129), Operand::Const(129)], Some(1));
        let vector = w.vector(name, &v);
        !matches!(scalar, Err(Unmodelled(ref n)) if n == name) || !matches!(vector, Err(Unmodelled(ref n)) if n == name)
    };
    let modelled: Vec<&str> = [
        "s_mov_b32", "s_add_u32", "s_and_b32", "s_lshl_b32", "s_bfe_u32", "v_mov_b32", "v_add_nc_u32", "v_cndmask_b32",
        "v_readfirstlane_b32", "v_cmp_gt_u32", "s_cmp_lt_u32", "s_and_saveexec_b64",
    ]
    .into_iter()
    .filter(|n| probe(n))
    .collect();
    assert_eq!(modelled.len(), 12, "every sentinel opcode stays modelled: {modelled:?}");
    assert!(!probe("v_rcp_f32"), "an opcode not modelled is reported, not guessed");
    let _ = (Encoding::Sop2, Instruction::name);
}

// ---- the scalar subset of the IR, evaluated with the same per-instruction semantics ----

mod ssa {
    use super::*;
    use larp_shader::ir::{self, Exit, Reg};
    use std::collections::HashMap;

    /// Walks the SSA program from block 0 on the path the values choose, running each
    /// instruction through [`Wave::step`] with exactly the register values the IR says it
    /// reads, and returns the final value of s0..s7 and SCC along the path.
    pub fn evaluate(p: &ir::Program, init: &[u32; 8]) -> Result<([u32; 8], bool), Unmodelled> {
        let wave64 = p.wave64;
        let mut values: HashMap<ir::Value, u32> = HashMap::new();
        let mut cur: HashMap<Reg, u32> = HashMap::new();
        let mask = if wave64 { u64::MAX } else { u64::from(u32::MAX) };
        for (reg, v) in &p.inputs {
            let x = match *reg {
                Reg::S(n) if n < 8 => init[n as usize],
                Reg::S(126) => mask as u32,
                Reg::S(127) => (mask >> 32) as u32,
                _ => 0,
            };
            values.insert(*v, x);
            cur.insert(*reg, x);
        }
        let (mut at, mut from) = (0usize, None::<usize>);
        for _ in 0..10_000 {
            let b = &p.blocks[at];
            if let Some(from) = from {
                let k = b.preds.iter().position(|&q| q == from).expect("edge in preds");
                let incoming: Vec<(Reg, u32)> = b.phis.iter().map(|ph| (ph.reg, values[&ph.args[k]])).collect();
                for (ph, (reg, x)) in b.phis.iter().zip(incoming) {
                    values.insert(ph.value, x);
                    cur.insert(reg, x);
                }
            }
            let mut taken = None;
            for (n, inst) in b.insts.iter().enumerate() {
                let mut w = Wave::new(wave64);
                w.s = [0; 128];
                for (reg, v) in &inst.reads {
                    match *reg {
                        Reg::S(n) if (n as usize) < 128 => w.s[n as usize] = values[v],
                        Reg::Scc => w.scc = values[v] != 0,
                        _ => return Err(Unmodelled(format!("{reg:?} read by {}", inst.name()))),
                    }
                }
                let next = inst.machine.offset + 4 * inst.machine.words.len();
                let to = w.step(&inst.machine, inst.name(), next)?;
                for (reg, v) in &inst.writes {
                    let x = match *reg {
                        Reg::S(n) if (n as usize) < 128 => w.s[n as usize],
                        Reg::Scc => u32::from(w.scc),
                        _ => return Err(Unmodelled(format!("{reg:?} written by {}", inst.name()))),
                    };
                    values.insert(*v, x);
                    cur.insert(*reg, x);
                }
                if n + 1 == b.insts.len() {
                    taken = to.map(|t| t != next);
                }
            }
            let to = match b.exit {
                Exit::End => break,
                Exit::Jump(t) => t,
                Exit::Branch { taken: t, not_taken } => {
                    if taken.expect("a branch block ends in its branch") { t } else { not_taken }
                }
                Exit::Indirect => return Err(Unmodelled("indirect".into())),
            };
            (from, at) = (Some(at), to);
        }
        let mut s = *init;
        for (n, x) in s.iter_mut().enumerate() {
            if let Some(v) = cur.get(&Reg::S(n as u8)) {
                *x = *v;
            }
        }
        Ok((s, cur.get(&Reg::Scc).is_some_and(|&x| x != 0)))
    }
}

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

fn random_alu(r: &mut Rng) -> u32 {
    const OPS: [u32; 10] = [0x00, 0x01, 0x02, 0x04, 0x0e, 0x10, 0x12, 0x1e, 0x20, 0x22];
    sop2(OPS[r.below(10) as usize], r.below(8), r.below(8), if r.below(3) == 0 { 128 + r.below(40) } else { r.below(8) })
}

fn random_scalar_program(r: &mut Rng) -> Vec<u32> {
    let mut code = Vec::new();
    for _ in 0..1 + r.below(6) {
        if r.below(3) == 0 {
            let (then_n, else_n) = (1 + r.below(3), 1 + r.below(3));
            code.push(sopc(0x07, r.below(8), r.below(8)));
            code.push(0xBF85_0000 | (else_n + 1));
            for _ in 0..else_n {
                code.push(random_alu(r));
            }
            code.push(0xBF82_0000 | then_n);
            for _ in 0..then_n {
                code.push(random_alu(r));
            }
        } else {
            for _ in 0..1 + r.below(4) {
                code.push(random_alu(r));
            }
        }
    }
    code
}

#[test]
fn ssa_form_computes_what_the_reference_wave_computes() {
    let mut r = Rng(0xA076_1D64_78BD_642F);
    for seed in 0..1500 {
        let code = random_scalar_program(&mut r);
        let init: [u32; 8] = std::array::from_fn(|_| r.next());
        for wave64 in [false, true] {
            let mut w = run(wave64, |w| w.s[..8].copy_from_slice(&init), code.clone());
            let mut full = code.clone();
            full.push(S_ENDPGM);
            let bytes: Vec<u8> = full.iter().flat_map(|x| x.to_le_bytes()).collect();
            let p = larp_shader::ir::build(&bytes, wave64, 0).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
            let (s, scc) = ssa::evaluate(&p, &init).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
            assert_eq!(s[..], w.s[..8], "seed {seed} wave64={wave64}: s0..s7");
            assert_eq!(scc, w.scc, "seed {seed} wave64={wave64}: scc");
            w.steps = 0;
        }
    }
}
