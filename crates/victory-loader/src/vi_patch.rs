//! Two of ZiZc3's VI-Patch effects for the PS5 build (github.com/ZiZc3/VI-Patch,
//! PPSA38500 1.002.001), found again in the Xbox build: no lens flare
//! (`VICTORY_NO_LENS_FLARE=1`) and no vignette when aiming or moving fast
//! (`VICTORY_NO_AIM_VIGNETTE=1`). Each is off without its switch. And the
//! sun's shadows' reach, set while playing (`VICTORY_SHADOW_CONTROL=1`, the
//! menu's "Shadows": far cascade and distance; added 2026-11-30).
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets):
//!
//! - Timecycle modifiers (common.rpf's `timecycle_modifier_data`) are found
//!   by the joaat hash of their lower-case name in the modifier set at
//!   +0xab468c0 by +0x494d20 (`rcx` the set, `edx` the hash; null if none),
//!   and +0x52a9890 applies one to this frame (`rcx` the modifier, `xmm1`
//!   the strength, `r8d` -1). +0x5fc6ed8 is the 1.0 the title passes.
//! - +0x494db0 runs this frame's post-effect modifiers. At +0x494dcb it
//!   calls +0x494eb0, which in performance mode applies
//!   `OPTI_action_performance_mode` (shorter light falloff, fewer shadow
//!   cascades) and `OPTI_nightLightingMap_DL_OFF_driving`. VI-Patch's "No
//!   lens flare" takes that slot over on the PS5 (the performance mode's
//!   modifier is lost). Here the call goes to code of ours that makes it,
//!   then applies `PhotoMode_LensFlaresMin` (`postfx_lens_flares_intensity`
//!   0) at full strength, every frame.
//! - +0x496970 applies the exposure spot meter's modifiers by the camera's
//!   state: `SPOTMETER_aiming` (+0x496aaf, when aiming) and `SPOTMETER_fast`
//!   or `SPOTMETER_fast_vignettefix` (+0x496b47, when moving fast). Both
//!   bring a black vignette (intensity 0.6 and 1.0, radii 0.3-2.0 and
//!   0.25-2.5) and move the spot the exposure is metered on. VI-Patch's "No
//!   Vignette" skips both blocks; so does this (their `jne` become `jmp`).
//!   `VICTORY_NO_VIGNETTE` strips the composite's vignette in the shaders;
//!   this also keeps the exposure as it is outside those moments.
//! - Shadows: `OPTI_action_performance_mode` sets `dir_shadow_cascade2_scale`
//!   0, so the sun's third cascade is gone and shadows end in a line ahead
//!   (the user's report, 2026-11-30). The slot's tail ([`PERF_TAIL_AT`])
//!   applies it at the strength `[rsi+1f4h]`; with the control it goes to
//!   code of ours that applies it at that strength times `1 - far`, `far`
//!   being the menu's "Far shadow cascade" (0: the game's performance mode
//!   as it is; 1: the cascade whole, and local lights' shadows as in quality
//!   mode). And the post-effect stub applies `buildingTOP` (only
//!   `dir_shadow_distance_multiplier` 2.5) at the strength that takes the
//!   multiplier to the menu's "Shadow distance" (1 to 2.5). Both are read
//!   every frame from the menu's numbers.
//!
//! Each site's bytes are compared before anything is written; another
//! build of the title is left alone and said so.

pub use crate::title_quality::Patched;

/// `mov rcx, [rip+...] ; call +0x494eb0`: the lens-flare slot's call.
pub const FLARE_CALL_AT: usize = 0x49_4dc4;
pub const FLARE_CALL: [u8; 12] = [0x48, 0x8b, 0x0d, 0xc5, 0xab, 0x6e, 0x0a, 0xe8, 0xe0, 0x00, 0x00, 0x00];
/// The function it calls (performance mode's modifiers).
pub const FLARE_SLOT: usize = 0x49_4eb0;
/// Finds a modifier by hash in a set.
pub const FIND: usize = 0x49_4d20;
/// Applies a modifier to this frame.
pub const APPLY: usize = 0x52a_9890;
/// The modifier set.
pub const SET: usize = 0xab4_68c0;
/// A 1.0 (f32) in the title's constants.
pub const ONE: usize = 0x5fc_6ed8;
/// joaat("photomode_lensflaresmin").
pub const LENS_FLARES_MIN: u32 = 0x17e9_ad94;
/// joaat("buildingtop"): a modifier of the game's that sets
/// `dir_shadow_distance_multiplier` to 2.5 and nothing else.
pub const BUILDING_TOP: u32 = 0xde96_9e50;

/// The performance-mode slot's tail (+0x494eb0's last instructions), reached
/// once `OPTI_action_performance_mode` is found (`rax`): `vmovaps xmm1, xmm6`
/// (its strength, `[rsi+1f4h]`) ; `vmovaps xmm6, [rsp+20h]` ; `mov rcx, rax`
/// ; `mov r8d, -1` ; `add rsp, 30h` ; `pop rsi` ; `jmp +0x52a9890` (apply).
pub const PERF_TAIL_AT: usize = 0x49_4fbf;
pub const PERF_TAIL: [u8; 29] = [
    0xc5, 0xf8, 0x28, 0xce, 0xc5, 0xf8, 0x28, 0x74, 0x24, 0x20, 0x48, 0x89, 0xc1, 0x41, 0xb8, 0xff, 0xff, 0xff, 0xff,
    0x48, 0x83, 0xc4, 0x30, 0x5e, 0xe9, 0xb4, 0x48, 0xe1, 0x04,
];

/// `cmp byte [rip+...], 1 ; jne +27h`: `SPOTMETER_aiming`'s block.
pub const AIM_AT: usize = 0x49_6aaf;
pub const AIM: [u8; 9] = [0x80, 0x3d, 0xf6, 0x0f, 0x70, 0x07, 0x01, 0x75, 0x27];
/// `test al, 40h ; sete cl ; or cl, bl ; test cl, 1 ; jne +43h`:
/// `SPOTMETER_fast`'s block.
pub const FAST_AT: usize = 0x49_6b47;
pub const FAST: [u8; 12] = [0xa8, 0x40, 0x0f, 0x94, 0xc1, 0x08, 0xd9, 0xf6, 0xc1, 0x01, 0x75, 0x43];

/// Times the stubs applied their modifiers (for the log).
pub static PERF_APPLIED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static DISTANCE_APPLIED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether a switch is `1`.
fn on(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v == "1")
}

/// `rel32` from the end of an instruction at `end` to `to`.
fn rel(end: usize, to: usize) -> Option<[u8; 4]> {
    Some(i32::try_from(to as i64 - end as i64).ok()?.to_le_bytes())
}

/// What a modifier of the post-effect stub is applied with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// 1.0.
    One,
    /// From the f32 at this address, `d` (1 to 2.5, the multiple of the
    /// shadows' reach asked for): `(d - 1) / 1.5`, at most 1, and not applied
    /// at 0 or less. `buildingTOP` at that strength takes the multiplier from
    /// 1 to `d`.
    Distance(usize),
}

/// Machine code being put together for address `at`.
struct Code {
    at: usize,
    c: Vec<u8>,
}

impl Code {
    fn new(at: usize) -> Code {
        Code { at, c: Vec::new() }
    }

    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.c.extend_from_slice(b);
        self
    }

    /// A rel32 to `to` that ends the instruction.
    fn rel(&mut self, to: usize) -> Option<&mut Self> {
        let end = self.at + self.c.len() + 4;
        self.c.extend(rel(end, to)?);
        Some(self)
    }

    fn imm64(&mut self, v: usize) -> &mut Self {
        self.c.extend((v as u64).to_le_bytes());
        self
    }

    /// A rel32 set later ([`Code::land`]): its offset.
    fn hole(&mut self) -> usize {
        self.c.extend([0; 4]);
        self.c.len() - 4
    }

    /// Points the rel32 at `hole` here.
    fn land(&mut self, hole: usize) {
        let d = (self.c.len() - (hole + 4)) as i32;
        self.c[hole..hole + 4].copy_from_slice(&d.to_le_bytes());
    }
}

/// The post-effect stub for an image at `base`, at `stub`: `sub rsp, 28h`,
/// the title's call of the slot, then for each modifier `lea rcx, [set] ;
/// mov edx, hash ; call find ; test rax, rax ; je next ; mov rcx, rax ;` its
/// strength into `xmm1` ([`Strength`]) `; mov r8d, -1 ; call apply`, then
/// `add rsp, 28h ; ret`, and after the code the constant 1/1.5. (Called with
/// the stack 8 off 16: 28h makes the calls aligned. Only volatile registers
/// are used, and the caller keeps nothing in them across its call.)
pub fn post_stub(stub: usize, base: usize, mods: &[(u32, Strength)]) -> Option<Vec<u8>> {
    let mut k = Code::new(stub);
    k.bytes(&[0x48, 0x83, 0xec, 0x28, 0xe8]).rel(base + FLARE_SLOT)?;
    let mut thirds = Vec::new();
    for &(hash, strength) in mods {
        k.bytes(&[0x48, 0x8d, 0x0d]).rel(base + SET)?;
        k.bytes(&[0xba]).bytes(&hash.to_le_bytes());
        k.bytes(&[0xe8]).rel(base + FIND)?;
        k.bytes(&[0x48, 0x85, 0xc0, 0x0f, 0x84]); // test rax, rax ; je next
        let next = k.hole();
        k.bytes(&[0x48, 0x89, 0xc1]); // mov rcx, rax
        let mut skip = None;
        match strength {
            Strength::One => {
                k.bytes(&[0xc5, 0xfa, 0x10, 0x0d]).rel(base + ONE)?; // vmovss xmm1, [one]
            }
            Strength::Distance(at) => {
                k.bytes(&[0x48, 0xb8]).imm64(at); // mov rax, at
                k.bytes(&[0xc5, 0xfa, 0x10, 0x08]); // vmovss xmm1, [rax]
                k.bytes(&[0xc5, 0xf2, 0x5c, 0x0d]).rel(base + ONE)?; // vsubss xmm1, xmm1, [one]
                k.bytes(&[0xc5, 0xf2, 0x59, 0x0d]); // vmulss xmm1, xmm1, [1/1.5]
                thirds.push(k.hole());
                k.bytes(&[0xc5, 0xf2, 0x5d, 0x0d]).rel(base + ONE)?; // vminss xmm1, xmm1, [one]
                k.bytes(&[0xc5, 0xf8, 0x57, 0xc0]); // vxorps xmm0, xmm0, xmm0
                k.bytes(&[0xc5, 0xf8, 0x2e, 0xc8, 0x0f, 0x86]); // vucomiss xmm1, xmm0 ; jbe next
                skip = Some(k.hole());
                k.bytes(&[0x48, 0xb8]).imm64(DISTANCE_APPLIED.as_ptr() as usize);
                k.bytes(&[0xf0, 0x48, 0xff, 0x00]); // lock inc qword [rax]
            }
        }
        k.bytes(&[0x41, 0xb8, 0xff, 0xff, 0xff, 0xff, 0xe8]).rel(base + APPLY)?;
        k.land(next);
        if let Some(skip) = skip {
            k.land(skip);
        }
    }
    k.bytes(&[0x48, 0x83, 0xc4, 0x28, 0xc3]);
    if !thirds.is_empty() {
        while !k.c.len().is_multiple_of(4) {
            k.bytes(&[0xcc]);
        }
        let data = k.c.len();
        k.bytes(&(1.0f32 / 1.5).to_le_bytes());
        for hole in thirds {
            let d = (data - (hole + 4)) as i32;
            k.c[hole..hole + 4].copy_from_slice(&d.to_le_bytes());
        }
    }
    Some(k.c)
}

/// The performance-mode tail's stub for an image at `base`, at `stub`: the
/// game's strength (`xmm6`) times `1 - far` (the f32 at `far`; at least 0),
/// then the tail's own instructions: `mov rcx, rax ; mov rax, far ; vmovss
/// xmm1, [one] ; vsubss xmm1, xmm1, [rax] ; vxorps xmm0, xmm0, xmm0 ; vmaxss
/// xmm1, xmm1, xmm0 ; vmulss xmm1, xmm1, xmm6 ;` (a count) `vmovaps xmm6,
/// [rsp+20h] ; mov r8d, -1 ; add rsp, 30h ; pop rsi ; jmp apply`.
pub fn perf_stub(stub: usize, base: usize, far: usize) -> Option<Vec<u8>> {
    let mut k = Code::new(stub);
    k.bytes(&[0x48, 0x89, 0xc1, 0x48, 0xb8]).imm64(far);
    k.bytes(&[0xc5, 0xfa, 0x10, 0x0d]).rel(base + ONE)?;
    k.bytes(&[0xc5, 0xf2, 0x5c, 0x08]); // vsubss xmm1, xmm1, [rax]
    k.bytes(&[0xc5, 0xf8, 0x57, 0xc0, 0xc5, 0xf2, 0x5f, 0xc8, 0xc5, 0xf2, 0x59, 0xce]);
    k.bytes(&[0x48, 0xb8]).imm64(PERF_APPLIED.as_ptr() as usize);
    k.bytes(&[0xf0, 0x48, 0xff, 0x00]); // lock inc qword [rax]
    k.bytes(&[0xc5, 0xf8, 0x28, 0x74, 0x24, 0x20, 0x41, 0xb8, 0xff, 0xff, 0xff, 0xff, 0x48, 0x83, 0xc4, 0x30, 0x5e, 0xe9]);
    k.rel(base + APPLY)?;
    Some(k.c)
}

/// The post-effect stub with `mods` in place of the slot's call, on the
/// image of `size` bytes at `base`.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply_post(base: usize, size: usize, mods: &[(u32, Strength)]) -> Patched {
    use crate::constant_ring::{matches, write_code};
    // SAFETY: as the caller says.
    match unsafe { matches(base, size, FLARE_CALL_AT, &FLARE_CALL) } {
        Err(why) => return Patched::Failed(why),
        Ok(false) => return Patched::Differs,
        Ok(true) => {}
    }
    let call_at = base + FLARE_CALL_AT + 7;
    let Some(stub) = crate::console_insn::near(call_at) else {
        return Patched::Failed("no room for code near the title's");
    };
    let Some(code) = post_stub(stub, base, mods) else {
        return Patched::Failed("out of reach");
    };
    let Some(to_stub) = rel(call_at + 5, stub) else {
        return Patched::Failed("out of reach");
    };
    let mut site = vec![0xe8];
    site.extend(to_stub);
    // SAFETY: our own fresh code memory, which nothing runs yet; then the
    // call's whole instruction (compared above).
    unsafe {
        std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
        if let Err(why) = write_code(call_at, &site) {
            return Patched::Failed(why);
        }
    }
    Patched::Done
}

/// The performance-mode tail goes to [`perf_stub`] with the f32 at `far`.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet; `far` stays readable.
#[cfg(windows)]
pub unsafe fn apply_far_shadows(base: usize, size: usize, far: usize) -> Patched {
    use crate::constant_ring::{matches, write_code};
    // SAFETY: as the caller says.
    match unsafe { matches(base, size, PERF_TAIL_AT, &PERF_TAIL) } {
        Err(why) => return Patched::Failed(why),
        Ok(false) => return Patched::Differs,
        Ok(true) => {}
    }
    let at = base + PERF_TAIL_AT;
    let Some(stub) = crate::console_insn::near(at) else {
        return Patched::Failed("no room for code near the title's");
    };
    let Some(code) = perf_stub(stub, base, far) else {
        return Patched::Failed("out of reach");
    };
    let Some(to_stub) = rel(at + 5, stub) else {
        return Patched::Failed("out of reach");
    };
    let mut site = vec![0xe9];
    site.extend(to_stub);
    site.resize(PERF_TAIL.len(), 0xcc);
    // SAFETY: our own fresh code memory, which nothing runs yet; then the
    // tail's instructions (compared above), which nothing jumps into.
    unsafe {
        std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
        if let Err(why) = write_code(at, &site) {
            return Patched::Failed(why);
        }
    }
    Patched::Done
}

/// The aim / fast vignette patch on the image of `size` bytes at `base`.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply_aim_vignette(base: usize, size: usize) -> Patched {
    use crate::constant_ring::{matches, write_code};
    for (at, bytes) in [(AIM_AT, &AIM[..]), (FAST_AT, &FAST[..])] {
        // SAFETY: as the caller says.
        match unsafe { matches(base, size, at, bytes) } {
            Err(why) => return Patched::Failed(why),
            Ok(false) => return Patched::Differs,
            Ok(true) => {}
        }
    }
    // SAFETY: the `jne`'s opcode byte of each block (compared above).
    unsafe {
        for at in [AIM_AT + AIM.len() - 2, FAST_AT + FAST.len() - 2] {
            if let Err(why) = write_code(base + at, &[0xeb]) {
                return Patched::Failed(why);
            }
        }
    }
    Patched::Done
}

/// Reads the switches and applies the patches asked for, saying what was
/// done. `shadows`: the addresses of the menu's two shadow numbers (f32 at
/// each: far cascade 0-1, distance 1-2.5) when `VICTORY_SHADOW_CONTROL=1`.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet; the shadow numbers stay readable.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize, shadows: Option<(usize, usize)>) {
    let report = |what: &str, done: Patched| match done {
        Patched::Done => {
            println!("VI-Patch: {what}");
            tracing::info!(what, "VI-Patch: title patched");
        }
        Patched::Differs => {
            println!("VI-Patch: {what}: not patched (another build of the title?)");
            tracing::warn!(what, "VI-Patch: not patched, the title's bytes are not the ones expected (another build?)");
        }
        Patched::Failed(why) => tracing::warn!(what, why, "VI-Patch: not patched"),
    };
    let mut mods = Vec::new();
    if on("VICTORY_NO_LENS_FLARE") {
        mods.push((LENS_FLARES_MIN, Strength::One));
    }
    if let Some((_, distance)) = shadows {
        mods.push((BUILDING_TOP, Strength::Distance(distance)));
    }
    if !mods.is_empty() {
        let what = match (mods.len(), mods[0].0) {
            (2, _) => "no lens flare (PhotoMode_LensFlaresMin every frame) and the shadows' reach (buildingTOP, the menu's shadow distance)",
            (_, LENS_FLARES_MIN) => "no lens flare (PhotoMode_LensFlaresMin every frame)",
            _ => "the shadows' reach (buildingTOP, the menu's shadow distance)",
        };
        // SAFETY: as the caller says.
        report(what, unsafe { apply_post(base, size, &mods) });
    }
    if let Some((far, _)) = shadows {
        // SAFETY: as the caller says.
        report("the far shadow cascade (OPTI_action_performance_mode at the menu's strength)", unsafe {
            apply_far_shadows(base, size, far)
        });
        let _ = std::thread::Builder::new().name("victory shadow count".into()).spawn(|| {
            use std::sync::atomic::Ordering::Relaxed;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                tracing::info!(
                    performance_mode = PERF_APPLIED.swap(0, Relaxed),
                    distance = DISTANCE_APPLIED.swap(0, Relaxed),
                    "shadow control, last 30 s: frames the performance mode's modifier went through ours, frames buildingTOP was applied"
                );
            }
        });
    }
    if on("VICTORY_NO_AIM_VIGNETTE") {
        // SAFETY: as the caller says.
        report("no vignette when aiming or moving fast (SPOTMETER_aiming/fast skipped)", unsafe {
            apply_aim_vignette(base, size)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(code: &[u8], stub: usize, at: usize) -> i64 {
        (stub + at + 4) as i64 + i64::from(i32::from_le_bytes(code[at..at + 4].try_into().unwrap()))
    }

    #[test]
    fn the_stub_calls_the_slot_then_finds_and_applies_each_modifier() {
        let base = 0x1_4000_0000;
        let stub = base + 0x0f00_0000;
        let code = post_stub(stub, base, &[(LENS_FLARES_MIN, Strength::One)]).unwrap();
        assert_eq!(code.len(), 4 + 5 + 7 + 5 + 5 + 3 + 6 + 3 + 8 + 6 + 5 + 5);
        assert_eq!(&code[..5], &[0x48, 0x83, 0xec, 0x28, 0xe8]);
        assert_eq!(to(&code, stub, 5), (base + FLARE_SLOT) as i64);
        assert_eq!(to(&code, stub, 12), (base + SET) as i64);
        assert_eq!(&code[17..21], &LENS_FLARES_MIN.to_le_bytes());
        assert_eq!(to(&code, stub, 22), (base + FIND) as i64);
        assert_eq!(&code[29..31], &[0x0f, 0x84]);
        // The je lands on the epilogue.
        assert_eq!(to(&code, stub, 31) as usize, stub + code.len() - 5);
        assert_eq!(to(&code, stub, 42), (base + ONE) as i64);
        assert_eq!(to(&code, stub, 53), (base + APPLY) as i64);
        assert_eq!(&code[code.len() - 5..], &[0x48, 0x83, 0xc4, 0x28, 0xc3]);
    }

    #[test]
    fn the_distance_strength_reads_its_number_and_skips_at_zero() {
        let base = 0x1_4000_0000;
        let stub = base + 0x0f00_0000;
        let number = 0x7ff6_1234_5670;
        let code = post_stub(stub, base, &[(BUILDING_TOP, Strength::Distance(number))]).unwrap();
        let find = |pat: &[u8]| code.windows(pat.len()).position(|w| w == pat).unwrap();
        // mov rax, number
        let at = find(&[0x48, 0xb8]);
        assert_eq!(&code[at + 2..at + 10], &(number as u64).to_le_bytes());
        // vmulss xmm1, xmm1, [1/1.5]: the constant after the code.
        let mul = find(&[0xc5, 0xf2, 0x59, 0x0d]) + 4;
        let third = (to(&code, stub, mul) as usize) - stub;
        assert_eq!(&code[third..third + 4], &(1.0f32 / 1.5).to_le_bytes());
        // Both the je and the jbe land after the apply call: the epilogue.
        let epilogue = stub + find(&[0x48, 0x83, 0xc4, 0x28, 0xc3]);
        let je = find(&[0x48, 0x85, 0xc0, 0x0f, 0x84]) + 5;
        assert_eq!(to(&code, stub, je) as usize, epilogue);
        let jbe = find(&[0xc5, 0xf8, 0x2e, 0xc8, 0x0f, 0x86]) + 6;
        assert_eq!(to(&code, stub, jbe) as usize, epilogue);
    }

    #[test]
    fn the_performance_stub_ends_as_the_tail_did() {
        let base = 0x1_4000_0000;
        let stub = base + 0x0f00_0000;
        let code = perf_stub(stub, base, 0x7ff6_0000_1000).unwrap();
        assert_eq!(&code[..5], &[0x48, 0x89, 0xc1, 0x48, 0xb8]);
        let n = code.len();
        assert_eq!(code[n - 5], 0xe9);
        assert_eq!(to(&code, stub, n - 4), (base + APPLY) as i64);
        assert_eq!(
            &code[n - 22..n - 4],
            &[0xc5, 0xf8, 0x28, 0x74, 0x24, 0x20, 0x41, 0xb8, 0xff, 0xff, 0xff, 0xff, 0x48, 0x83, 0xc4, 0x30, 0x5e, 0xe9][..]
        );
        // The tail jumps to apply: the same target the stub ends with.
        let end = PERF_TAIL_AT + PERF_TAIL.len();
        let tail_to = end as i64 + i64::from(i32::from_le_bytes(PERF_TAIL[25..29].try_into().unwrap()));
        assert_eq!(tail_to, APPLY as i64);
    }

    #[test]
    fn the_blocks_end_in_their_jne() {
        assert_eq!(AIM[AIM.len() - 2], 0x75);
        assert_eq!(FAST[FAST.len() - 2], 0x75);
        assert_eq!(FLARE_CALL[7], 0xe8);
    }
}
