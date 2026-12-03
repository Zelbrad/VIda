//! Translated shaders kept on disk (decision 0003): under the configured
//! cache folder, keyed by the container's content, by the translator's
//! version ([`victory_shader::TRANSLATOR_VERSION`]) and by its settings.
//! A rebuild that leaves the version keeps every translation: the store
//! grows by the shaders a change made translate, not by a whole new set
//! each build (16 GB of sets of earlier builds had piled up when the key
//! was the translator's source). Entries go through `victory-pipeline`'s
//! content-addressed cache, which writes them atomically; an entry that
//! does not read back is translated again.
//!
//! Each entry also names the build of the translator that made it (the
//! BLAKE3 of its sources, `build.rs`). One of an earlier build is served
//! as it is, and counted; `victory shaders` ([`precompile`]) translates it
//! again, keeps the new one and says how many came out different (then
//! the version should have been bumped). `VICTORY_SHADER_FRESH=1` does the
//! same in a run; `VICTORY_SHADER_KEY=source` keys by the translator's
//! source as before (a separate set for each build).
//!
//! The entry is our own encoding of [`HostShader`]: a field added to it
//! must be added to `encode` and `decode` too, and [`FORMAT`] bumped.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The encoding of entries ([`encode`]), part of the key.
const FORMAT: u32 = 2;

use victory_pipeline::{Cache, Converter};
use victory_shader::emit::{HostShader, StaticSampler, UserData};
use victory_shader::resource::RootIndexedView;
use victory_shader::{HwStage, RootType};

static CACHE: OnceLock<Cache> = OnceLock::new();
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);
/// Hits on entries an earlier build of the translator made (served as they
/// are, or when refreshing translated again); of those translated again,
/// how many came out different.
static STALE: AtomicU64 = AtomicU64::new(0);
static REFRESHED: AtomicU64 = AtomicU64::new(0);
static CHANGED: AtomicU64 = AtomicU64::new(0);

/// The build of the translator (the BLAKE3 of its sources, `build.rs`).
const SOURCE: &str = env!("VICTORY_TRANSLATOR");

/// How cached translations are keyed (`VICTORY_SHADER_KEY`).
fn keyed_by_source() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_SHADER_KEY").is_ok_and(|v| v == "source"))
}

/// Whether a run translates entries of an earlier build again
/// (`VICTORY_SHADER_FRESH=1`; [`precompile`] always does).
fn refresh_in_runs() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SHADER_FRESH").is_some_and(|v| v == "1"))
}

/// Keeps translated shaders in `dir` from now on.
pub fn use_shader_cache(dir: PathBuf) {
    match Cache::open(dir) {
        Ok(cache) => {
            let _ = CACHE.set(cache);
        }
        Err(e) => tracing::warn!(error = %e, "no shader cache"),
    }
}

/// Shaders found in the cache and translated since the start.
pub(crate) fn counts() -> (u64, u64) {
    (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed))
}

/// Since the start: entries of an earlier build of the translator met,
/// those of them translated again, and those that came out different.
pub fn stale_counts() -> (u64, u64, u64) {
    (STALE.load(Ordering::Relaxed), REFRESHED.load(Ordering::Relaxed), CHANGED.load(Ordering::Relaxed))
}

/// What identifies a translation beside its container: the translator's
/// version (or with `VICTORY_SHADER_KEY=source` its sources), the form of
/// entries, the settings it runs with, and what it was told of the host.
/// Not our executable: a rebuild of anything else used to translate every
/// shader again.
fn build() -> [u8; 32] {
    // The view heap's null slot differs by host GPU: a translation cached
    // without the clamp must not be served (`host_settings` below).
    crate::descriptor::host::probe_view_limit();
    static FIXED: OnceLock<Vec<u8>> = OnceLock::new();
    let fixed = FIXED.get_or_init(|| {
        let limit = victory_shader::emit::loop_limit();
        if limit != victory_shader::emit::DEFAULT_LOOP_LIMIT {
            tracing::warn!(
                limit,
                "VICTORY_SHADER_LOOP_LIMIT: translated loops stop sooner"
            );
        }
        let mut bytes = if keyed_by_source() {
            SOURCE.as_bytes().to_vec()
        } else {
            format!("version {}", victory_shader::TRANSLATOR_VERSION).into_bytes()
        };
        bytes.extend_from_slice(&FORMAT.to_le_bytes());
        bytes.extend_from_slice(&limit.to_le_bytes());
        // Which group barriers wait is part of the translation too.
        bytes.push(victory_shader::emit::group_sync());
        // So are the switches that pick the form of a wave64 program:
        // without them here a run with `VICTORY_WAVE_WIDE=0` was
        // served the translations an earlier run of the same
        // executable had cached with the switch unset.
        for name in [
            "VICTORY_WAVE_WIDE",
            "VICTORY_WAVE_DEEP_SKIPS",
            "VICTORY_WAVE_OWN_BITS",
            "VICTORY_WAVE_LOCAL",
            "VICTORY_LDS_FLAGS",
            "VICTORY_F16_NEAREST",
            "VICTORY_F16_MODE",
            "VICTORY_CS_DERIVATIVES",
            "VICTORY_HELPER_OWN",
            "VICTORY_FIRSTLANE_OWN",
            "VICTORY_FIRST_HALF",
            "VICTORY_STRICT_JOINS",
            "VICTORY_MESH_OUTPUT_STRICT",
            "VICTORY_BVH_FENCES",
            "VICTORY_BVH_BOUNDS",
            "VICTORY_CUBE_ARRAYS",
            "VICTORY_F32_DENORM",
        ] {
            bytes.extend_from_slice(name.as_bytes());
            bytes.push(b'=');
            if let Some(value) = std::env::var_os(name) {
                bytes.extend_from_slice(value.as_encoded_bytes());
            }
            bytes.push(0);
        }
        // And which clean-up passes ran over the translated code.
        bytes.extend_from_slice(&victory_shader::emit::shader_opt().to_le_bytes());
        // Renderer port 5 (`VICTORY_PORT_CBV=1`): constant buffers read as raw
        // bytes. Only when on, so the translations cached without it keep
        // their key.
        if victory_shader::emit::constants_raw() {
            bytes.extend_from_slice(b"VICTORY_PORT_CBV=1");
        }
        // The node test's second half looked up again (`VICTORY_BVH_PAGE_REUSE=0`),
        // likewise only when set.
        if !victory_shader::emit::bvh_page_reuse() {
            bytes.extend_from_slice(b"VICTORY_BVH_PAGE_REUSE=0");
        }
        // The form of legacy products (`VICTORY_LEGACY_MUL`), likewise only
        // when set: a set of translations of its own per form.
        if let Some(form) = victory_shader::emit::legacy_mul_key() {
            bytes.extend_from_slice(b"VICTORY_LEGACY_MUL=");
            bytes.extend_from_slice(form.as_bytes());
        }
        bytes
    });
    let mut hash = blake3::Hasher::new();
    hash.update(fixed);
    for value in victory_shader::emit::host_settings() {
        hash.update(&value.to_le_bytes());
    }
    *hash.finalize().as_bytes()
}

/// What tells one set of translations from another ([`build`]).
pub(crate) fn translation() -> [u8; 32] {
    build()
}

/// Puts the translation of `container` into the cache before any title asks
/// for it (`victory shaders`): whether it was there already, or why it does
/// not translate. The host is opened first, as a run does: what the card
/// can do decides the form of some programs.
pub fn precompile(container: &[u8]) -> Result<bool, String> {
    let _ = crate::host::host();
    let misses = MISSES.load(Ordering::Relaxed);
    let translate = |c: &[u8]| victory_shader::emit::translate(c).map_err(|e| e.to_string());
    match CACHE.get() {
        Some(cache) => cached(cache, &build(), container, translate, true)?,
        None => translate(container)?,
    };
    // (Counts other threads' misses too: the caller only adds them up.)
    Ok(MISSES.load(Ordering::Relaxed) == misses)
}

// (Ported from the user's VIctory-MTrv0-Ultra build, 2026-11-29.)
/// `VICTORY_NO_VIGNETTE=1`: strips Rockstar's inline `ApplyVignette` block in
/// the 13 `PS_Composite*` / `PS_LateComposite` pixel shaders, keyed only for
/// those containers so all other cached shaders and pipelines stay untouched.
fn no_vignette() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_NO_VIGNETTE").is_some_and(|v| v == "1");
        if on {
            tracing::info!("VICTORY_NO_VIGNETTE=1: PostFX composite vignette disabled");
        }
        on
    })
}

/// `VICTORY_NO_SCREEN_OVERLAY=1`: leaves out the whole-screen texture the
/// PostFX composite blends over the picture
/// (`victory_shader::emit::is_postfx_overlay_container`; an experiment
/// against a dark band at the top of the screen), keyed only for those
/// containers as [`no_vignette`].
fn no_overlay() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_NO_SCREEN_OVERLAY").is_some_and(|v| v == "1");
        if on {
            tracing::info!("VICTORY_NO_SCREEN_OVERLAY=1: PostFX composite screen overlay left out");
        }
        on
    })
}

/// `VICTORY_NO_SCREEN_GRADIENT=1`: the PostFX composite's screen gradient
/// (the timecycle's `postfx_grad_*`, darker at the top, bottom and sides,
/// most at night; VI-Patch's "No Dark Edges") multiplies by 1.0
/// (`victory_shader::emit::is_postfx_gradient_container`), keyed only for
/// those containers as [`no_vignette`].
fn no_gradient() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_NO_SCREEN_GRADIENT").is_some_and(|v| v == "1");
        if on {
            tracing::info!("VICTORY_NO_SCREEN_GRADIENT=1: PostFX composite screen gradient taken out");
        }
        on
    })
}

/// Which PostFX strips apply to `container` (vignette, overlay, gradient)
/// and the mark of their cache key; `None` for none. Without the gradient
/// the marks are the ones they always were.
fn postfx_strips(container: &[u8]) -> Option<(bool, bool, bool, Vec<u8>)> {
    let vignette = no_vignette() && victory_shader::emit::is_postfx_vignette_container(container);
    let overlay = no_overlay() && victory_shader::emit::is_postfx_overlay_container(container);
    let gradient = no_gradient() && victory_shader::emit::is_postfx_gradient_container(container);
    let mut mark: Vec<u8> = match (vignette, overlay) {
        (false, false) if !gradient => return None,
        (false, false) => b"postfx".to_vec(),
        (true, false) => b"postfx no vignette 1".to_vec(),
        (false, true) => b"postfx no overlay 1".to_vec(),
        (true, true) => b"postfx no vignette 1 no overlay 1".to_vec(),
    };
    if gradient {
        mark.extend_from_slice(b" no gradient 1");
    }
    Some((vignette, overlay, gradient, mark))
}

/// The title's batch culling programs, by the first 16 hex digits of their
/// containers' BLAKE3: `CS_Prop_BatchCull`, `CS_Tree_BatchCull`,
/// `CS_Tree_BatchCull_ImposterOnly` and `CS_Prop_BatchNoCull` (the four
/// `flashrec` and `host/card_steps.rs` name too). They are translated with
/// a floor under their stores ([`cull_floor_mb`]), which keeps the title
/// from crashing in its own code.
///
/// What they do: each dispatch is given one raw unordered-access view of
/// the title's whole 174 MB heap ([`CULL_VIEW`]) and writes all it makes
/// through it, at byte addresses it works out from job records it reads
/// through other views: an interlocked add of 1 at `X + 4 + 20 * i` for an
/// instance that passes (`X` is dword 9 of the job's record), a second add
/// at a stride of 16 bytes, and plain stores of the instance slots. The
/// view bounds nothing: wherever the address comes out, the card writes.
///
/// What goes wrong: every few minutes of play (RX 9070 XT) a burst of these
/// adds lands at the heap's first bytes instead: the same amount added to
/// every 20-byte slot over tens of KiB (0xec7 in one burst, 0x140 in
/// another), every burst seen within 262 KiB of the heap's start. The
/// records are not at fault. A run that looked at each dispatch's records
/// at submission (759,282 dispatches, 78 million records) found none with a
/// small `X` (those sampled lay 90 to 115 MB into the heap), none unlike
/// the CPU side of the host copies the dispatch reads, and the bursts came
/// all the same. So the address goes wrong after that, between those copies
/// and the program on the card. Where is not known, and nothing here puts
/// it right.
///
/// Why the title crashes: the start of the heap is not the culling passes'
/// to write. The title keeps there what it builds for the frame, among it
/// its descriptor tables (the 32-byte records `descriptor` leaves in the
/// title's slots, `VIEW_TAG` first) and the nodes of its frame allocator's
/// lists. A count added to a node's pointer moves it by that many bytes;
/// the title follows it some frames later and faults in its own code
/// (access violations at +0x4e9b54a among others, at a pointer plus a small
/// number). With the heap in place on the card (renderer port 1,
/// `VICTORY_PORT_CONSTANTS=1`, the default on AMD cards) the card writes
/// title memory itself, and nothing on the CPU side sees the adds go by: a
/// check of what is landed has nothing to act on.
const CULLS: [&str; 4] = ["17af15c4015cb4b6", "55679a0547649d0b", "89d08e561897d4e5", "fdd56d97a806bcca"];

/// The byte of the title's bindless table at which the descriptor of that
/// view sits (a raw unordered-access view of the whole heap; heap index
/// `(table + 5920) >> 5`). It is the only view the culling programs load
/// from that byte.
const CULL_VIEW: u32 = 5920;

/// `VICTORY_CULL_FLOOR_MB` (16; `0`: off): in the culling programs
/// ([`CULLS`]), a thread whose byte of the whole-heap view lies below this
/// many MiB skips its store or atomic through it.
///
/// The check is part of the translated program
/// (`victory_shader::emit::with_store_floor`), so it holds wherever the
/// write would have gone: title memory in place (port 1) as much as a host
/// copy that is landed. A stray add is dropped. What it should have counted
/// is missing where it belonged either way, so the picture is as it was;
/// the title's records and list nodes are spared.
///
/// The floor is a line drawn between what was seen, not a bound the title
/// gives: strays within 262 KiB of the start, the records' own places 90 MB
/// in and more. A stray above the floor is not caught, and the other
/// programs that write through the same view (`9209777e8face9dd` and
/// `1c4b3c0547e3e6fa` among them) are left alone. Culling output the title
/// should ever place below the floor would be dropped with the strays
/// (plants and props gone for good there, not for a frame): lower the floor
/// then.
///
/// Played on an RX 9070 XT with port 1 on and translator version 8: 230
/// stores got the check (10, 70, 70 and 80 in the four programs), and the
/// longest session played until then had no such crash.
fn cull_floor_mb() -> u32 {
    static MB: OnceLock<u32> = OnceLock::new();
    *MB.get_or_init(|| match std::env::var("VICTORY_CULL_FLOOR_MB") {
        Ok(v) => v.trim().parse().unwrap_or(16).min(2047),
        Err(_) => 16,
    })
}

/// The translation of a console shader container, from the cache when
/// there is one.
pub(crate) fn host_shader(container: &[u8]) -> Result<HostShader, String> {
    // The PostFX composite without its vignette and/or screen overlay
    // (`VICTORY_NO_VIGNETTE`, `VICTORY_NO_SCREEN_OVERLAY`): cached under a key
    // of its own (the build and a mark), so plain translations stay as they are.
    if let Some((vignette, overlay, gradient, mark)) = postfx_strips(container) {
        let translate = |c: &[u8]| {
            victory_shader::emit::with_postfx_gradient_strip(gradient, || {
                victory_shader::emit::with_postfx_strips(vignette, overlay, || victory_shader::emit::translate(c))
            })
            .map_err(|e| e.to_string())
        };
        static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if SAID.fetch_add(1, Ordering::Relaxed) < 13 {
            tracing::info!(vignette, overlay, gradient, "a PostFX composite translated without its vignette, screen overlay or screen gradient");
        }
        return match CACHE.get() {
            Some(cache) => {
                let mut key = blake3::Hasher::new();
                key.update(&build());
                key.update(&mark);
                cached(cache, key.finalize().as_bytes(), container, translate, refresh_in_runs())
            }
            None => translate(container),
        };
    }
    let translate = |c: &[u8]| victory_shader::emit::translate(c).map_err(|e| e.to_string());
    // The title's batch culling programs get a floor under their stores
    // through the whole-heap view ([`CULLS`], [`cull_floor_mb`]): their
    // stray adds at the heap's first bytes crash the title. Translated anew
    // each run and not cached, as the diagnostic below is: an entry made
    // without the floor, or with another one, is never served for them.
    let mb = cull_floor_mb();
    if mb != 0 {
        let hash = &blake3::hash(container).to_hex()[..16];
        if CULLS.contains(&hash) {
            let (shader, stores) =
                victory_shader::emit::with_store_floor(CULL_VIEW, mb << 20, || translate(container));
            match (&shader, stores) {
                (Err(_), _) => {}
                // (The translation changed and the view is no longer told
                // by its table byte: the title is not protected.)
                (Ok(_), 0) => tracing::warn!(
                    hash,
                    "VICTORY_CULL_FLOOR_MB: no store of this culling program was found to go through the view at byte 5920 of its table: nothing keeps it from the first bytes of the title's heap"
                ),
                (Ok(_), stores) => tracing::info!(
                    hash,
                    stores,
                    mb,
                    "VICTORY_CULL_FLOOR_MB: this culling program's stores through its view of the title's whole heap are skipped below that many MiB of it"
                ),
            }
            return shader;
        }
    }
    // A diagnostic (`VICTORY_ZERO_MIP_LOADS=<hash>,…`): the programs named
    // read zeros from every level they load (the title's culling programs:
    // nothing in front of anything in their depth pyramid). Translated
    // anew each run, not cached.
    if let Ok(names) = std::env::var("VICTORY_ZERO_MIP_LOADS") {
        let hash = &blake3::hash(container).to_hex()[..16];
        if names.split(',').any(|n| n.trim().eq_ignore_ascii_case(hash)) {
            tracing::warn!(hash, "VICTORY_ZERO_MIP_LOADS: this program's level reads give zeros");
            return victory_shader::emit::with_zero_mip_loads(|| translate(container));
        }
    }
    match CACHE.get() {
        Some(cache) => cached(cache, &build(), container, translate, refresh_in_runs()),
        None => translate(container),
    }
}

/// The cache entry's converter: the build and the container in, the
/// encoded translation out. `ran` tells a miss from a hit.
struct Translate<'a, F> {
    translate: F,
    /// The build of the translator, written into the entry.
    source: &'a str,
    ran: AtomicBool,
}

impl<F: Fn(&[u8]) -> Result<HostShader, String> + Send + Sync> Converter for Translate<'_, F> {
    fn id(&self) -> &'static str {
        "shader.dxil"
    }
    fn version(&self) -> u32 {
        // The build fingerprint in the input does the versioning.
        1
    }
    fn convert(&self, input: &[u8]) -> anyhow::Result<Vec<u8>> {
        self.ran.store(true, Ordering::Relaxed);
        let shader = (self.translate)(&input[32..]).map_err(anyhow::Error::msg)?;
        Ok(encode(&shader, self.source))
    }
}

/// `refresh`: an entry an earlier build of the translator made is
/// translated again (and replaced) rather than served.
fn cached(
    cache: &Cache,
    build: &[u8; 32],
    container: &[u8],
    translate: impl Fn(&[u8]) -> Result<HostShader, String> + Send + Sync,
    refresh: bool,
) -> Result<HostShader, String> {
    cached_by(cache, build, SOURCE, container, translate, refresh)
}

/// [`cached`] with the build of the translator given (`source`).
fn cached_by(
    cache: &Cache,
    build: &[u8; 32],
    source: &str,
    container: &[u8],
    translate: impl Fn(&[u8]) -> Result<HostShader, String> + Send + Sync,
    refresh: bool,
) -> Result<HostShader, String> {
    let input = [&build[..], container].concat();
    let converter = Translate {
        translate,
        source,
        ran: AtomicBool::new(false),
    };
    let mut old: Option<HostShader> = None;
    for _ in 0..3 {
        let path = cache
            .get_or_convert(&converter, &input)
            .map_err(|e| format!("{e:#}"))?;
        if let Some((shader, made_by)) = std::fs::read(&path).ok().and_then(|b| decode(&b)) {
            let ran = converter.ran.load(Ordering::Relaxed);
            if !ran && made_by != source.as_bytes() {
                STALE.fetch_add(1, Ordering::Relaxed);
                if refresh && old.is_none() {
                    // Translated again in its place; what came out before
                    // is what the new one is compared with.
                    tracing::debug!(path = %path.display(), "shader cache entry of an earlier translator; translating again");
                    old = Some(shader);
                    let _ = std::fs::remove_file(&path);
                    continue;
                }
                static SAID: AtomicBool = AtomicBool::new(false);
                if !SAID.swap(true, Ordering::Relaxed) {
                    tracing::info!("shader translations of an earlier build of the translator (same version) are served; `victory shaders` translates them again");
                }
            }
            if let Some(old) = old.take() {
                REFRESHED.fetch_add(1, Ordering::Relaxed);
                if old != shader {
                    CHANGED.fetch_add(1, Ordering::Relaxed);
                }
            }
            let (counter, what) = if ran {
                (&MISSES, "translated and cached")
            } else {
                (&HITS, "from the cache")
            };
            counter.fetch_add(1, Ordering::Relaxed);
            tracing::debug!(path = %path.display(), "shader {what}");
            return Ok(shader);
        }
        tracing::debug!(path = %path.display(), "unreadable shader cache entry; translating again");
        let _ = std::fs::remove_file(&path);
    }
    MISSES.fetch_add(1, Ordering::Relaxed);
    (converter.translate)(container)
}

const MAGIC: &[u8; 4] = b"VSH2";
const STAGES: [HwStage; 8] = [
    HwStage::Ls,
    HwStage::Hs,
    HwStage::Es,
    HwStage::Gs,
    HwStage::Vs,
    HwStage::Ps,
    HwStage::Ms,
    HwStage::Cs,
];

fn root_code(r: RootType) -> u32 {
    match r {
        RootType::Constants => 0,
        RootType::Descriptor => 1,
        RootType::Table => 2,
        RootType::ImmediateSampler => 3,
        RootType::ResourceHeap => 4,
        RootType::SamplerHeap => 5,
        RootType::Other(x) => 6 + x,
    }
}

fn root_type(code: u32) -> RootType {
    match code {
        0 => RootType::Constants,
        1 => RootType::Descriptor,
        2 => RootType::Table,
        3 => RootType::ImmediateSampler,
        4 => RootType::ResourceHeap,
        5 => RootType::SamplerHeap,
        x => RootType::Other(x - 6),
    }
}

/// Little-endian words and length-prefixed lists, after the build of the
/// translator that made the entry (`source`, length-prefixed).
fn encode(s: &HostShader, source: &str) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let word = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    word(&mut out, source.len() as u32);
    out.extend(source.as_bytes());
    let stage = STAGES.iter().position(|&x| x == s.stage).unwrap_or(0) as u32;
    word(&mut out, stage);
    word(&mut out, s.dxil.len() as u32);
    out.extend(&s.dxil);
    word(&mut out, s.user_data.len() as u32);
    for u in &s.user_data {
        for v in [u.index, u32::from(u.slot), root_code(u.root), u.dword] {
            word(&mut out, v);
        }
    }
    word(&mut out, s.samplers.len() as u32);
    for sampler in &s.samplers {
        for &v in sampler {
            word(&mut out, v);
        }
    }
    word(&mut out, s.static_samplers.len() as u32);
    for t in &s.static_samplers {
        let [u, v, w] = t.address;
        let words = [
            t.filter,
            u,
            v,
            w,
            t.mip_lod_bias.to_bits(),
            t.max_anisotropy,
            t.comparison,
            t.border,
            t.min_lod.to_bits(),
            t.max_lod.to_bits(),
        ];
        for v in words {
            word(&mut out, v);
        }
    }
    for slots in [&s.root_cbvs, &s.root_srvs, &s.root_uavs] {
        word(&mut out, slots.len() as u32);
        out.extend(slots);
    }
    word(&mut out, s.root_indexed_views.len() as u32);
    for view in &s.root_indexed_views {
        for value in [
            u32::from(view.table_slot),
            u32::from(view.constant_slot),
            view.constant_dword,
            view.byte_offset,
            u32::from(view.shift),
        ] {
            word(&mut out, value);
        }
    }
    out
}

/// The shader and the build of the translator that made it.
fn decode(bytes: &[u8]) -> Option<(HostShader, Vec<u8>)> {
    struct Reader<'a>(&'a [u8]);
    impl<'a> Reader<'a> {
        fn take(&mut self, n: usize) -> Option<&'a [u8]> {
            let (head, rest) = self.0.split_at_checked(n)?;
            self.0 = rest;
            Some(head)
        }
        fn word(&mut self) -> Option<u32> {
            Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
        }
        fn list(&mut self) -> Option<Vec<u8>> {
            let n = self.word()? as usize;
            Some(self.take(n)?.to_vec())
        }
    }
    let mut r = Reader(bytes);
    if r.take(4)? != MAGIC {
        return None;
    }
    let made_by = r.list()?;
    let stage = *STAGES.get(r.word()? as usize)?;
    let dxil = r.list()?;
    let n = r.word()? as usize;
    let mut user_data = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        user_data.push(UserData {
            index: r.word()?,
            slot: u8::try_from(r.word()?).ok()?,
            root: root_type(r.word()?),
            dword: r.word()?,
        });
    }
    let n = r.word()? as usize;
    let mut samplers = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        samplers.push([r.word()?, r.word()?, r.word()?, r.word()?]);
    }
    let n = r.word()? as usize;
    let mut static_samplers = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        static_samplers.push(StaticSampler {
            filter: r.word()?,
            address: [r.word()?, r.word()?, r.word()?],
            mip_lod_bias: f32::from_bits(r.word()?),
            max_anisotropy: r.word()?,
            comparison: r.word()?,
            border: r.word()?,
            min_lod: f32::from_bits(r.word()?),
            max_lod: f32::from_bits(r.word()?),
        });
    }
    let root_cbvs = r.list()?;
    let root_srvs = r.list()?;
    let root_uavs = r.list()?;
    let n = r.word()? as usize;
    let mut root_indexed_views = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        root_indexed_views.push(RootIndexedView {
            table_slot: u8::try_from(r.word()?).ok()?,
            constant_slot: u8::try_from(r.word()?).ok()?,
            constant_dword: r.word()?,
            byte_offset: r.word()?,
            shift: u8::try_from(r.word()?).ok().filter(|&s| s < 32)?,
        });
    }
    r.0.is_empty().then_some((
        HostShader {
        stage,
        dxil,
        user_data,
        samplers,
        static_samplers,
        root_cbvs,
        root_srvs,
        root_uavs,
        root_indexed_views,
        },
        made_by,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shader() -> HostShader {
        HostShader {
            stage: HwStage::Ps,
            dxil: b"DXBC and the rest".to_vec(),
            user_data: vec![UserData {
                index: 8,
                slot: 1,
                root: RootType::Table,
                dword: 0,
            }],
            samplers: vec![[0x400, 0xc0_0000, 0x18f0_0000, 0]],
            static_samplers: vec![StaticSampler::from_words([
                0x400,
                0xc0_0000,
                0x18f0_0000,
                0,
            ])],
            root_cbvs: vec![2],
            root_srvs: vec![0, 3],
            root_uavs: vec![1],
            root_indexed_views: vec![RootIndexedView {
                table_slot: 1,
                constant_slot: 2,
                constant_dword: 3,
                byte_offset: 32,
                shift: 5,
            }],
        }
    }

    #[test]
    fn translations_come_back_from_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::open(dir.path()).unwrap();
        let build = [7u8; 32];
        let container = b"a console container".as_slice();
        let runs = AtomicU64::new(0);
        let translate = |_: &[u8]| {
            runs.fetch_add(1, Ordering::Relaxed);
            Ok(shader())
        };
        assert_eq!(cached(&cache, &build, container, translate, false), Ok(shader()));
        assert_eq!(cached(&cache, &build, container, translate, false), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 1, "the second came from disk");

        // Another build translates again.
        assert_eq!(cached(&cache, &[8; 32], container, translate, false), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 2);

        // A damaged entry is a miss, translated and stored again.
        for e in walk(dir.path()) {
            std::fs::write(e, b"VSH2 broken").unwrap();
        }
        assert_eq!(cached(&cache, &build, container, translate, false), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 3);
        assert_eq!(cached(&cache, &build, container, translate, false), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 3);

        // Failures are not stored.
        let fail = |_: &[u8]| Err::<HostShader, _>("unsupported".to_owned());
        assert!(cached(&cache, &build, b"other", fail, false).is_err());
    }

    fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                files.extend(walk(&e.path()));
            } else {
                files.push(e.path());
            }
        }
        files
    }

    #[test]
    fn entries_round_trip_and_reject_damage() {
        let bytes = encode(&shader(), "made by");
        assert_eq!(decode(&bytes), Some((shader(), b"made by".to_vec())));
        assert_eq!(decode(&bytes[..bytes.len() - 1]), None);
        assert_eq!(decode(&[bytes.as_slice(), &[0]].concat()), None);
        assert_eq!(decode(b"VSH0"), None);
        // Entries of the encoding before the translator's build was in them.
        let mut v1 = bytes.clone();
        v1[3] = b'1';
        assert_eq!(decode(&v1), None);
    }

    /// An entry an earlier build of the translator made, under the same
    /// version: served as it is; when refreshing translated again in its
    /// place, and a different result counted.
    #[test]
    fn entries_of_an_earlier_translator_are_served_or_refreshed() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::open(dir.path()).unwrap();
        let build = [9u8; 32];
        let container = b"a container of an earlier build".as_slice();
        let runs = AtomicU64::new(0);
        let old = || {
            let mut s = shader();
            s.dxil = b"the old translation".to_vec();
            s
        };
        let first = |_: &[u8]| {
            runs.fetch_add(1, Ordering::Relaxed);
            Ok(old())
        };
        assert_eq!(cached_by(&cache, &build, "build a", container, first, false), Ok(old()));
        let now = |_: &[u8]| {
            runs.fetch_add(1, Ordering::Relaxed);
            Ok(shader())
        };
        let (stale, refreshed, changed) = stale_counts();
        // The next build, same version: the old translation, not translated.
        assert_eq!(cached_by(&cache, &build, "build b", container, now, false), Ok(old()));
        assert_eq!(runs.load(Ordering::Relaxed), 1);
        // Refreshing: translated again and kept.
        assert_eq!(cached_by(&cache, &build, "build b", container, now, true), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 2);
        // Now the entry is this build's: served when refreshing too.
        assert_eq!(cached_by(&cache, &build, "build b", container, now, true), Ok(shader()));
        assert_eq!(runs.load(Ordering::Relaxed), 2);
        // (Other tests count too; these at least.)
        let (s, r, c) = stale_counts();
        assert!(s >= stale + 2 && r > refreshed && c > changed, "{s} {r} {c}");
    }
}
