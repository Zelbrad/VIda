//! The player's seat in a vehicle, read from the title's memory: read only, no
//! hooks. With `VICTORY_KBM_GTA=1` the stand-in pad turns the move keys into
//! the triggers while the player drives (W gas, S brake), and `bindings.ini`'s
//! `[Driving]` keys apply.
//!
//! Offsets and the walk are those of `game_scarlett_master.exe` 1.0.2.1 as
//! Darner's `mousehook.rs` reads them (codefloe.com/TrustNo1/Darner,
//! GPL-3.0; RVAs from the preferred base `0x140000000`). Nothing is read until
//! the bytes at `LOOK_PULL` are that build's, and every read goes through
//! `ReadProcessMemory`, so a stale pointer reads nothing instead of faulting.

// The tests read no title memory.
#![cfg_attr(test, allow(dead_code))]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A function of that build whose first bytes identify it.
const LOOK_PULL: usize = 0x00e4_e3d0;
const LOOK_PULL_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];

const UI_FRONTEND_ACTIVE: usize = 0x0984_8c01;
const USER_PAUSE: usize = 0x0abb_e2e0;
const MENU_PAUSE: usize = 0x0abb_e2e1;
const SYS_PAUSE: usize = 0x0744_6278;
const EXTRA_PAUSE: usize = 0x0745_3ed0;
const UI_MODAL_MGR: usize = 0x09e2_4df8;
const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const UI_HUD_MGR: usize = 0x0999_abd8;
const HUD_STD_STATE_VFN: usize = 0x04df_8430;
const HUD_QUICK_SELECT: u32 = 0x2c79_0e9c; // joaat("hud_quick_select")
const HUD_PAUSE_MENU: u32 = 0x01c4_6ad2; // joaat("pause_menu")
const HUD_SHOP_MENU: u32 = 0x4ce0_2008; // joaat("shop_menu")

const ENTITY_TYPE_VEHICLE: u8 = 2;
const ENTITY_TYPE_PED: u8 = 3;
const INVALID_HANDLE_IDX: u32 = 0x0001_ffff;
const MODEL_TYPE_MASK: u8 = 0x07;
const MODEL_TYPE_VEHICLE: u8 = 5;
const VEH_MODEL_TYPE_OFF: u64 = 0x1dc;
/// Plane, heli, blimp.
const VEH_TYPE_AIRCRAFT_MASK: u32 = 0x62;
const PED_COMP_STRIDE: usize = 0x0abb_eecc;
const PED_COMP_MAP: usize = 0x0abb_eed8;
const PED_COMP_POOLS: usize = 0x0abb_eee8;
const PED_COMP_VEH_ALT: usize = 0x46;
const PED_COMP_VEHICLE: usize = 0x47;
const PED_IN_VEHICLE_BIT: u32 = 0x20;
const PED_POOL: usize = 0x0abb_6918;
const ENTITY_POOL_PED: usize = 0x0abb_e7d8;
const GLOBAL_COMP_REGISTRY: usize = 0x0abb_f3b0;
const GLOBAL_COMP_REG_STRIDE: usize = 0x238;
const VEH_SEAT_COMP_SLOT_OFF: usize = 0x77;

/// How long one reading of the seat is used before it is read again.
const FRESH: Duration = Duration::from_millis(32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Seat {
    /// On foot, in a menu, paused, or the seat cannot be read.
    #[default]
    None,
    Driver,
    AircraftPilot,
    Passenger,
}

/// 0: not checked yet, 1: not the known build, else the image base.
static BASE: AtomicUsize = AtomicUsize::new(0);
static LAST_LOGGED: AtomicU8 = AtomicU8::new(0);
/// Set by [`menu_or_paused`] when it found the wheel open (read right after, same thread).
static WHEEL_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CACHE: Mutex<Option<(Instant, State)>> = Mutex::new(None);

/// One reading of the title's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct State {
    /// The title is build 1.0.2.1, so the rest means something.
    pub known: bool,
    /// On a menu, the map, paused, or not in the world yet.
    pub menu: bool,
    /// The weapon / equipment / radio wheel is open.
    pub wheel: bool,
    pub seat: Seat,
}

fn read<const N: usize>(at: u64) -> Option<[u8; N]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 || (at >> 47) != 0 {
        return None;
    }
    let mut out = [0u8; N];
    let mut done = 0usize;
    // SAFETY: the kernel copies at most N bytes into `out` and fails where
    // nothing is mapped.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), N, &mut done) };
    (ok != 0 && done == N).then_some(out)
}

fn u8_at(at: u64) -> Option<u8> {
    read::<1>(at).map(|b| b[0])
}
fn u16_at(at: u64) -> Option<u16> {
    read::<2>(at).map(u16::from_le_bytes)
}
fn u32_at(at: u64) -> Option<u32> {
    read::<4>(at).map(u32::from_le_bytes)
}
fn u64_at(at: u64) -> Option<u64> {
    read::<8>(at).map(u64::from_le_bytes)
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 3) == 0
}

fn ptr_ok_u16(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 1) == 0
}

/// The title's image base once it is known to be build 1.0.2.1.
fn base() -> Option<u64> {
    match BASE.load(Ordering::Acquire) {
        1 => None,
        0 => {
            let base = crate::runtime::main_image()?;
            let known = read::<8>((base + LOOK_PULL) as u64) == Some(LOOK_PULL_PROLOGUE);
            if known {
                tracing::info!("vehicle seat probe on (title build 1.0.2.1)");
                BASE.store(base, Ordering::Release);
                Some(base as u64)
            } else {
                tracing::warn!(
                    "vehicle seat probe off: the title is not build 1.0.2.1 (W/S stay the stick in vehicles)"
                );
                BASE.store(1, Ordering::Release);
                None
            }
        }
        base => Some(base as u64),
    }
}

/// Whether HUD component `hash` is shown (the title's `0x1452295a0` test).
fn hud_comp_visible(base: u64, entries: u64, count: usize, hash: u32) -> bool {
    let (mut lo, mut hi) = (0usize, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = entries + (mid * 16) as u64;
        let Some(entry_hash) = u32_at(entry) else { return false };
        match entry_hash.cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                let visible = || -> Option<bool> {
                    let comp = u64_at(entry + 8).filter(|&p| ptr_ok(p))?;
                    let vtbl = u64_at(comp).filter(|&p| ptr_ok(p))?;
                    if u64_at(vtbl + 0x28)? != base + HUD_STD_STATE_VFN as u64 {
                        return Some(false);
                    }
                    if u8_at(comp + 0x3a)? != 2 || u16_at(comp + 0x38)? != 0 {
                        return Some(false);
                    }
                    let vis = u32_at(comp + 0x34)?;
                    Some((vis & 2) != 0 || (vis & 1) == 0)
                };
                return visible().unwrap_or(false);
            }
        }
    }
    false
}

/// Whether the title is on a menu, paused, or not in the world yet (then the
/// move keys move menu selections, not the car).
fn menu_or_paused(base: u64) -> bool {
    let check = || -> Option<bool> {
        if u8_at(base + UI_FRONTEND_ACTIVE as u64)? != 0
            || u8_at(base + USER_PAUSE as u64)? != 0
            || u8_at(base + MENU_PAUSE as u64)? != 0
            || u8_at(base + SYS_PAUSE as u64)? != 0
            || u64_at(base + LOCAL_PLAYER as u64)? == 0
        {
            return Some(true);
        }
        let mgr = u64_at(base + UI_HUD_MGR as u64)?;
        if ptr_ok(mgr) {
            let entries = u64_at(mgr + 0x20)?;
            let count = usize::from(u16_at(mgr + 0x28)?);
            if (1..=4096).contains(&count) && ptr_ok(entries) {
                if hud_comp_visible(base, entries, count, HUD_PAUSE_MENU)
                    || hud_comp_visible(base, entries, count, HUD_SHOP_MENU)
                {
                    return Some(true);
                }
                if hud_comp_visible(base, entries, count, HUD_QUICK_SELECT) {
                    WHEEL_SEEN.store(true, Ordering::Relaxed);
                    return Some(false);
                }
            }
        }
        if u32_at(base + EXTRA_PAUSE as u64)? != 0 {
            return Some(true);
        }
        let modal = u64_at(base + UI_MODAL_MGR as u64)?;
        Some(ptr_ok(modal) && u32_at(modal + 0x14)? != 0)
    };
    check().unwrap_or(true)
}

/// An entity's ECS component from a `(stride, map, pools)` table.
fn ecs_slot_ptr(ent_idx: usize, stride: usize, map: u64, pools: u64, comp_id: usize) -> Option<u64> {
    if ent_idx == INVALID_HANDLE_IDX as usize
        || !(1..=512).contains(&stride)
        || comp_id >= stride
        || !ptr_ok_u16(map)
        || !ptr_ok(pools)
    {
        return None;
    }
    let slot = u16_at(map + ((ent_idx * stride + comp_id) * 2) as u64)?;
    if slot == 0xffff {
        return None;
    }
    let pool_base = u64_at(pools + (comp_id * 16) as u64)?;
    let elem_size = u64_at(pools + (comp_id * 16 + 8) as u64)?;
    if !ptr_ok(pool_base) || !(1..=0x4_0000).contains(&elem_size) {
        return None;
    }
    let comp = pool_base.checked_add(u64::from(slot).checked_mul(elem_size)?)?;
    ptr_ok(comp).then_some(comp)
}

fn ped_ecs_comp(base: u64, ped_handle: u32, comp_id: usize) -> Option<u64> {
    if (ped_handle & 0x003e_0000) != 0x0006_0000 {
        return None;
    }
    let ent_idx = (ped_handle & INVALID_HANDLE_IDX) as usize;
    let stride = u32_at(base + PED_COMP_STRIDE as u64)? as usize;
    let map = u64_at(base + PED_COMP_MAP as u64)?;
    let pools = u64_at(base + PED_COMP_POOLS as u64)?;
    ecs_slot_ptr(ent_idx, stride, map, pools, comp_id)
}

fn ped_from_pool_ref(base: u64, ped_ref: u32) -> Option<u64> {
    let idx = ped_ref & INVALID_HANDLE_IDX;
    if idx == INVALID_HANDLE_IDX {
        return None;
    }
    let mut pool = u64_at(base + PED_POOL as u64)?;
    if !ptr_ok(pool) {
        pool = u64_at(base + ENTITY_POOL_PED as u64)?;
    }
    if !ptr_ok(pool) {
        return None;
    }
    let storage = u64_at(pool)?;
    let elem_size = u64::from(u32_at(pool + 0x08)?);
    let flags_ptr = u64_at(pool + 0x28)?;
    let occ_mask = u32_at(pool + 0x30)?;
    if !ptr_ok(storage) || !ptr_ok(flags_ptr) || occ_mask == 0 || !(1..=0x4_0000).contains(&elem_size) {
        return None;
    }
    let flag = u32_at(flags_ptr + u64::from(idx) * 4)?;
    if (flag & occ_mask) != occ_mask || (flag & 0x07fe_0000) != (ped_ref & 0xfffe_0000) {
        return None;
    }
    let ped = storage.checked_add(u64::from(idx).checked_mul(elem_size)?)?;
    (ptr_ok(ped) && u8_at(ped + 0x30)? == ENTITY_TYPE_PED).then_some(ped)
}

fn vehicle_ped_is_in(base: u64, player: u64, ped_handle: u32) -> Option<u64> {
    if u8_at(player + 0x30)? != ENTITY_TYPE_PED {
        return None;
    }
    let is_vehicle = |veh: u64| ptr_ok(veh) && u8_at(veh + 0x30) == Some(ENTITY_TYPE_VEHICLE);
    if let Some(comp) = ped_ecs_comp(base, ped_handle, PED_COMP_VEHICLE) {
        let flags = u32_at(comp + 0x10)?;
        let veh = u64_at(comp + 0x898)?;
        if (flags & PED_IN_VEHICLE_BIT) != 0 && is_vehicle(veh) {
            return Some(veh);
        }
    }
    let comp = ped_ecs_comp(base, ped_handle, PED_COMP_VEH_ALT)?;
    if (u8_at(comp + 0xdb2)? & 1) != 0 {
        let veh = u64_at(comp + 0xda0)?;
        if is_vehicle(veh) {
            return Some(veh);
        }
    }
    None
}

fn veh_seat_comp(base: u64, veh_handle: u32) -> Option<u64> {
    if (veh_handle & 0x003e_0000) != 0x0004_0000 {
        return None;
    }
    let ent_idx = (veh_handle & INVALID_HANDLE_IDX) as usize;
    let type_idx = ((veh_handle >> 17) & 0x1f) as usize;
    let reg = base + (GLOBAL_COMP_REGISTRY + type_idx * GLOBAL_COMP_REG_STRIDE) as u64;
    let stride = u32_at(reg + 0x14)? as usize;
    let comp_slot = usize::from(u8_at(reg + VEH_SEAT_COMP_SLOT_OFF as u64)?);
    if comp_slot == 0xff {
        return None;
    }
    let map = u64_at(reg + 0x20)?;
    let pools = u64_at(reg + 0x30)?;
    ecs_slot_ptr(ent_idx, stride, map, pools, comp_slot)
}

fn is_driver(base: u64, veh: u64, player: u64) -> Option<bool> {
    let seat_comp = veh_seat_comp(base, u32_at(veh + 0x9c)?)?;
    let seat_mgr = seat_comp + 0x40;
    let driver_seat = u64::from(u8_at(seat_mgr)?);
    if driver_seat > 0x0f {
        return Some(false);
    }
    let ped_ref = u32_at(seat_mgr + 0x44 + driver_seat * 4)?;
    Some(ped_from_pool_ref(base, ped_ref) == Some(player))
}

fn is_aircraft(veh: u64) -> bool {
    let check = || -> Option<bool> {
        let veh = veh & !0x0f;
        let model = u64_at(veh + 0x20).filter(|&p| ptr_ok(p))?;
        if (u8_at(model + 0x99)? & MODEL_TYPE_MASK) != MODEL_TYPE_VEHICLE {
            return Some(false);
        }
        let kind = u32_at(model + VEH_MODEL_TYPE_OFF)?;
        Some(kind <= 6 && ((VEH_TYPE_AIRCRAFT_MASK >> kind) & 1) != 0)
    };
    check().unwrap_or(false)
}

fn read_state() -> State {
    let Some(base) = base() else { return State::default() };
    WHEEL_SEEN.store(false, Ordering::Relaxed);
    if menu_or_paused(base) {
        return State { known: true, menu: true, ..State::default() };
    }
    let wheel = WHEEL_SEEN.load(Ordering::Relaxed);
    let walk = || -> Option<Seat> {
        let player = u64_at(base + LOCAL_PLAYER as u64).filter(|&p| ptr_ok(p))?;
        let ped_handle = u32_at(player + 0x9c)?;
        let veh = vehicle_ped_is_in(base, player, ped_handle)?;
        Some(if is_driver(base, veh, player)? {
            if is_aircraft(veh) { Seat::AircraftPilot } else { Seat::Driver }
        } else {
            Seat::Passenger
        })
    };
    State { known: true, menu: false, wheel, seat: walk().unwrap_or(Seat::None) }
}

/// The player's seat.
pub(crate) fn seat() -> Seat {
    state().seat
}

/// The title's state, read again at most every 32 ms.
pub(crate) fn state() -> State {
    let now = Instant::now();
    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, state)) = *cache
        && now.saturating_duration_since(at) < FRESH
    {
        return state;
    }
    let state = read_state();
    *cache = Some((now, state));
    let seat = state.seat;
    let code = seat as u8;
    if LAST_LOGGED.swap(code, Ordering::Relaxed) != code {
        tracing::info!(?seat, "vehicle seat changed");
    }
    state
}

/// The image base once known to be build 1.0.2.1 (for the camera hook).
pub(crate) fn known_base() -> Option<usize> {
    base().map(|b| b as usize)
}
