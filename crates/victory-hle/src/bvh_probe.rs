//! What the title asks of its ray-tracing structure builder
//! (`XboxBvhBuilder.dll`), counted per frame (`VICTORY_BVH_PROBE`).
//!
//! The title does not call a ray-tracing API of the runtime: it links the
//! console SDK's builder, a DLL of its package that records compute
//! dispatches into the title's lists (`docs/fork-ray-tracing.md`). Its three
//! entry points take the standard D3D12 descriptions, though: a batch of
//! builds (destination, inputs with their flags and geometry, source and
//! scratch memory), copies by mode (clone, compact, ...) and batches of
//! rehydrations of the structures the title ships packed. The probe binds
//! the title's imports of them to wrappers that count what each call asks
//! and call the DLL as before: nothing it asks is changed.
//!
//! What it tells: how many bottom and top levels are built afresh and how
//! many refitted (`PERFORM_UPDATE`) each frame, with how many geometries,
//! triangles and instances, and the build flags; the copies by mode; the
//! rehydrations. That is how often the title rebuilds and refits, and the
//! first thing a host-side (DXR) build would need: the geometry
//! descriptions of the dynamic structures.
//!
//! On while the builder runs (`VICTORY_BVH_BUILDER=1`) unless
//! `VICTORY_BVH_PROBE=0`; `VICTORY_BVH_PROBE=1` turns it on without the
//! builder.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use victory_loader::{ImportResolver, Provenance, Resolution};
use victory_pe::ImportSymbol;

/// The builder's exports the probe wraps, in [`ORIGINAL`]'s order.
const NAMES: [&str; 4] = [
    "?BuildRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList6@@IPEBUD3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2@@@Z",
    "?CopyRaytracingAccelerationStructure@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList4@@_K1W4D3D12_RAYTRACING_ACCELERATION_STRUCTURE_COPY_MODE@@@Z",
    "?RehydrateRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAJPEAUID3D12GraphicsCommandList8@@IPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@PEB_K@Z",
    "?GetRaytracingAccelerationStructurePrebuildInfo@XboxBvhBuilder@@QEAAXPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS@@PEBUD3D12XBOX_XDXR_STREAM_DESC@@PEAUD3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO@@@Z",
];

/// The DLL's own addresses of [`NAMES`].
static ORIGINAL: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

/// Whether a build's compacted-size answer is written at once, as the most
/// the structure can take (`VICTORY_BVH_SAFE_SIZES=1`; off: as before).
///
/// The title asks the builder for a new structure's compacted size (a
/// program of one thread stores it into a small title buffer), reads the
/// slot a frame or two later without looking whether it is there, takes
/// memory of that size and copies the structure into it. Our submissions
/// land up to two frames late, so it read what the slot held before,
/// another structure's size, and a copy bigger than that wrote over its
/// neighbours (`victory_gpu::memory`, `sizes_wait`: 53 of 230 compactions of
/// run light-11). Rays that then walk the neighbours' garbage hit where
/// nothing is: shade and shadows where the sun should be, flicker as the
/// dynamic structures (trees, cars, people) are built again every frame.
///
/// With this on, when the title records a build that asks for its
/// compacted (or current) size, the slot is given, from the CPU and before
/// the title can read it, the builder's own bound for those inputs
/// (`ResultDataMaxSizeInBytes` of its prebuild info, which the title asked
/// for these inputs before it built): never less than the compacted size.
/// The program's true answer still lands when it lands, so the title reads
/// the true size or the bound, never another structure's. The cost: a
/// structure compacted before its answer lands keeps the memory of an
/// uncompacted one.
fn safe_sizes() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("VICTORY_BVH_SAFE_SIZES").is_ok_and(|v| v.trim() == "1");
        tracing::info!(on, "structure builder: a build's size answer written at once as its bound (VICTORY_BVH_SAFE_SIZES)");
        on
    })
}

/// `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_DESC`.
#[repr(C)]
#[derive(Clone, Copy)]
struct PostbuildDesc {
    dest: u64,
    kind: u32,
    _pad: u32,
}

const _: () = assert!(size_of::<PostbuildDesc>() == 16);

/// `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_TYPE`s answered
/// with the bound: the compacted size and the current size.
const COMPACTED_SIZE: u32 = 0;
const CURRENT_SIZE: u32 = 3;

/// The bound the builder gave for inputs like these (its prebuild info,
/// asked by the title), by [`inputs_key`].
static BOUNDS: Mutex<Option<std::collections::HashMap<u64, u64>>> = Mutex::new(None);

/// Whether every prebuild ask of the title came without a stream description
/// (0: none seen yet, 1: all without, 2: one with).
static STREAMLESS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// What the safe sizes did, since the start: bounds written from the
/// title's own prebuild asks, from ours, and answers left alone (no bound
/// known, or a slot not writable).
static SAFE: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// What the builder's prebuild info depends on: the inputs' kind, flags (but
/// for `PERFORM_UPDATE`), count, and each geometry's kind, flags, formats and
/// counts.
fn inputs_key(i: &Inputs, geometries: &[GeometryDesc]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (i.kind, i.flags & !PERFORM_UPDATE, i.count).hash(&mut h);
    for g in geometries {
        (g.kind, g.flags, g.index_format, g.vertex_format, g.index_count, g.vertex_count).hash(&mut h);
        if g.kind != TRIANGLES {
            // The AABB count.
            g.transform.hash(&mut h);
        }
    }
    h.finish()
}

/// Whether 8 bytes at `at` are committed memory the CPU may write.
#[cfg(windows)]
fn writable(at: u64) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQuery,
    };
    if at == 0 || !at.is_multiple_of(8) {
        return false;
    }
    // SAFETY: a query of our own address space into a record of ours.
    let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let n = unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
    n != 0
        && m.State == MEM_COMMIT
        && m.Protect & (PAGE_READWRITE | PAGE_EXECUTE_READWRITE | PAGE_WRITECOPY) != 0
        && at + 8 <= m.BaseAddress as u64 + m.RegionSize as u64
}

#[cfg(not(windows))]
fn writable(_at: u64) -> bool {
    false
}

type PrebuildFn = extern "system" fn(usize, *const Inputs, usize, *mut [u64; 3]);

/// The title's prebuild ask, answered by the DLL; the answer's bound is kept
/// for [`safe_sizes`].
extern "system" fn prebuild(this: usize, inputs: *const Inputs, stream: usize, info: *mut [u64; 3]) {
    let original = ORIGINAL[3].load(Ordering::Relaxed);
    // SAFETY: the DLL's export of this signature, bound before the title ran.
    let f: PrebuildFn = unsafe { std::mem::transmute::<usize, PrebuildFn>(original) };
    f(this, inputs, stream, info);
    let was = STREAMLESS.swap(if stream == 0 { STREAMLESS.load(Ordering::Relaxed).max(1) } else { 2 }, Ordering::Relaxed);
    if was == 0 {
        tracing::info!(stream = stream != 0, "structure builder: the title's first prebuild ask (with a stream description or not)");
    }
    if !safe_sizes() || inputs.is_null() || info.is_null() {
        return;
    }
    // SAFETY: the title's description and the DLL's answer, valid for the
    // call.
    let (i, bound) = unsafe { (*inputs, (*info)[0]) };
    // SAFETY: as above.
    let key = inputs_key(&i, &unsafe { geometries(&i) });
    let mut bounds = BOUNDS.lock().unwrap_or_else(|e| e.into_inner());
    let bounds = bounds.get_or_insert_with(Default::default);
    if bounds.len() > 1 << 14 {
        bounds.clear();
    }
    bounds.insert(key, bound);
}

/// [`safe_sizes`] for one build of a batch: the bound written into each slot
/// that asks for its compacted or current size.
fn answer_sizes(this: usize, d: &BatchedDesc2, geometries: &[GeometryDesc]) {
    let i = &d.desc.inputs;
    if d.postbuild_count == 0 || d.postbuild_count > 8 || d.postbuild == 0 || i.flags & PERFORM_UPDATE != 0 {
        return;
    }
    // SAFETY: the title passes `postbuild_count` descriptions, valid for the
    // call.
    let asks = unsafe { std::slice::from_raw_parts(d.postbuild as *const PostbuildDesc, d.postbuild_count as usize) };
    if !asks.iter().any(|a| matches!(a.kind, COMPACTED_SIZE | CURRENT_SIZE)) {
        return;
    }
    let key = inputs_key(i, geometries);
    let known = BOUNDS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|b| b.get(&key).copied());
    let (bound, from) = match known {
        Some(bound) => (bound, 0),
        // The title asked without a stream description: ask the same.
        None if STREAMLESS.load(Ordering::Relaxed) == 1 && ORIGINAL[3].load(Ordering::Relaxed) != 0 => {
            let mut info = [0u64; 3];
            let original = ORIGINAL[3].load(Ordering::Relaxed);
            // SAFETY: as in `prebuild`; the inputs are the title's, valid for
            // this call.
            let f: PrebuildFn = unsafe { std::mem::transmute::<usize, PrebuildFn>(original) };
            f(this, i, 0, &mut info);
            (info[0], 1)
        }
        None => (0, 2),
    };
    for a in asks.iter().filter(|a| matches!(a.kind, COMPACTED_SIZE | CURRENT_SIZE)) {
        if bound == 0 || bound > 1 << 32 || !writable(a.dest) {
            SAFE[if bound == 0 { 2 } else { 3 }].fetch_add(1, Ordering::Relaxed);
            continue;
        }
        // SAFETY: committed, writable memory of the title's (GPU address =
        // CPU address), its slot for this answer.
        unsafe { (a.dest as *mut u64).write_volatile(bound) };
        let n = SAFE[from].fetch_add(1, Ordering::Relaxed) + 1;
        if n.is_power_of_two() && n >= 8 {
            tracing::info!(
                from_title = SAFE[0].load(Ordering::Relaxed),
                from_ours = SAFE[1].load(Ordering::Relaxed),
                no_bound = SAFE[2].load(Ordering::Relaxed),
                not_writable = SAFE[3].load(Ordering::Relaxed),
                last_bound = bound,
                "structure builder: size answers written at once as their bound (VICTORY_BVH_SAFE_SIZES), since the start"
            );
        }
    }
}

/// Whether the probe is on (`VICTORY_BVH_PROBE`, see the module).
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        #[cfg(windows)]
        if victory_gpu::hwrt::requested() {
            return false;
        }
        match std::env::var("VICTORY_BVH_PROBE").as_deref().map(str::trim) {
            Ok("0") => false,
            Ok("1") => true,
            _ => std::env::var("VICTORY_BVH_BUILDER").is_ok_and(|v| v.trim() == "1"),
        }
    })
}

// The D3D12 descriptions, as d3d12.h lays them out (the console's header
// has the same ones).

/// `D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Inputs {
    kind: u32,
    flags: u32,
    count: u32,
    layout: u32,
    /// Instance descriptions' GPU address (top level), or a pointer to the
    /// geometry descriptions (layout 0) or to pointers to them (layout 1).
    descs: u64,
}

/// `D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC`.
#[repr(C)]
#[derive(Clone, Copy)]
struct BuildDesc {
    dest: u64,
    inputs: Inputs,
    source: u64,
    scratch: u64,
}

/// `D3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2`.
#[repr(C)]
#[derive(Clone, Copy)]
struct BatchedDesc2 {
    desc: BuildDesc,
    postbuild_count: u32,
    postbuild: u64,
    extra_size: usize,
    extra: u64,
}

/// `D3D12_RAYTRACING_GEOMETRY_DESC` (triangles; AABBs share the start).
#[repr(C)]
#[derive(Clone, Copy)]
struct GeometryDesc {
    kind: u32,
    flags: u32,
    transform: u64,
    index_format: u32,
    vertex_format: u32,
    index_count: u32,
    vertex_count: u32,
    index_buffer: u64,
    vertex_start: u64,
    vertex_stride: u64,
}

const _: () = assert!(size_of::<Inputs>() == 24);
const _: () = assert!(size_of::<BuildDesc>() == 48);
const _: () = assert!(size_of::<BatchedDesc2>() == 80);
const _: () = assert!(size_of::<GeometryDesc>() == 56);

const TOP: u32 = 0;
const ALLOW_UPDATE: u32 = 0x1;
const ALLOW_COMPACTION: u32 = 0x2;
const FAST_TRACE: u32 = 0x4;
const FAST_BUILD: u32 = 0x8;
const MINIMIZE_MEMORY: u32 = 0x10;
const PERFORM_UPDATE: u32 = 0x20;
const TRIANGLES: u32 = 0;
/// `DXGI_FORMAT_UNKNOWN`: a geometry without indices.
const NO_INDICES: u32 = 0;

/// What the calls asked since the last line.
#[derive(Default, Debug, Clone, PartialEq)]
struct Counts {
    calls: u64,
    /// Bottom levels built afresh, refitted; top levels the same.
    bottom: u64,
    bottom_refits: u64,
    top: u64,
    top_refits: u64,
    /// Refits from another structure (source not the destination).
    refits_elsewhere: u64,
    geometries: u64,
    triangles: u64,
    aabbs: u64,
    instances: u64,
    /// Bottom-level triangles of refits.
    refit_triangles: u64,
    /// Builds with each flag.
    allow_update: u64,
    compaction: u64,
    fast_trace: u64,
    fast_build: u64,
    minimize: u64,
    postbuild: u64,
    /// The largest bottom level's triangles.
    largest: u64,
    /// Copies by mode (clone, compact, the rest).
    copies: [u64; 3],
    rehydrate_calls: u64,
    rehydrated: u64,
}

impl Counts {
    /// Adds one build.
    fn build(&mut self, desc: &BuildDesc, geometries: &[GeometryDesc], postbuild: u32) {
        let i = &desc.inputs;
        let refit = i.flags & PERFORM_UPDATE != 0;
        if i.kind == TOP {
            if refit {
                self.top_refits += 1;
            } else {
                self.top += 1;
            }
            self.instances += u64::from(i.count);
        } else {
            if refit {
                self.bottom_refits += 1;
            } else {
                self.bottom += 1;
            }
            self.geometries += u64::from(i.count);
            let mut triangles = 0;
            for g in geometries {
                if g.kind == TRIANGLES {
                    let n = if g.index_format == NO_INDICES { g.vertex_count } else { g.index_count };
                    triangles += u64::from(n / 3);
                } else {
                    // The AABB count is the first word after the flags.
                    self.aabbs += g.transform;
                }
            }
            self.triangles += triangles;
            if refit {
                self.refit_triangles += triangles;
            }
            self.largest = self.largest.max(triangles);
        }
        if refit && desc.source != 0 && desc.source != desc.dest {
            self.refits_elsewhere += 1;
        }
        let flag = |f: u32| u64::from(i.flags & f != 0);
        self.allow_update += flag(ALLOW_UPDATE);
        self.compaction += flag(ALLOW_COMPACTION);
        self.fast_trace += flag(FAST_TRACE);
        self.fast_build += flag(FAST_BUILD);
        self.minimize += flag(MINIMIZE_MEMORY);
        self.postbuild += u64::from(postbuild);
    }
}

struct State {
    counts: Counts,
    /// When the last line was written, and the frame then.
    since: std::time::Instant,
    frame: u64,
    /// Vertex and index formats seen (each said once).
    formats: Vec<(u32, u32)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Every so many seconds a line.
const EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// Runs `f` on the counts, and writes the line when it is time.
fn tally(f: impl FnOnce(&mut Counts, &mut Vec<(u32, u32)>)) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = state.get_or_insert_with(|| State {
        counts: Counts::default(),
        since: std::time::Instant::now(),
        frame: crate::frames_begun(),
        formats: Vec::new(),
    });
    f(&mut s.counts, &mut s.formats);
    if s.since.elapsed() < EVERY {
        return;
    }
    let frame = crate::frames_begun();
    let frames = frame.saturating_sub(s.frame).max(1) as f64;
    let c = std::mem::take(&mut s.counts);
    s.since = std::time::Instant::now();
    s.frame = frame;
    drop(state);
    tracing::info!("{}", line(&c, frames));
}

/// The line for `c` over `frames` frames.
fn line(c: &Counts, frames: f64) -> String {
    let per = |n: u64| n as f64 / frames;
    let builds = (c.bottom + c.bottom_refits + c.top + c.top_refits).max(1) as f64;
    let share = |n: u64| 100.0 * n as f64 / builds;
    format!(
        "structure builder calls per frame (VICTORY_BVH_PROBE): {:.1} batches; bottom levels {:.1} built and {:.1} refitted, \
         top levels {:.1} built and {:.1} refitted ({:.1} refits from another structure); {:.1} geometries, {:.0} triangles \
         ({:.0} of them refitted, the largest level {} since the last line), {:.1} boxes, {:.0} instances; flags of the builds: \
         allow update {:.0}%, compaction {:.0}%, fast trace {:.0}%, fast build {:.0}%, least memory {:.0}%; {:.1} sizes asked; \
         copies {:.1} clones, {:.1} compactions, {:.1} other; {:.2} rehydration batches of {:.1} structures",
        per(c.calls),
        per(c.bottom),
        per(c.bottom_refits),
        per(c.top),
        per(c.top_refits),
        per(c.refits_elsewhere),
        per(c.geometries),
        per(c.triangles),
        per(c.refit_triangles),
        c.largest,
        per(c.aabbs),
        per(c.instances),
        share(c.allow_update),
        share(c.compaction),
        share(c.fast_trace),
        share(c.fast_build),
        share(c.minimize),
        per(c.postbuild),
        per(c.copies[0]),
        per(c.copies[1]),
        per(c.copies[2]),
        per(c.rehydrate_calls),
        per(c.rehydrated),
    )
}

/// The geometry descriptions of a bottom-level build's inputs.
///
/// # Safety
///
/// `i` is a description the title passes, whose pointers are valid for the
/// call.
unsafe fn geometries(i: &Inputs) -> Vec<GeometryDesc> {
    if i.kind == TOP || i.descs == 0 || i.count > 1 << 20 {
        return Vec::new();
    }
    let n = i.count as usize;
    // SAFETY: per the contract, `count` descriptions or pointers to them.
    unsafe {
        match i.layout {
            0 => std::slice::from_raw_parts(i.descs as *const GeometryDesc, n).to_vec(),
            1 => std::slice::from_raw_parts(i.descs as *const *const GeometryDesc, n)
                .iter()
                .filter(|p| !p.is_null())
                .map(|&p| *p)
                .collect(),
            _ => Vec::new(),
        }
    }
}

type BuildFn = extern "system" fn(usize, usize, u32, *const BatchedDesc2);
type CopyFn = extern "system" fn(usize, usize, u64, u64, u32);
type RehydrateFn = extern "system" fn(usize, usize, u32, *const BuildDesc, *const u64) -> i32;

extern "system" fn build(this: usize, list: usize, count: u32, descs: *const BatchedDesc2) {
    if !descs.is_null() && count < 1 << 20 {
        // SAFETY: the title passes `count` descriptions, valid for the call.
        let all = unsafe { std::slice::from_raw_parts(descs, count as usize) };
        let mut seen = Vec::new();
        let mut each = Vec::with_capacity(all.len());
        for d in all {
            // SAFETY: as above.
            let g = unsafe { geometries(&d.desc.inputs) };
            seen.extend(g.iter().filter(|g| g.kind == TRIANGLES).map(|g| (g.vertex_format, g.index_format)));
            if safe_sizes() {
                answer_sizes(this, d, &g);
            }
            each.push((d.desc, g, d.postbuild_count));
        }
        tally(|c, formats| {
            c.calls += 1;
            for (desc, g, postbuild) in &each {
                c.build(desc, g, *postbuild);
            }
            for f in seen {
                if !formats.contains(&f) && formats.len() < 32 {
                    formats.push(f);
                    tracing::info!(
                        vertex_format = f.0,
                        index_format = f.1,
                        "structure builder (VICTORY_BVH_PROBE): a bottom level's triangles in a format not seen before (DXGI numbers)"
                    );
                }
            }
        });
    }
    let original = ORIGINAL[0].load(Ordering::Relaxed);
    // SAFETY: the DLL's export of this signature, bound before the title ran.
    let f: BuildFn = unsafe { std::mem::transmute::<usize, BuildFn>(original) };
    f(this, list, count, descs)
}

extern "system" fn copy(this: usize, list: usize, dest: u64, source: u64, mode: u32) {
    tally(|c, _| c.copies[(mode as usize).min(2)] += 1);
    let original = ORIGINAL[1].load(Ordering::Relaxed);
    // SAFETY: as in `build`.
    let f: CopyFn = unsafe { std::mem::transmute::<usize, CopyFn>(original) };
    f(this, list, dest, source, mode)
}

extern "system" fn rehydrate(this: usize, list: usize, count: u32, descs: *const BuildDesc, sizes: *const u64) -> i32 {
    tally(|c, _| {
        c.rehydrate_calls += 1;
        c.rehydrated += u64::from(count);
    });
    let original = ORIGINAL[2].load(Ordering::Relaxed);
    // SAFETY: as in `build`.
    let f: RehydrateFn = unsafe { std::mem::transmute::<usize, RehydrateFn>(original) };
    f(this, list, count, descs, sizes)
}

/// Our wrapper of export `name` of `dll` found at `address`, if the probe
/// wraps it.
fn wrap(dll: &str, name: &str, address: usize) -> usize {
    if !on() || !dll.eq_ignore_ascii_case("XboxBvhBuilder.dll") {
        return address;
    }
    let Some(i) = NAMES.iter().position(|n| *n == name) else {
        return address;
    };
    ORIGINAL[i].store(address, Ordering::Relaxed);
    tracing::info!(export = name, "structure builder (VICTORY_BVH_PROBE): the title's calls of this export are counted");
    match i {
        0 => build as BuildFn as usize,
        1 => copy as CopyFn as usize,
        2 => rehydrate as RehydrateFn as usize,
        _ => prebuild as PrebuildFn as usize,
    }
}

/// Resolves through `inner`, binding the title's imports of the builder's
/// entry points to the wrappers above when the probe is on.
pub struct BuilderProbe<'a> {
    pub inner: &'a dyn ImportResolver,
}

impl ImportResolver for BuilderProbe<'_> {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        match (self.inner.resolve(dll, symbol), symbol) {
            (
                Resolution::Found {
                    address,
                    provenance: Provenance::Title,
                },
                ImportSymbol::Name { name, .. },
            ) => Resolution::Found {
                address: wrap(dll, name, address),
                provenance: Provenance::Title,
            },
            (found, _) => found,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangles(index_format: u32, index_count: u32, vertex_count: u32) -> GeometryDesc {
        GeometryDesc {
            kind: TRIANGLES,
            flags: 0,
            transform: 0,
            index_format,
            vertex_format: 6,
            index_count,
            vertex_count,
            index_buffer: 0,
            vertex_start: 0,
            vertex_stride: 12,
        }
    }

    fn desc(kind: u32, flags: u32, count: u32, dest: u64, source: u64) -> BuildDesc {
        BuildDesc {
            dest,
            inputs: Inputs { kind, flags, count, layout: 0, descs: 0 },
            source,
            scratch: 0,
        }
    }

    #[test]
    fn builds_are_counted_by_level_and_kind() {
        let mut c = Counts::default();
        // A bottom level of two geometries, one indexed (R16), one not.
        let g = [triangles(57, 300, 50), triangles(NO_INDICES, 0, 30)];
        c.build(&desc(1, ALLOW_UPDATE | FAST_TRACE, 2, 0x100, 0), &g, 1);
        // Its refit in place, and one from another structure.
        c.build(&desc(1, ALLOW_UPDATE | PERFORM_UPDATE, 2, 0x100, 0x100), &g, 0);
        c.build(&desc(1, PERFORM_UPDATE | FAST_BUILD, 1, 0x200, 0x300), &g[..1], 0);
        // A top level of 40 instances.
        c.build(&desc(TOP, FAST_BUILD, 40, 0x400, 0), &[], 0);
        assert_eq!((c.bottom, c.bottom_refits, c.top, c.top_refits), (1, 2, 1, 0));
        assert_eq!(c.refits_elsewhere, 1);
        assert_eq!(c.geometries, 5);
        assert_eq!(c.triangles, 110 + 110 + 100);
        assert_eq!(c.refit_triangles, 210);
        assert_eq!(c.instances, 40);
        assert_eq!(c.largest, 110);
        assert_eq!((c.allow_update, c.fast_trace, c.fast_build, c.postbuild), (2, 1, 2, 1));
        let text = line(&c, 2.0);
        assert!(text.contains("bottom levels 0.5 built and 1.0 refitted"), "{text}");
        assert!(text.contains("20 instances"), "{text}");
    }

    #[test]
    fn geometry_descriptions_are_read_in_both_layouts() {
        let g = [triangles(57, 3, 3), triangles(57, 6, 6)];
        let mut i = Inputs { kind: 1, flags: 0, count: 2, layout: 0, descs: g.as_ptr() as u64 };
        // SAFETY: pointers to live descriptions.
        assert_eq!(unsafe { geometries(&i) }.len(), 2);
        let pointers = [&g[1] as *const GeometryDesc, std::ptr::null()];
        i.layout = 1;
        i.descs = pointers.as_ptr() as u64;
        // SAFETY: as above; the null one is skipped.
        let read = unsafe { geometries(&i) };
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].index_count, 6);
        // A top level's are instance descriptions on the card: not read.
        i.kind = TOP;
        // SAFETY: not read.
        assert!(unsafe { geometries(&i) }.is_empty());
    }

    #[test]
    fn only_the_builders_entry_points_are_wrapped() {
        // (The probe is off in tests unless asked: nothing is wrapped.)
        if !on() {
            assert_eq!(wrap("XboxBvhBuilder.dll", NAMES[0], 0x1234), 0x1234);
        }
        assert_eq!(wrap("Other.dll", NAMES[0], 0x1234), 0x1234);
        assert_eq!(wrap("XboxBvhBuilder.dll", "?Other@@", 0x1234), 0x1234);
    }

    /// A build that asks for its compacted size gets the bound the title's
    /// prebuild ask gave for the same inputs, written into its slot at once;
    /// a refit, and inputs with no bound known, leave the slot alone.
    #[test]
    fn size_answers_are_written_as_the_bound() {
        let inputs = Inputs { kind: TOP, flags: ALLOW_COMPACTION, count: 40, layout: 0, descs: 0 };
        let key = inputs_key(&inputs, &[]);
        BOUNDS.lock().unwrap().get_or_insert_with(Default::default).insert(key, 0x12_3400);
        let mut slot = Box::new(7u64);
        let asks = [PostbuildDesc { dest: &mut *slot as *mut u64 as u64, kind: COMPACTED_SIZE, _pad: 0 }];
        let mut d = BatchedDesc2 {
            desc: BuildDesc { dest: 0x1000, inputs, source: 0, scratch: 0 },
            postbuild_count: 1,
            postbuild: asks.as_ptr() as u64,
            extra_size: 0,
            extra: 0,
        };
        d.desc.inputs.flags |= PERFORM_UPDATE;
        answer_sizes(0, &d, &[]);
        assert_eq!(*slot, 7, "a refit is not answered");
        d.desc.inputs.flags &= !PERFORM_UPDATE;
        answer_sizes(0, &d, &[]);
        assert_eq!(*slot, 0x12_3400);
        // Other inputs, no bound known, no prebuild of ours (none bound).
        *slot = 7;
        d.desc.inputs.count = 41;
        answer_sizes(0, &d, &[]);
        assert_eq!(*slot, 7);
        assert!(!writable(0) && !writable(&*slot as *const u64 as u64 + 1));
    }
}
