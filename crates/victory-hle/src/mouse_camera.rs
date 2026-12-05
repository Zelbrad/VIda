//! The mouse turns the camera 1:1, as on PC (with `VICTORY_KBM_GTA=1`;
//! `VICTORY_MOUSE_CAMERA=0` keeps the mouse on the stand-in pad's right
//! stick instead).
//!
//! The title's look input (`0x140e4e3d0` in build 1.0.2.1, the one consumer
//! that fills the `(heading, pitch)` radian deltas both the on-foot and the
//! vehicle cameras read) returns through code of ours, which adds the mouse
//! counts since the last frame, scaled by the sensitivity and the camera's
//! own zoom scale. Ported from Darner's `mousehook.rs`
//! (codefloe.com/TrustNo1/Darner, GPL-3.0).

// The tests do not reach the hook.
#![cfg_attr(test, allow(dead_code))]

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};

use victory_loader::callhook::{self, Regs};

const LOOK_PULL: usize = 0x00e4_e3d0;
const LOOK_PULL_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
const ENGINE_TIME_MS: usize = 0x0abb_ef40;
/// Radians per mouse count at sensitivity 1 (Darner's default).
const RADIANS_PER_COUNT: f32 = 0.0015;

static BASE: AtomicUsize = AtomicUsize::new(0);
static AFTER: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static DX: AtomicI32 = AtomicI32::new(0);
static DY: AtomicI32 = AtomicI32::new(0);
/// Sensitivity and invert-Y, set by the input side.
static SENS_BITS: AtomicU32 = AtomicU32::new(0x3f80_0000);
static INVERT_Y: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Active look calls on this thread: (real return address, look block).
    static CALLS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}

/// Whether the hook is in: the mouse then goes to [`add`], not the stick.
pub fn installed() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Mouse counts moved while the camera follows the mouse.
pub fn add(dx: i32, dy: i32) {
    DX.fetch_add(dx, Ordering::Relaxed);
    DY.fetch_add(dy, Ordering::Relaxed);
}

/// Drops counts not yet used (the mouse was freed, or a menu opened).
pub fn clear() {
    DX.store(0, Ordering::Relaxed);
    DY.store(0, Ordering::Relaxed);
}

pub fn set_feel(sensitivity: f32, invert_y: bool) {
    SENS_BITS.store(sensitivity.to_bits(), Ordering::Relaxed);
    INVERT_Y.store(invert_y, Ordering::Relaxed);
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 3) == 0
}

unsafe extern "C" fn entered(regs: *mut Regs) {
    // SAFETY: the thunk's saved registers and return slot.
    let regs = unsafe { &mut *regs };
    let block = regs.rcx;
    if !ptr_ok(block) {
        return;
    }
    CALLS.with(|c| c.borrow_mut().push((regs.ret, block)));
    regs.ret = AFTER.load(Ordering::Relaxed) as u64;
}

unsafe extern "C" fn returned(_rax: u64, slot: *mut u64) {
    let Some((ret, block)) = CALLS.with(|c| c.borrow_mut().pop()) else {
        std::process::abort();
    };
    // SAFETY: the after stub's return slot.
    unsafe { *slot = ret };
    let dx = DX.swap(0, Ordering::AcqRel);
    let dy = DY.swap(0, Ordering::AcqRel);
    if dx == 0 && dy == 0 {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        let base = BASE.load(Ordering::Relaxed);
        let sens = f32::from_bits(SENS_BITS.load(Ordering::Relaxed)) * RADIANS_PER_COUNT;
        let invert = INVERT_Y.load(Ordering::Relaxed);
        // SAFETY: `block` is the live look block the title just filled
        // (+0x00..+0x98, as Darner reads it); ENGINE_TIME_MS is in the image.
        unsafe {
            let b = block as *mut u8;
            let scale = |v: f32| if v.is_finite() && (0.02..=2.0).contains(&v) { v } else { 1.0 };
            let sx = scale(b.add(0x30).cast::<f32>().read_unaligned());
            let sy = scale(b.add(0x34).cast::<f32>().read_unaligned());
            // Mouse right turns right (heading down), mouse up looks up.
            let dh = -(dx as f32) * sens * sx;
            let dp = if invert { dy as f32 } else { -(dy as f32) } * sens * sy;
            let h = b.cast::<f32>();
            let p = b.add(0x04).cast::<f32>();
            let (cur_h, cur_p) = (h.read_unaligned(), p.read_unaligned());
            h.write_unaligned(if cur_h.is_finite() { cur_h + dh } else { dh });
            p.write_unaligned(if cur_p.is_finite() { cur_p + dp } else { dp });
            // The block's "look input this frame" marks, as the title sets
            // them for a stick that moved.
            let now_ms = ((base + ENGINE_TIME_MS) as *const u32).read_unaligned();
            b.add(0x8c).cast::<f32>().write_unaligned(1.0);
            b.add(0x90).cast::<u32>().write_unaligned(now_ms);
            b.add(0x94).write(1);
        }
    });
}

/// Hooks the look input if the image is build 1.0.2.1.
///
/// # Safety
/// `base` is the mapped title image and no title code runs yet.
pub unsafe fn install(base: usize) {
    if std::env::var("VICTORY_KBM_GTA").map_or(true, |v| !matches!(v.trim(), "1" | "true" | "yes" | "on"))
        || std::env::var("VICTORY_MOUSE_CAMERA").is_ok_and(|v| v.trim() == "0")
    {
        return;
    }
    if crate::title_seat::known_base() != Some(base) {
        tracing::warn!("mouse camera not hooked: the title is not build 1.0.2.1 (the mouse drives the right stick)");
        return;
    }
    let stub = match callhook::after_stub(returned) {
        Ok(stub) => stub,
        Err(e) => {
            tracing::warn!(error = %e, "mouse camera not hooked (the mouse drives the right stick)");
            return;
        }
    };
    AFTER.store(stub, Ordering::Relaxed);
    BASE.store(base, Ordering::Relaxed);
    // SAFETY: the caller's promise; hook_entry compares the prologue first.
    match unsafe { callhook::hook_entry(base + LOOK_PULL, &LOOK_PULL_PROLOGUE, entered) } {
        Ok(()) => {
            ON.store(true, Ordering::Release);
            tracing::info!("mouse camera hooked: the mouse turns the camera 1:1 (VICTORY_MOUSE_CAMERA=0 for the stick)");
        }
        Err(e) => tracing::warn!(error = %e, "mouse camera not hooked (the mouse drives the right stick)"),
    }
}
