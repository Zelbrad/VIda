//! Fallback lighting without ray tracing (`VICTORY_LIGHT_FALLBACK`), ported whole from
//! BackseatDrivers-Unbound/VIctory-Flamingo-Drive 9bbd35e (its `ambient.rs`, GPL-3.0), where it is
//! that tree's stand-in; here it runs instead of ours (`crate::ambient`) while the switch is set
//! (`draw/fallback_hooks.rs`). Its diagnostics' paints are not hooked up here.
//!
//! A stand-in for the indirect light the title traces rays for.
//!
//! With the ray-tracing structure builder off (`crate::pipeline::builder_runs`)
//! the title's rays find nothing. Its program that resolves the diffuse light
//! of its screen probes (`CS_ScreenProbes_TemporalResolve_*`) then leaves the
//! sky's light outdoors, nothing indoors (walls are black where no lamp or
//! sun reaches) and, in blocks of the picture's tiles, what the probes'
//! memory held. Right after that program the light is raised to an estimate
//! and bounded by a multiple of it.
//!
//! That a stand-in can be put there, and in which of the program's images,
//! is beloooo's find (VIctory-Belobug-AMD, 06031237, 4f45ab88, cd9f78ce,
//! GPL-3.0-or-later), which puts a constant there, shaded in creases from the
//! scene's depth. The estimate here is worked out from the frame instead, so
//! it follows the hour, the room and its lamps by itself: the light the
//! visible surfaces send out (the title keeps it for its own screen traces:
//! `CS_CacheScreenSpaceRadiance`, the frame before) is averaged in 64x36
//! cells, and every point gets the mean of the cells weighted by the share of
//! its surroundings they cover, as a directional value (first-order harmonics
//! at 160x90 points, taken between them by depth).
//!
//! What it assumes: what is not on screen sends out what is (with a slow
//! mean of the last seconds, so that turning into a dark corner is not black
//! at once). No occlusion but the creases'.
//!
//! `VICTORY_AMBIENT`:
//! - unset or `0`/`off`: the title's own output.
//! - a number: that share of the estimate (1: all of it).
//! - `constant:<level>`: the constant, as beloooo's fork has it.
//!
//! `VICTORY_AMBIENT_SHADE=<strength>,<radius in metres>` sets the creases.
//! `VICTORY_AMBIENT_ONCE=1`: one bounce of the title's own light, without the
//! stand-in's light coming back to it ([`once`]).
//!
//! The air of a room is lit by the same probes: without rays they hold the
//! sky's light indoors too, a brown veil at sunset. `VICTORY_AMBIENT_AIR`
//! bounds what the air scatters by a multiple of the light around.
//!
//! Reflections are traced too, at half the picture's size: rays the
//! title's screen-space march resolves (`CS_ResolveScreenSpace`) take the
//! light seen on screen; the others go to the structures, find nothing, and
//! `CS_RayMiss` gives each the sky's light from the sky's cube maps (in a
//! cutscene frame, capture haze2: 10 to 30 against 0.01 to 0.1 for the room
//! the eyes and floors are in, and blue). `VICTORY_AMBIENT_SPECULAR` puts in,
//! right after that program, the same estimate taken along the reflected
//! direction ([`Role::Miss`]); the screen-space resolve that comes next
//! still writes what it found over it.
//!
//! The miss program runs three times a frame, its first root constant
//! telling which surfaces (0 opaque, 1 alpha; 2 is taken for water, never
//! checked). `VICTORY_AMBIENT_SPECULAR_LAYERS=<list>` (`0,1` when unset, `0`
//! with `VICTORY_AMBIENT_SPECULAR_ALPHA=0`) names the values that get the
//! estimate; `VICTORY_AMBIENT_SPECULAR_CLAMP=<list>` (none when unset) those
//! that are instead held down, without depth, to the share of the room's slow
//! mean (`reflect_alpha`, port of Proudnoob4/VIctory-NVIDIA 17161c75 as
//! nvbase fd3e8f03 has it); a value in either is followed. Diagnostic builds:
//! `VICTORY_AMBIENT_SPECULAR_TINT=<list>` paints, right after a dispatch of a
//! listed value, every texel it changed in its rays' image a flat colour (0
//! red, 1 green, 2 magenta, others cyan), and with `sky` in the list the
//! estimate paints yellow the texels it leaves as sky (`c.z >= 999`).
//!
//! The screen probes trace rays of their own; those that found nothing get
//! the sky's light from `CS_ScreenProbe_RayMiss` (b48d48f8304e5bd3), into a
//! buffer by ray (R9G9B9E5 dwords at [`PROBE_LIGHT`]). Without structures
//! that is every ray the screen does not resolve, and indoors the sky's light
//! then whitens beds and metal. `VICTORY_AMBIENT_PROBE_CLAMP=<share>[,<sky>]`
//! holds each ray that program wrote down to `share` of the room's slow mean
//! (the mean the clamp of `CS_RayMiss` reads), hue kept, never brighter;
//! `sky` (0 to 1, 0 if not given) is the least share of its own light a ray
//! keeps. Outdoors the slow mean is bright (the sky and sunlit ground are on
//! screen), so the cap is high there and leaves the sky's light about as it
//! is: the shade outdoors keeps it, the room indoors does not. Only the rays
//! the program wrote in this dispatch are held: the program writes a list of
//! rays that missed, by index, into a buffer other rays are in too (its code:
//! the ray's index from a list, `y * 128 + x`), so before it every dword of
//! the view is kept and marked, and after it what is still marked is put back
//! (`probe_clamp_before`). The distance it writes at (1, 104) is a blend
//! toward 1000 m, not a mark of a miss: not read.
//!
//! Held down, the sky's light keeps its blue, and floors and ceilings turn
//! blue. `VICTORY_AMBIENT_PROBE_TINT=<0..1>` also moves the colour of each ray
//! held down toward the slow mean's colour, at the luminance it was held to
//! (1: the room's colour); `VICTORY_AMBIENT_SPECULAR_CLAMP_TINT=<0..1>` the
//! same for the reflections held down by `VICTORY_AMBIENT_SPECULAR_CLAMP`.
//! Both unset: the hue kept, as before. By luminance never brighter.
//!
//! `VICTORY_LIGHT_FALLBACK=<version>`: a lighting mode for PCs that cannot
//! run ray tracing, as one switch ([`fallback`]). Each version is a set of
//! the switches above (and of those below that only it adds); a switch set
//! by itself wins over its version's value. Unset or 0: nothing changes. Off
//! while the structure builder runs, as every stand-in here.
//! `VICTORY_LIGHT_FALLBACK_INDOOR=<factor>` (1 when unset) raises the light
//! indoors: the estimate the diffuse light is raised to, not its bound
//! ([`indoor`]).
//!
//! What changes with where the camera looks (versions 1 and 2): every
//! number above is of the screen. The cells are the light on screen
//! (`keep`); each point's estimate is a weighted mean of the cells (`gather`;
//! a cell's weight is its depth squared over its distance squared, so sky
//! seen through a window, at 1000 m, counts about as much as a wall), and the
//! raise takes 80 % of it and 20 % of the room's slow mean, which follows
//! the screen by 0.04 a keep (`mean`: by keeps, not seconds). So turning from
//! a window to a wall changes the room's light at once. The bound on what the
//! title's resolve left, the air's bound far off, and (through the slow
//! mean) the clamps of reflections and probe rays follow as well. Version 3
//! ([`Steady`]: `VICTORY_LIGHT_FALLBACK_SETTLE` and `_BOUNCE`) settles the
//! level by the clock and adds a least light from the room's bright light.
//! Diagnostics builds measure it: `VICTORY_LIGHT_FALLBACK_SWINGS`. Version 4
//! ([`Refine`]: `VICTORY_LIGHT_FALLBACK_REFLECT`, `_DETAIL`, `_HAZE`, and the
//! held-down reflections and probe rays in the room's colour) is version 3
//! with reflections and the air held to the light around instead of the
//! room's mean, and a near shade of contact.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::s;

use crate::host::{HostList, host};

/// Programs of the title the stand-in follows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Role {
    /// Resolves the diffuse light.
    Resolve,
    /// Keeps the light visible surfaces send out.
    Radiance,
    /// Adds the lamps' light to what the air scatters (the last program
    /// that writes that volume before it is summed up along the view).
    Air,
    /// Gives the reflection rays that found nothing the sky's light
    /// (`CS_RayMiss`, not `CS_RayMiss_Volumetrics` nor the screen probes').
    Miss,
    /// The screen probes' miss program (`CS_ScreenProbe_RayMiss`): the sky's
    /// light for probe rays that found nothing, into a buffer by ray.
    /// Painted (`VICTORY_AMBIENT_SPECULAR_TINT=probe`) or held down to the
    /// room's slow mean (`VICTORY_AMBIENT_PROBE_CLAMP`), no estimate.
    ProbeMiss,
    /// A material's program that shades the rays that hit
    /// (`CS_RaytracingResolve`). Only painted
    /// (`VICTORY_AMBIENT_SPECULAR_TINT=hit`), no stand-in.
    Hit,
}

/// The program's part in this, by its name in the container.
pub(crate) fn role(container: &[u8]) -> Option<Role> {
    let has = |name: &[u8]| container.windows(name.len()).any(|w| w == name);
    if has(b"CS_ScreenProbes_TemporalResolve") {
        Some(Role::Resolve)
    } else if has(b"CS_CacheScreenSpaceRadiance") {
        Some(Role::Radiance)
    } else if has(b"CS_AccumulateLocalLightInscatteringVolume") {
        Some(Role::Air)
    } else if is_miss(container) {
        Some(Role::Miss)
    } else if has(b"CS_ScreenProbe_RayMiss") {
        Some(Role::ProbeMiss)
    } else if has(b"CS_RaytracingResolve") {
        Some(Role::Hit)
    } else {
        None
    }
}

/// `CS_RayMiss_` and the eight hex digits of a variant's hash.
fn is_miss(container: &[u8]) -> bool {
    const NAME: &[u8] = b"CS_RayMiss_";
    container.windows(NAME.len() + 9).any(|w| {
        w.starts_with(NAME) && w[NAME.len()..NAME.len() + 8].iter().all(u8::is_ascii_hexdigit) && w[NAME.len() + 8] == b'_'
    })
}

/// Where the resolve writes the diffuse light (R9G9B9E5 as 32-bit integers)
/// and reads the scene's depth, and where the other writes the light of
/// visible surfaces: root parameter and place in its table, in dwords.
pub(crate) const LIGHT: (u8, u32) = (1, 176);
pub(crate) const DEPTH: (u8, u32) = (0, 464);
/// The depth plane of the same depth-stencil texture, in the resolve's table
/// (ReTerryDavis/ReVIctory f7126d95; `depth_plane_first`).
pub(crate) const DEPTH_PLANE: (u8, u32) = (0, 688);
pub(crate) const RADIANCE: (u8, u32) = (1, 16);
/// Where the light the air scatters is.
pub(crate) const AIR: (u8, u32) = (1, 32);
/// Where the miss program writes the reflected light (R11G11B10, half the
/// picture's size) and where it reads the depth it is given (a 32-bit depth
/// of the picture's size).
pub(crate) const MISS_LIGHT: (u8, u32) = (1, 104);
pub(crate) const MISS_DEPTH: (u8, u32) = (0, 1000);
/// Where the screen probes' miss program writes the light of its rays (a
/// typed buffer of R9G9B9E5 as 32-bit integers, one by ray; at (1, 104) it
/// writes another value of each ray, a distance by its code): from its code
/// (b48d48f8304e5bd3, `CS_ScreenProbe_RayMiss_80a88544`), the two stores to
/// the views at bytes 416 and 448 of the table its constant buffer's sixth
/// dword names.
pub(crate) const PROBE_LIGHT: (u8, u32) = (1, 112);
/// The miss program's first root constant: which surfaces its rays are of.
pub(crate) const MISS_OPAQUE: u32 = 0;
pub(crate) const MISS_ALPHA: u32 = 1;

/// The versions `VICTORY_LIGHT_FALLBACK` has (1 to this).
const FALLBACK_VERSIONS: u8 = 4;

fn parse_fallback(set: &str) -> u8 {
    set.trim().parse::<u8>().ok().filter(|v| (1..=FALLBACK_VERSIONS).contains(v)).unwrap_or(0)
}

/// `VICTORY_LIGHT_FALLBACK=<version>` (0: off; a value it does not have: off).
///
/// 1, "the stand-in, complete": the parts already tested, together. The
/// estimate of the indirect light at 0.8 and the air's bound at 1.5 (the
/// launcher's values), the reflections of opaque and alpha surfaces whose
/// rays found nothing held down to the room's slow mean (the published
/// outdoor stopgap, runs 173 and 179: no glowing white floor, no glowing
/// snake tank), and the screen probes' misses held down the same way (run
/// 180: less white sheen indoors), both moved 0.75 of the way to the room's
/// colour (run 202). Test items 296-299 named some of these but had neither
/// the estimate nor `VICTORY_AMBIENT_SPECULAR`, without which the reflections'
/// clamp never ran (their logs: "0 dispatches of CS_RayMiss followed").
pub(crate) fn fallback() -> u8 {
    static SET: OnceLock<u8> = OnceLock::new();
    *SET.get_or_init(|| {
        let v = parse_fallback(&std::env::var("VICTORY_LIGHT_FALLBACK").unwrap_or_default());
        if v > 0 {
            let Steady { settle, bounce } = steady_of(var_in(v));
            let Refine { reflect, detail, haze } = refine_of(var_in(v));
            tracing::info!(
                version = v,
                indoor = indoor(),
                settle,
                bounce,
                reflect,
                detail,
                haze,
                "VICTORY_LIGHT_FALLBACK: lighting without ray tracing (switches set one by one win; indoor: \
                 VICTORY_LIGHT_FALLBACK_INDOOR; the room's light settles over `settle` seconds: \
                 VICTORY_LIGHT_FALLBACK_SETTLE, 0 off; the bounce of the room's bright light: VICTORY_LIGHT_FALLBACK_BOUNCE; \
                 reflections held to the light around: VICTORY_LIGHT_FALLBACK_REFLECT; a near shade of contact: \
                 VICTORY_LIGHT_FALLBACK_DETAIL; the air held to the light around: VICTORY_LIGHT_FALLBACK_HAZE; 0 off)"
            );
        }
        v
    })
}

/// A switch's value in a version of `VICTORY_LIGHT_FALLBACK`.
fn preset(version: u8, name: &str) -> Option<&'static str> {
    if version == 0 {
        return None;
    }
    // What a version changes from the one it is built on (2 on 1, 3 on 1).
    let own = match (version, name) {
        // 2, "calm": against glare and haze from windows and the sky's
        // blue indoors. Bright cells (windows, lamps) light only what is
        // near them and the light rises slowly (ReVIctory's robust mean);
        // the air far off is bounded half way toward the room's light, not
        // the window's; what the title's resolve left (the sky's light the
        // probes got) counts up to twice the estimate, not four times; the
        // held-down reflections and probe rays take the room's colour; the
        // estimate reads the depth plane's own view first. (Judged wrong:
        // darker rooms, and the exposure then blew out the windows.)
        (2, "VICTORY_AMBIENT_ROBUST") => Some("4"),
        (2, "VICTORY_AMBIENT_AIR_FAR") => Some("0.5"),
        (2, "VICTORY_AMBIENT_MOST") => Some("2"),
        (2, "VICTORY_AMBIENT_SPECULAR_CLAMP_TINT" | "VICTORY_AMBIENT_PROBE_TINT") => Some("1"),
        (2, "VICTORY_AMBIENT_DEPTH_PLANE") => Some("1"),
        // 3, "steady": version 1 with the room's light level settling over
        // seconds instead of following the screen at once, and a bounce of
        // the room's bright light as a least light ([`Steady`]).
        (3 | 4, "VICTORY_LIGHT_FALLBACK_SETTLE") => Some("2"),
        (3 | 4, "VICTORY_LIGHT_FALLBACK_BOUNCE") => Some("0.04"),
        // 4, "steady, local": version 3 with the reflections whose rays
        // found nothing and the air held to the light around the surface
        // seen there, not the room's mean (no floor lit by the window across
        // the room, no veil in dark corners), reflections shaded in creases,
        // a near shade of contact on the diffuse light (arms against the
        // body, folds, pillows on a bed), and the held-down reflections and
        // probe rays in the colour of the light they are held to, none of
        // the sky's blue left (0.75 in versions 1 and 3) ([`Refine`]).
        (4, "VICTORY_LIGHT_FALLBACK_REFLECT" | "VICTORY_LIGHT_FALLBACK_DETAIL" | "VICTORY_LIGHT_FALLBACK_HAZE") => {
            Some("1")
        }
        (4, "VICTORY_AMBIENT_SPECULAR_CLAMP_TINT" | "VICTORY_AMBIENT_PROBE_TINT") => Some("1"),
        _ => None,
    };
    own.or(match name {
        "VICTORY_AMBIENT" => Some("0.8"),
        "VICTORY_AMBIENT_AIR" => Some("1.5"),
        "VICTORY_AMBIENT_SPECULAR" => Some("1"),
        "VICTORY_AMBIENT_SPECULAR_LAYERS" => Some("0,1"),
        "VICTORY_AMBIENT_SPECULAR_CLAMP" => Some("0,1"),
        "VICTORY_AMBIENT_SPECULAR_CLAMP_TINT" => Some("0.75"),
        "VICTORY_AMBIENT_PROBE_CLAMP" => Some("1"),
        "VICTORY_AMBIENT_PROBE_TINT" => Some("0.75"),
        _ => None,
    })
}

/// A switch of the stand-in: as set, else its value in the version of
/// `VICTORY_LIGHT_FALLBACK` (none when that is off).
fn var(name: &str) -> Option<String> {
    var_in(fallback())(name)
}

/// [`var`] for a version given (the line `fallback` writes is made before
/// the version is kept).
fn var_in(version: u8) -> impl Fn(&str) -> Option<String> {
    move |name| std::env::var(name).ok().or_else(|| preset(version, name).map(str::to_owned))
}

/// Version 3's parts (each its own switch, set by version 3):
///
/// - `VICTORY_LIGHT_FALLBACK_SETTLE=<seconds>` (0.1 to 30; unset, 0 or
///   anything else: off, as version 1): the room's light level, which
///   version 1 takes from the screen at once (80 % of every point's
///   estimate is the weighted mean of what is on screen now), settles over
///   this many seconds, by the clock, not by frames. Every point's estimate
///   keeps its shape from the screen but is scaled to the settled level
///   (between a quarter and four times what the screen alone gives), so
///   turning the camera from a window to a wall does not change the room's
///   light at once; standing still, it ends where version 1 does. The level
///   falls twice as slowly as it rises, and never by more than
///   [`RATE_STOPS`] a second. The room's slow mean that the clamps of
///   reflections and probe rays read is the settled level too.
/// - `VICTORY_LIGHT_FALLBACK_BOUNCE=<share>` (0 to 1; with SETTLE): a least
///   light for every point, `share` of the room's bright light (the screen
///   cells' 90th percentile by luminance: a sunlit floor, a window, a lit
///   wall), settled the same way but falling three times as slowly, in the
///   room's colour, shaded in creases. Where the estimate is higher it
///   changes nothing. The light a sunlit floor or window sends into the
///   rest of the room, kept when the camera turns away from them (the
///   living room with ray tracing off: dark when looking at its floor).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Steady {
    settle: f32,
    bounce: f32,
}

/// The most the steady level moves in a second, in stops (doublings).
const RATE_STOPS: f32 = 2.0;
/// The longest step between two keeps of the light seen that counts (a
/// hitch or a load does not move the level at once).
const DT_MOST: f32 = 0.25;
/// The settled level is at most this many times what the screen alone
/// gives, and at least its inverse (`LEVEL_RATIO_MOST` in `SOURCE`, which
/// the tests check).
#[cfg(test)]
const LEVEL_RATIO_MOST: f32 = 4.0;

fn parse_settle(set: Option<&str>) -> f32 {
    set.and_then(|t| t.trim().parse::<f32>().ok()).filter(|v| (0.1..=30.0).contains(v)).unwrap_or(0.0)
}

fn steady_of(var: impl Fn(&str) -> Option<String>) -> Steady {
    let settle = parse_settle(var("VICTORY_LIGHT_FALLBACK_SETTLE").as_deref());
    let bounce = if settle > 0.0 { parse_share(&var("VICTORY_LIGHT_FALLBACK_BOUNCE").unwrap_or_default()) } else { 0.0 };
    Steady { settle, bounce }
}

fn steady() -> Steady {
    static SET: OnceLock<Steady> = OnceLock::new();
    *SET.get_or_init(|| steady_of(var))
}

/// One step of a settled level (log2 of a luminance), as `settle_to` in
/// `SOURCE` does it: toward `now` by the share an exponential of time
/// constant `tau` seconds (`tau * fall` going down) moves in `dt` seconds,
/// and by no more than `rate` stops a second.
#[cfg(test)]
fn settle_to(was: f32, now: f32, dt: f32, tau: f32, fall: f32, rate: f32) -> f32 {
    if !now.is_finite() {
        return was;
    }
    if !was.is_finite() {
        return now;
    }
    let tau = if now < was { tau * fall } else { tau }.max(1e-3);
    let dt = dt.clamp(0.0, DT_MOST);
    let step = (now - was) * (1.0 - (-dt / tau).exp());
    was + step.clamp(-rate * dt, rate * dt)
}

/// The factor every point's estimate is scaled by: the settled level over
/// the screen's, within [`LEVEL_RATIO_MOST`] (as `steady_mean` has it).
#[cfg(test)]
fn level_ratio(settled: f32, screen: f32) -> f32 {
    let k = settled / screen.max(1e-6);
    if k.is_finite() { k.clamp(1.0 / LEVEL_RATIO_MOST, LEVEL_RATIO_MOST) } else { 1.0 }
}

/// The least light the bounce gives, by luminance, as the raise adds it:
/// what `found` lacks of `fill`, in the fill's colour.
#[cfg(test)]
fn with_bounce(found: [f32; 3], fill: [f32; 3]) -> [f32; 3] {
    const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
    let luma = |c: [f32; 3]| c.iter().zip(LUMA).map(|(c, l)| c * l).sum::<f32>();
    let (lo, lf) = (luma(found), luma(fill));
    let k = (lf - lo).max(0.0) / lf.max(1e-6);
    std::array::from_fn(|i| found[i] + fill[i] * k)
}

/// Version 4's parts on top of version 3 (each its own switch, a share from
/// 0 to 1; unset or 0: as version 3, the passes take the paths they took).
///
/// Why (run n55, V3 against ray tracing on, sheet
/// `docs\local\sheets\fallback-v3-issues-n55.jpg`): every reflection ray that
/// found nothing (all but the screen-space march's, opaque and alpha) is held
/// to the room's slow mean (`reflect_alpha`), the same light for every texel
/// of every floor, glass and face: dark corners and the shade under furniture
/// reflect the room's mean, windows and sunlit floor included. With the sky's
/// hue kept at a quarter (`VICTORY_AMBIENT_SPECULAR_CLAMP_TINT` 0.75), that is
/// a blue-grey veil wherever the light around is far under the room's mean,
/// and among the dark screen-space texels a blue-white grain (VIctory-NVIDIA
/// e2d7854e found the same grain with the sky unheld). The diffuse estimate
/// is a mean over 12x12 pixels with one crease shade of 0.6 m: no contact
/// shade at the scale of an arm against a body or a pillow on a bed.
///
/// - `VICTORY_LIGHT_FALLBACK_REFLECT=<0..1>`: the clamped reflections held
///   toward the light around the surface seen at each texel (the points'
///   mean there, last frame's, between the four around; 1mosce's read in
///   VIctory-NVIDIA 88e34a4c, `VICTORY_AMBIENT_SPECULAR_BOUND`), with a
///   fifth of the room's mean as the raise has it, times how open that
///   surface is (the crease shades at the point: specular occlusion), never
///   above the room's mean; their colour goes toward that light's by
///   `VICTORY_AMBIENT_SPECULAR_CLAMP_TINT`.
/// - `VICTORY_LIGHT_FALLBACK_DETAIL=<0..1>`: the strength of a near crease
///   shade ([`NEAR_RADIUS`]) on the diffuse light written (the title's left
///   light and the estimate both) and on the points' openness above.
/// - `VICTORY_LIGHT_FALLBACK_HAZE=<0..1>`: the air near the eye bounded by
///   the light around in its direction when that is under the room's mean,
///   and the air held down taking that light's colour (the probes' sky blue
///   indoors), as far as the share.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Refine {
    reflect: f32,
    detail: f32,
    haze: f32,
}

/// The radius of the near crease shade, in metres (`NEAR_RADIUS` in `SOURCE`).
#[cfg(test)]
const NEAR_RADIUS: f32 = 0.15;

fn refine_of(var: impl Fn(&str) -> Option<String>) -> Refine {
    let get = |name: &str| parse_share(&var(name).unwrap_or_default());
    Refine {
        reflect: get("VICTORY_LIGHT_FALLBACK_REFLECT"),
        detail: get("VICTORY_LIGHT_FALLBACK_DETAIL"),
        haze: get("VICTORY_LIGHT_FALLBACK_HAZE"),
    }
}

fn refine() -> Refine {
    let at_start = refine_at_start();
    if crate::ambient::hybrid() {
        use crate::live::{FB_DETAIL, FB_HAZE};
        return Refine { detail: FB_DETAIL.get().clamp(0.0, 1.0), haze: FB_HAZE.get().clamp(0.0, 1.0), ..at_start };
    }
    at_start
}

fn refine_at_start() -> Refine {
    static SET: OnceLock<Refine> = OnceLock::new();
    *SET.get_or_init(|| refine_of(var))
}

#[cfg(test)]
const LUMA3: [f32; 3] = [0.2126, 0.7152, 0.0722];

#[cfg(test)]
fn luma3(c: [f32; 3]) -> f32 {
    c.iter().zip(LUMA3).map(|(c, l)| c * l).sum()
}

/// A reflection texel the clamp holds down, as `reflect_alpha` does it: the
/// light it is held to (`room`, the room's mean at the share; with `local`,
/// toward `around`, the light around at the share and openness, never above
/// the room's by luminance), and the colour toward that light's by `tint`.
#[cfg(test)]
fn held_reflection(was: [f32; 3], room: [f32; 3], around: [f32; 3], local: f32, tint: f32) -> [f32; 3] {
    let around = {
        let (la, lr) = (luma3(around), luma3(room));
        if la > lr { around.map(|v| v * lr / la.max(1e-6)) } else { around }
    };
    let to: [f32; 3] = std::array::from_fn(|i| room[i] + (around[i] - room[i]) * local);
    let cap = luma3(to).max(1e-5);
    let has = luma3(was);
    if has <= cap {
        return was;
    }
    std::array::from_fn(|i| {
        let down = was[i] * cap / has;
        down + (to[i] - down) * tint.clamp(0.0, 1.0)
    })
}

/// The crease shade's measure, as `crease` in `SOURCE` takes it: for the
/// offsets `v` (metres, from the point) of the surfaces seen around a point
/// of normal `n` at `z` metres, twice the mean of how far each rises over the
/// point's plane (less a bias), over its distance, fading out at `radius`.
/// The shade is `1 - strength * this`, at least 0.
#[cfg(test)]
fn crease_of(v: &[[f32; 3]], n: [f32; 3], z: f32, radius: f32) -> f32 {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let sum: f32 = v
        .iter()
        .map(|&v| {
            let vv = dot(v, v);
            let over = dot(v, n) - 0.004 * z - 0.005;
            over.max(0.0) / (vv + 1e-6).sqrt() * (1.0 - vv / (radius * radius)).clamp(0.0, 1.0)
        })
        .sum();
    2.0 * sum / v.len() as f32
}

/// The air's bound by luminance, as `clear_air` takes it: `air` times the
/// light near (the room's mean; with `haze`, toward the light around in that
/// direction where it is lower) and the light around far off.
#[cfg(test)]
fn air_cap(air: f32, room: f32, there: f32, far: f32, haze: f32) -> f32 {
    let near = if haze > 0.0 { room + (room.min(there) - room) * haze } else { room };
    air * (near + (there - near) * far)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Set {
    Off,
    Estimate(f32),
    Constant(f32),
}

fn parse(set: &str) -> Set {
    let set = set.trim();
    let number = |t: &str| t.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0);
    match set.strip_prefix("constant:") {
        Some(level) => number(level).map_or(Set::Off, Set::Constant),
        None => number(set).map_or(Set::Off, Set::Estimate),
    }
}

fn set() -> Set {
    static SET: OnceLock<Set> = OnceLock::new();
    *SET.get_or_init(|| parse(&var("VICTORY_AMBIENT").unwrap_or_default()))
}

/// Whether a stand-in is on (for the diffuse light, for reflections, or the
/// clamp of the probes' misses): set, and the title's rays find nothing.
pub(crate) fn on() -> bool {
    (set() != Set::Off || specular().is_some() || probe_clamp().is_some()) && !crate::pipeline::builder_runs()
}

/// Whether the stand-in for reflections is set (`VICTORY_AMBIENT_SPECULAR`).
pub(crate) fn specular_on() -> bool {
    specular().is_some()
}

/// `VICTORY_AMBIENT_PROBE_CLAMP=<share>[,<sky>]`: the rays the screen probes'
/// miss program gives the sky's light held down to `share` of the room's
/// slow mean (by luminance, hue kept), keeping at least `sky` (0 to 1, 0 if
/// not given) of their own. Unset or 0: as the title has it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct ProbeClamp {
    share: f32,
    sky: f32,
}

fn parse_probe_clamp(set: &str) -> Option<ProbeClamp> {
    parse_specular(set).map(|Specular { share, sky }| ProbeClamp { share, sky })
}

fn probe_clamp() -> Option<ProbeClamp> {
    static SET: OnceLock<Option<ProbeClamp>> = OnceLock::new();
    *SET.get_or_init(|| parse_probe_clamp(&var("VICTORY_AMBIENT_PROBE_CLAMP").unwrap_or_default()))
}

/// A share from 0 to 1 (unset, not a number or at most 0: 0).
fn parse_share(set: &str) -> f32 {
    set.trim().parse::<f32>().ok().filter(|v| v.is_finite()).map_or(0.0, |v| v.clamp(0.0, 1.0))
}

/// `VICTORY_AMBIENT_PROBE_TINT=<0..1>` (with `VICTORY_AMBIENT_PROBE_CLAMP`):
/// how far the colour of a probe ray held down goes toward the room's slow
/// mean's colour, at the luminance it was held to (1: the room's colour; 0
/// or unset: the ray's own hue, as before). Held down only, never brighter.
fn probe_tint() -> f32 {
    static SET: OnceLock<f32> = OnceLock::new();
    *SET.get_or_init(|| parse_share(&var("VICTORY_AMBIENT_PROBE_TINT").unwrap_or_default()))
}

/// `VICTORY_AMBIENT_SPECULAR_CLAMP_TINT=<0..1>`: the same for the
/// reflections of the values in `VICTORY_AMBIENT_SPECULAR_CLAMP`.
fn specular_clamp_tint() -> f32 {
    static SET: OnceLock<f32> = OnceLock::new();
    *SET.get_or_init(|| parse_share(&var("VICTORY_AMBIENT_SPECULAR_CLAMP_TINT").unwrap_or_default()))
}

/// Whether the probes' misses are held down: set, and the title's rays find
/// nothing (with the structure builder they are misses of real structures,
/// left as they are).
pub(crate) fn probe_clamp_on() -> bool {
    probe_clamp().is_some() && !crate::pipeline::builder_runs()
}

/// `VICTORY_AMBIENT_SPECULAR=<share>[,<sky>]`: reflections whose rays found
/// nothing take `share` of the estimate along the reflected direction
/// instead of the sky's light; `sky` (0 to 1, 0 if not given) of them stays
/// the title's sky, made no brighter than the estimate. Unset or 0: the
/// title's sky.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Specular {
    share: f32,
    sky: f32,
}

fn parse_specular(set: &str) -> Option<Specular> {
    let mut parts = set.split(',').map(|t| t.trim().parse::<f32>().ok().filter(|v| v.is_finite()));
    let share = parts.next().flatten().filter(|v| *v > 0.0)?;
    let sky = parts.next().flatten().map_or(0.0, |v| v.clamp(0.0, 1.0));
    Some(Specular { share, sky })
}

fn specular() -> Option<Specular> {
    static SET: OnceLock<Option<Specular>> = OnceLock::new();
    *SET.get_or_init(|| parse_specular(&var("VICTORY_AMBIENT_SPECULAR").unwrap_or_default()))
}

/// What the stand-in for reflections does after a dispatch of the miss
/// program whose first root constant is a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LayerMode {
    /// As the title has it.
    Left,
    /// The estimate along the reflected direction, from the depth.
    Estimate,
    /// Held down to the share of the room's slow mean, without depth.
    Clamp,
}

/// The values of the miss program's first root constant that get the
/// estimate, and those that get the clamp.
#[derive(Clone, PartialEq, Debug, Default)]
struct Layers {
    estimate: Vec<u32>,
    clamp: Vec<u32>,
}

/// A list of values: numbers apart by commas, spaces or semicolons; other
/// words (`none`) are passed over.
fn parse_list(set: &str) -> Vec<u32> {
    let mut values = Vec::new();
    for v in set.split([',', ' ', ';']).filter_map(|t| t.trim().parse::<u32>().ok()) {
        if !values.contains(&v) {
            values.push(v);
        }
    }
    values
}

/// `VICTORY_AMBIENT_SPECULAR_LAYERS` (unset or empty: opaque, and alpha
/// unless `VICTORY_AMBIENT_SPECULAR_ALPHA=0`, as before) and
/// `VICTORY_AMBIENT_SPECULAR_CLAMP` (unset: none).
fn parse_layers(layers: Option<&str>, clamp: Option<&str>, alpha: Option<&str>) -> Layers {
    let estimate = match layers {
        Some(set) if !set.trim().is_empty() => parse_list(set),
        _ if alpha.is_some_and(|v| v.trim() == "0") => vec![MISS_OPAQUE],
        _ => vec![MISS_OPAQUE, MISS_ALPHA],
    };
    Layers { estimate, clamp: clamp.map(parse_list).unwrap_or_default() }
}

impl Layers {
    fn mode(&self, layer: u32) -> LayerMode {
        if self.clamp.contains(&layer) {
            LayerMode::Clamp
        } else if self.estimate.contains(&layer) {
            LayerMode::Estimate
        } else {
            LayerMode::Left
        }
    }

    /// For the line: `0 estimate, 1 clamp, others left`.
    fn told(&self) -> String {
        let mut values: Vec<u32> = self.estimate.iter().chain(&self.clamp).copied().collect();
        values.sort_unstable();
        values.dedup();
        let mut told: Vec<String> = values
            .iter()
            .map(|&v| format!("{v} {}", if self.mode(v) == LayerMode::Clamp { "clamp" } else { "estimate" }))
            .collect();
        told.push("others left".to_owned());
        told.join(", ")
    }
}

fn layers() -> &'static Layers {
    static SET: OnceLock<Layers> = OnceLock::new();
    SET.get_or_init(|| {
        let var = |name| var(name);
        parse_layers(
            var("VICTORY_AMBIENT_SPECULAR_LAYERS").as_deref(),
            var("VICTORY_AMBIENT_SPECULAR_CLAMP").as_deref(),
            var("VICTORY_AMBIENT_SPECULAR_ALPHA").as_deref(),
        )
    })
}

/// What the stand-in does after a dispatch of the miss program of `layer`
/// (its first root constant).
pub(crate) fn layer_mode(layer: u32) -> LayerMode {
    layers().mode(layer)
}

/// `VICTORY_AMBIENT_SPECULAR_TINT=<list>` (diagnostic builds): the values
/// whose dispatches are painted, with `sky` the texels the estimate leaves as
/// sky, with `probe` the rays the screen probes' miss program gives the sky
/// ([`Role::ProbeMiss`]), with `hit` the texels the programs that shade hits
/// write ([`Role::Hit`]). None of it depends on the stand-in: it paints with
/// the structure builder on as off (`VICTORY_BVH_BUILDER=1`: what is painted
/// by a miss program is then a ray that missed the title's structures).
#[derive(Clone, PartialEq, Debug, Default)]
struct Tint {
    layers: Vec<u32>,
    sky: bool,
    probe: bool,
    hit: bool,
}

fn parse_tint(set: &str) -> Tint {
    let word = |w: &str| set.split([',', ' ', ';']).any(|t| t.trim().eq_ignore_ascii_case(w));
    Tint { layers: parse_list(set), sky: word("sky"), probe: word("probe"), hit: word("hit") }
}

/// What a painted dispatch is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Painted {
    /// The miss program of this first root constant.
    Layer(u32),
    /// The screen probes' miss program.
    Probe,
    /// A program that shades hits.
    Hit,
}

/// Whether the screen probes' misses are painted (`probe`).
pub(crate) fn tint_probe() -> bool {
    tint().probe
}

/// Whether what the programs that shade hits write is painted (`hit`).
pub(crate) fn tint_hit() -> bool {
    tint().hit
}

/// The colour a painted dispatch is given: [`colour_of`] its value, the
/// probes' misses cyan, hits blue.
fn painted_colour(what: Painted) -> [f32; 3] {
    let t = TINT_LEVEL;
    match what {
        Painted::Layer(layer) => colour_of(layer),
        Painted::Probe => [0.0, t, t],
        Painted::Hit => [0.0, 0.0, t],
    }
}

/// `colour` as R9G9B9E5 (DXGI's: red in the low bits, the shared exponent
/// in the top five, biased by 15), the probes' light as the title packs it.
pub(crate) fn rgb9e5(colour: [f32; 3]) -> u32 {
    const MANTISSA: i32 = 9;
    const BIAS: i32 = 15;
    let most = 511.0 / 512.0 * 2f32.powi(31 - BIAS);
    let c = colour.map(|v| if v.is_finite() { v.clamp(0.0, most) } else { 0.0 });
    let top = c[0].max(c[1]).max(c[2]);
    if top <= 0.0 {
        return 0;
    }
    let mut exponent = (top.log2().floor() as i32).max(-BIAS - 1) + 1 + BIAS;
    let mut step = 2f32.powi(exponent - BIAS - MANTISSA);
    if (top / step + 0.5).floor() >= 512.0 {
        exponent += 1;
        step *= 2.0;
    }
    let q = |v: f32| ((v / step + 0.5).floor() as u32).min(511);
    q(c[0]) | q(c[1]) << 9 | q(c[2]) << 18 | (exponent as u32) << 27
}

fn tint() -> &'static Tint {
    static SET: OnceLock<Tint> = OnceLock::new();
    SET.get_or_init(|| {
        if cfg!(feature = "diagnostics") {
            parse_tint(&std::env::var("VICTORY_AMBIENT_SPECULAR_TINT").unwrap_or_default())
        } else {
            Tint::default()
        }
    })
}

/// How bright the tints are: about the sky's light the rays that found
/// nothing are given (10 to 30), so a painted surface shows as the glare does.
const TINT_LEVEL: f32 = 16.0;

/// The flat colour a value's dispatches are painted, if it is listed.
pub(crate) fn tint_colour(layer: u32) -> Option<[f32; 3]> {
    tint().layers.contains(&layer).then(|| colour_of(layer))
}

/// 0 red, 1 green, 2 magenta, others cyan.
fn colour_of(layer: u32) -> [f32; 3] {
    let t = TINT_LEVEL;
    match layer {
        0 => [t, 0.0, 0.0],
        1 => [0.0, t, 0.0],
        2 => [t, 0.0, t],
        _ => [0.0, t, t],
    }
}

/// `VICTORY_AMBIENT_ONCE=1`: the estimate is one bounce of the light the
/// title's own lighting put there, not of the stand-in's too.
///
/// The light the visible surfaces send out (the estimate's source) is that of
/// the frame before, which the stand-in had raised: its own light comes back
/// to it, reflected. With a share `level` of what surfaces send out, and
/// surfaces sending out a share `a` of the light they get (`e` their own),
/// the light settles at `level * e / (1 - level * a)` instead of
/// `level * (a * l + e)`: at 0.8 and walls that send out 0.6, 1.9 times
/// one bounce, more near pale surfaces and lamps (the overexposed rooms).
/// With this switch the raise notes, at the 25 places of each cell that the
/// next keep reads, which share of the light there is the title's own; the
/// keep counts each place's light by that share. Light that is the
/// surface's own (lamps) is counted down as well where the stand-in raised
/// it: shortcut, no albedo to tell the two apart.
fn once() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| var("VICTORY_AMBIENT_ONCE").is_some_and(|v| v == "1"))
}

/// The most the air scatters, as a multiple of the light around
/// (`VICTORY_AMBIENT_AIR=<multiple>`; unset or 0: what the title has).
fn air() -> f32 {
    if crate::ambient::hybrid() {
        return crate::live::FB_AIR.get().max(0.0);
    }
    air_at_start()
}

fn air_at_start() -> f32 {
    static SET: OnceLock<f32> = OnceLock::new();
    *SET.get_or_init(|| {
        let set = var("VICTORY_AMBIENT_AIR").unwrap_or_default();
        set.trim().parse().ok().filter(|v: &f32| v.is_finite() && *v > 0.0).unwrap_or(0.0)
    })
}

/// What the menu's rows for this lighting start at (`crate::live::FB_*`,
/// read with `VICTORY_LIGHT_HYBRID=1`): 0 the estimate's share, 1 `indoor`,
/// 2 the air's bound, 3 `most`, 4 `detail`, 5 `haze`, 6 the probes' clamp's
/// share; as this run's switches and version set them.
pub(crate) fn hybrid_start(which: usize) -> f32 {
    match which {
        0 => match set() {
            Set::Estimate(level) => level,
            _ => 0.8,
        },
        1 => indoor_at_start(),
        2 => air_at_start(),
        3 => knobs().most,
        4 => refine_at_start().detail,
        5 => refine_at_start().haze,
        6 => probe_clamp().map_or(1.0, |p| p.share),
        _ => 0.0,
    }
}

/// The share of the estimate (`hybrid`: the menu's, never under 0.05: at 0
/// the bound on the title's light would black out the sky's light too).
fn level_now(level: f32) -> f32 {
    if crate::ambient::hybrid() { crate::live::FB_LEVEL.get().max(0.05) } else { level }
}

/// `most` (`hybrid`: the menu's).
fn most_now() -> f32 {
    if crate::ambient::hybrid() { crate::live::FB_MOST.get().max(0.25) } else { knobs().most }
}

/// `VICTORY_LIGHT_FALLBACK_INDOOR=<factor>` (0.25 to 3; unset or anything
/// else: 1, as before): the light the diffuse stand-in raises to, the
/// estimate times `VICTORY_AMBIENT` (0.8 in versions 1 and 2), is this many
/// times more, after the bound on what the title's resolve left.
///
/// Why this term: without structures the title's resolve leaves the sky's
/// light outdoors and, indoors, little but what the probes' clamp held down
/// to the room's slow mean (never brighter). The raise then takes the
/// brighter of that and the estimate, so indoors the estimate is the light,
/// while outdoors the sky's light is above it and stays as it was. Of the
/// parts of version 1 it is the only one that adds light to a room: the
/// clamps of reflections and probe rays only hold down, and the air's bound
/// only bounds. Raising `VICTORY_AMBIENT` itself would also raise the bound
/// on what the title left (`VICTORY_AMBIENT_MOST` times the estimate) and
/// so the sky's light outdoors; this factor does not. The stand-in's own
/// light comes back to it a frame later (as surfaces send it out), so the
/// rise in a room is somewhat more than the factor.
fn indoor() -> f32 {
    if crate::ambient::hybrid() {
        return crate::live::FB_INDOOR.get().clamp(0.25, 3.0);
    }
    indoor_at_start()
}

fn indoor_at_start() -> f32 {
    static SET: OnceLock<f32> = OnceLock::new();
    *SET.get_or_init(|| parse_indoor(std::env::var("VICTORY_LIGHT_FALLBACK_INDOOR").ok().as_deref()))
}

fn parse_indoor(set: Option<&str>) -> f32 {
    set.and_then(|t| t.trim().parse::<f32>().ok()).filter(|v| (0.25..=3.0).contains(v)).unwrap_or(1.0)
}

/// The passes' root constants (`SOURCE`'s `Set`).
const ROOT_WORDS: usize = 27;

/// Seconds since the last keep of the light seen (0 at the first; at most
/// [`DT_MOST`]), by the clock: the settled level follows time, not frames.
fn since_last_keep() -> f32 {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    let dt = last.map_or(0.0, |t| now.duration_since(t).as_secs_f32());
    *last = Some(now);
    dt.clamp(0.0, DT_MOST)
}

/// Settings `VICTORY_LIGHT_FALLBACK` brought in (each also a switch of its
/// own); unset, all is as before them.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Knobs {
    /// `VICTORY_AMBIENT_ROBUST=<multiple>`: no cell of the light seen counts
    /// for more than the tenth brightest or this many times the middle one
    /// (its excess lights only what is near it), and the slow mean rises four
    /// times slower than it falls. 0 (unset): every cell as it is.
    robust: f32,
    /// `VICTORY_AMBIENT_MOST=<multiple>`: what the title's resolve left
    /// counts up to this many times the estimate (4).
    most: f32,
    /// `VICTORY_AMBIENT_AIR_FAR=<0..1>`: how far toward the light seen in its
    /// direction the air's bound goes for the farthest air (1: all the way,
    /// as before; lower: nearer the room's light).
    air_far: f32,
    /// `VICTORY_AMBIENT_REFLECT_MOST=<multiple>`: the estimate along a
    /// reflected direction is at most this many times the light around (3).
    reflect_most: f32,
    /// `VICTORY_AMBIENT_MIRROR=<multiple>` (0: off): the reflections the
    /// title resolved held to this many times the estimate along the
    /// reflected direction ([`Role::Reflect`]).
    mirror_most: f32,
}

/// A number of at least `least` (and finite), else `default`.
fn number_at_least(set: Option<&str>, least: f32, default: f32) -> f32 {
    set.and_then(|t| t.trim().parse::<f32>().ok()).filter(|v| v.is_finite() && *v >= least).unwrap_or(default)
}

fn parse_knobs(var: impl Fn(&str) -> Option<String>) -> Knobs {
    let get = |name: &str, least: f32, default: f32| number_at_least(var(name).as_deref(), least, default);
    Knobs {
        robust: get("VICTORY_AMBIENT_ROBUST", 0.0, 0.0),
        most: get("VICTORY_AMBIENT_MOST", 0.25, 4.0),
        air_far: get("VICTORY_AMBIENT_AIR_FAR", 0.0, 1.0).min(1.0),
        reflect_most: get("VICTORY_AMBIENT_REFLECT_MOST", 0.1, 3.0),
        mirror_most: get("VICTORY_AMBIENT_MIRROR", 0.0, 0.0),
    }
}

fn knobs() -> Knobs {
    static SET: OnceLock<Knobs> = OnceLock::new();
    *SET.get_or_init(|| parse_knobs(var))
}

/// `VICTORY_AMBIENT_DEPTH_PLANE=1`: the diffuse stand-in reads the depth
/// plane's view at [`DEPTH_PLANE`] first (ReTerryDavis/ReVIctory f7126d95:
/// at [`DEPTH`] the title has its stencil plane, which read as depth puts
/// every point at the far plane: no normals, creases or places). Our tree
/// already passes over a stencil view it recognises and looks for another
/// depth of the image's size; this takes the known place first.
pub(crate) fn depth_plane_first() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| var("VICTORY_AMBIENT_DEPTH_PLANE").is_some_and(|v| v.trim() == "1"))
}

/// Strength and radius of the creases' shade.
fn shade() -> [f32; 2] {
    static SET: OnceLock<[f32; 2]> = OnceLock::new();
    *SET.get_or_init(|| {
        let mut shade = [1.0, 0.6];
        let set = std::env::var("VICTORY_AMBIENT_SHADE").unwrap_or_default();
        for (to, v) in shade.iter_mut().zip(set.split(',')) {
            if let Ok(v) = v.trim().parse() {
                *to = v;
            }
        }
        shade
    })
}

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=27, b0), DescriptorTable(SRV(t0)), DescriptorTable(UAV(u0)), UAV(u1), UAV(u2)"
#define CX 64
#define CY 36
#define CELLS (CX * CY)
#define PX 160
#define PY 90
// (`robust`, `air_far`, `reflect_most`, `mirror_most`: VICTORY_LIGHT_FALLBACK's
// own; at 0, 1, 3 and 0 everything is as before them; `indoor`:
// VICTORY_LIGHT_FALLBACK_INDOOR, at 1 as before it; `settle` and `bounce`:
// version 3's, at 0 as before them; `dt` the seconds since the last keep,
// `rate` the most the settled level moves a second in stops, `tag` the frame
// the diagnostics' measure is of; `reflect_local`, `detail` and `haze`:
// version 4's, at 0 as before them.)
cbuffer Set : register(b0) {
    float level; float constant; float strength; float radius;
    float near; float tan_y; uint width; uint height;
    float follow; float most; float air; float once;
    float sky_tint; float clamp_tint; float robust; float air_far;
    float reflect_most; float mirror_most; float indoor; float settle;
    float dt; float bounce; float rate; uint tag;
    float reflect_local; float detail; float haze;
};
Texture2D<float> depth : register(t0);
// Cells: the light they send out (then, at CELLS, the slow mean), from
// CELLS + 1 on where they are, from SHARES on the share of the title's own
// light at each of the 25 places of a cell the keep reads (x; y: written).
#define SHARES (2 * CELLS + 1)
// After the shares, STATE_SLOTS float4s: version 3's state (the screen's
// mean light now, a: kept; the bounce's least light, a: the settled bright
// luminance; the level ratio, the settled level and bright level in log2,
// set) and the diagnostics' measure (two).
#define STATE (SHARES + 25 * CELLS)
// After the state, one float4 a point (`reflect_local`): how open the surface
// seen there is (x; y: written), for the reflections' shade.
#define OPEN (STATE + 5)
// The near crease shade's radius in metres, and the most pixels it reaches.
#define NEAR_RADIUS 0.15
#define NEAR_PIXELS 48.0
#define LEVEL_RATIO_MOST 4.0
#define FALL_MEAN 2.0
#define FALL_BRIGHT 3.0
RWStructuredBuffer<float4> cells : register(u1);
// Three a point: red, green and blue, each a mean and a direction.
RWStructuredBuffer<float4> points : register(u2);
static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);

// The point seen at a texel, in metres from the eye (x right, y up, z away).
float3 seen(int2 p, float2 size) {
    float d = depth.Load(int3(clamp(p, int2(0, 0), int2(size) - 1), 0));
    float z = min(near / max(d, 1e-7), 1000.0);
    float2 ndc = (float2(p) + 0.5) / size * 2.0 - 1.0;
    return float3(ndc.x * tan_y * size.x / size.y * z, -ndc.y * tan_y * z, z);
}

// (Version 4.) The normal at a texel from the depth around, as the raise
// takes it.
float3 normal_at(int2 p, float2 size, float3 c) {
    float3 l = seen(p + int2(-1, 0), size), r = seen(p + int2(1, 0), size);
    float3 u = seen(p + int2(0, -1), size), d = seen(p + int2(0, 1), size);
    float3 dx = abs(l.z - c.z) < abs(r.z - c.z) ? c - l : r - c;
    float3 dy = abs(u.z - c.z) < abs(d.z - c.z) ? c - u : d - c;
    float3 n = normalize(cross(dy, dx) + float3(0, 0, -1e-9));
    return dot(n, c) > 0.0 ? -n : n;
}

// (Version 4.) A crease shade's measure, as the raise's: `taps` surfaces seen
// within `rad` metres (and `most` pixels) around the point `c` of normal `n`,
// how far each rises over its plane over its distance, twice the mean (`1 -
// strength * this` is how open it is). 0 where it reaches under 1.5 pixels.
float crease(int2 p, float2 size, float3 c, float3 n, float rad, float most_px, int taps, float noise) {
    float px = min(rad * size.y / (2.0 * tan_y * c.z), most_px);
    if (px < 1.5 || c.z >= 400.0) return 0.0;
    float sum = 0.0;
    [loop] for (int i = 0; i < taps; i++) {
        float a = i * 2.399963 + noise * 6.2831853;
        float2 o = float2(cos(a), sin(a)) * (sqrt((i + 0.5) / taps) * px);
        float3 v = seen(p + int2(round(o)), size) - c;
        float vv = dot(v, v);
        float over = dot(v, n) - 0.004 * c.z - 0.005;
        sum += max(over, 0.0) / sqrt(vv + 1e-6) * saturate(1.0 - vv / (rad * rad));
    }
    return 2.0 * sum / taps;
}

#ifdef KEEP
RWTexture2D<float3> radiance : register(u0);
[RootSignature(RS)]
[numthreads(8, 4, 1)]
void keep(uint3 at : SV_DispatchThreadID) {
    uint w, h;
    radiance.GetDimensions(w, h);
    float3 sum = 0;
    for (uint y = 0; y < 5; y++) for (uint x = 0; x < 5; x++) {
        uint2 p = uint2((float2(at.xy) + (float2(x, y) + 0.5) / 5.0) * float2(w, h) / float2(CX, CY));
        float3 c = max(radiance[p], 0.0);
        c = any(isnan(c)) || any(isinf(c)) ? 0.0 : c;
        // Lamps and glints count, but not for everything.
        c /= max(1.0, dot(c, LUMA) / 20.0);
        // Not the stand-in's own light, reflected (`once`).
        float4 share = cells[SHARES + (at.y * CX + at.x) * 25 + y * 5 + x];
        sum += once > 0.0 && share.y > 0.0 ? c * saturate(share.x) : c;
    }
    cells[at.y * CX + at.x] = float4(sum / 25.0, 1.0);
}
// (`robust`.) The octave of a brightness among BINS (0: black, below 2^-16),
// and the brightness below which a share of what was tallied is (port of
// ReTerryDavis/ReVIctory's `mean`, GPL-3.0-or-later).
#define BINS 32
uint octave(float l) {
    return l < exp2(-16.0) ? 0 : uint(clamp(floor(log2(l)) + 17.0, 1.0, BINS - 1.0));
}
float quantile(uint bins[BINS], float share) {
    uint all = 0;
    for (uint i = 0; i < BINS; i++) all += bins[i];
    float middle = float(all) * share, before = 0.0;
    for (uint j = 0; j < BINS; j++) {
        float n = float(bins[j]);
        if (n > 0.0 && before + n >= middle) {
            return j == 0 ? 0.0 : exp2(float(j) - 17.0 + saturate((middle - before) / n));
        }
        before += n;
    }
    return 0.0;
}
[RootSignature(RS)]
[numthreads(1, 1, 1)]
void mean() {
    float3 sum = 0;
    if (robust > 0.0) {
        // A few bright cells (a window, a lamp, a lit sign) do not lift the
        // light everywhere: none counts for more than the tenth brightest
        // or `robust` times the middle one, whichever is more; what it has
        // above that lights only what is near it (`gather`, by its fourth
        // part: the factor it was held down by).
        uint bins[BINS];
        for (uint o = 0; o < BINS; o++) bins[o] = 0;
        for (uint i = 0; i < CELLS; i++) bins[octave(dot(cells[i].rgb, LUMA))] += 1;
        float cap = max(max(quantile(bins, 0.9), robust * quantile(bins, 0.5)), 1e-6);
        for (uint j = 0; j < CELLS; j++) {
            float3 c = cells[j].rgb;
            float l = dot(c, LUMA);
            float k = l > cap ? cap / l : 1.0;
            cells[j] = float4(c * k, 1.0 / k);
            sum += c * k;
        }
    } else {
        for (uint i = 0; i < CELLS; i++) sum += cells[i].rgb;
    }
    float4 was = cells[CELLS];
    float3 now = sum / CELLS;
    // (`robust`: rises followed four times slower than falls, so lights
    // coming into view do not pump the room.)
    float share = robust > 0.0 && dot(now, LUMA) > dot(was.rgb, LUMA) ? 1.0 - pow(1.0 - follow, 0.25) : follow;
    cells[CELLS] = float4(was.a > 0.0 ? lerp(was.rgb, now, share) : now, 1.0);
}
// (Version 3, `settle`.) A settled level (log2 of a luminance) one step
// toward `now`: as an exponential of `tau` seconds (`tau * fall` going down)
// moves in `dt`, by no more than `rate` stops a second (`settle_to` in
// ambient.rs, which the tests run).
float settle_to(float was, float now, float tau, float fall) {
    float t = max(now < was ? tau * fall : tau, 1e-3);
    float step = (now - was) * (1.0 - exp(-dt / t));
    return was + clamp(step, -rate * dt, rate * dt);
}
groupshared float3 g_sum[256];
groupshared uint g_bins[BINS];
// Instead of `mean` with `settle`: the screen's mean light and its 90th
// percentile by luminance, by 256 threads; the room's slow mean (which the
// clamps of reflections and probe rays read) is the settled level, in the
// screen's colour settled the same way; the ratio the points are scaled by
// and the bounce's least light are kept for `gather` and `raise`.
[RootSignature(RS)]
[numthreads(256, 1, 1)]
void steady_mean(uint3 t : SV_GroupThreadID) {
    uint i = t.x;
    if (i < BINS) g_bins[i] = 0;
    GroupMemoryBarrierWithGroupSync();
    float3 sum = 0;
    for (uint j = i; j < CELLS; j += 256) {
        float3 c = cells[j].rgb;
        sum += c;
        InterlockedAdd(g_bins[octave(dot(c, LUMA))], 1u);
    }
    g_sum[i] = sum;
    GroupMemoryBarrierWithGroupSync();
    for (uint stride = 128; stride > 0; stride >>= 1) {
        if (i < stride) g_sum[i] += g_sum[i + stride];
        GroupMemoryBarrierWithGroupSync();
    }
    if (i != 0) return;
    uint bins[BINS];
    for (uint b = 0; b < BINS; b++) bins[b] = g_bins[b];
    float3 now = g_sum[0] / CELLS;
    float l = dot(now, LUMA);
    float ln = log2(max(l, 1e-6));
    float lb = log2(max(quantile(bins, 0.9), 1e-6));
    float4 st = cells[STATE + 2];
    float4 was = cells[CELLS];
    bool going = st.w > 0.0 && was.a > 0.0;
    float s = going ? settle_to(st.y, ln, settle, FALL_MEAN) : ln;
    float sb = going ? settle_to(st.z, lb, settle, FALL_BRIGHT) : lb;
    // The colour (at luminance 1) settles by the same clock; a black screen
    // keeps the colour it had.
    float3 hue_was = going && dot(was.rgb, LUMA) > 1e-9 ? was.rgb / dot(was.rgb, LUMA) : float3(1, 1, 1);
    float3 hue_now = l > 1e-9 ? now / l : hue_was;
    float3 hue = lerp(hue_was, hue_now, going ? 1.0 - exp(-dt / max(settle, 1e-3)) : 1.0);
    float k = clamp(exp2(s) / max(l, 1e-6), 1.0 / LEVEL_RATIO_MOST, LEVEL_RATIO_MOST);
    cells[CELLS] = float4(hue * exp2(s), 1.0);
    cells[STATE] = float4(now, 1.0);
    cells[STATE + 1] = float4(hue * (bounce * exp2(sb)), exp2(sb));
    cells[STATE + 2] = float4(k, s, sb, 1.0);
}
#endif

#ifdef PLACE
[RootSignature(RS)]
[numthreads(8, 4, 1)]
void place(uint3 at : SV_DispatchThreadID) {
    float2 size = float2(width, height);
    float3 p = seen(int2((float2(at.xy) + 0.5) * size / float2(CX, CY)), size);
    cells[CELLS + 1 + at.y * CX + at.x] = float4(p, p.z * p.z);
}
#endif

#ifdef GATHER
[RootSignature(RS)]
[numthreads(8, 2, 1)]
void gather(uint3 at : SV_DispatchThreadID) {
    float2 size = float2(width, height);
    float3 p = seen(int2((float2(at.xy) + 0.5) * size / float2(PX, PY)), size);
    float r2 = 0.25 + 0.0025 * p.z * p.z;
    float whole = 0;
    float3 toward = 0, light = 0, red = 0, green = 0, blue = 0;
    for (uint i = 0; i < CELLS; i++) {
        float4 c = cells[CELLS + 1 + i];
        float4 cell = cells[i];
        float3 d = c.xyz - p;
        float dd = dot(d, d);
        // What a bright cell had above the others' (`mean`, `robust`) lights
        // only what is near it (its fourth part is 1 otherwise: as before).
        float3 L = cell.rgb * (1.0 + max(cell.a - 1.0, 0.0) * r2 / (dd + r2));
        float w = c.w / (dd + r2);
        float3 dir = d / sqrt(dd + 0.25 * r2);
        whole += w;
        toward += w * dir;
        light += w * L;
        red += w * L.r * dir;
        green += w * L.g * dir;
        blue += w * L.b * dir;
    }
    whole = max(whole, 1e-6);
    light /= whole;
    toward /= whole;
    uint at0 = (at.y * PX + at.x) * 3;
    // (`settle`: the shape from the screen, the level the settled one.)
    float k = settle > 0.0 && cells[STATE + 2].w > 0.0 ? cells[STATE + 2].x : 1.0;
    points[at0] = k * float4(red / whole - light.r * toward, light.r);
    points[at0 + 1] = k * float4(green / whole - light.g * toward, light.g);
    points[at0 + 2] = k * float4(blue / whole - light.b * toward, light.b);
    // (`reflect_local`: how open the surface seen at the point is, by the
    // raise's crease shade and, with `detail`, the near one; what the
    // reflections held to the light around are shaded by.)
    if (reflect_local > 0.0) {
        int2 pp = int2((float2(at.xy) + 0.5) * size / float2(PX, PY));
        float3 n = normal_at(pp, size, p);
        float noise = frac(52.9829189 * frac(dot(float2(pp), float2(0.06711056, 0.00583715))));
        float open = saturate(1.0 - strength * crease(pp, size, p, n, radius, 128.0, 12, noise));
        if (detail > 0.0) open *= saturate(1.0 - detail * crease(pp, size, p, n, NEAR_RADIUS, NEAR_PIXELS, 8, noise));
        cells[OPEN + at.y * PX + at.x] = float4(open, 1.0, 0.0, 0.0);
    }
}
#endif

#ifdef AIR
RWTexture3D<float3> scattered : register(u0);
// No more than a multiple of the light around: of the room as the last
// seconds showed it, and of the surface seen in this direction (towards a
// window the air outside may be as bright as the sky is).
[RootSignature(RS)]
[numthreads(8, 8, 2)]
void clear_air(uint3 at : SV_DispatchThreadID) {
    uint w, h, d;
    scattered.GetDimensions(w, h, d);
    if (at.x >= w || at.y >= h || at.z >= d) return;
    uint2 q = min(uint2((float2(at.xy) + 0.5) / float2(w, h) * float2(PX, PY)), uint2(PX - 1, PY - 1));
    uint at0 = (q.y * PX + q.x) * 3;
    float3 seen_there = float3(points[at0].w, points[at0 + 1].w, points[at0 + 2].w);
    // (`air_far` below 1: the air far off is bounded nearer the room's light,
    // so a window's sky does not light the haze in front of it.)
    float far = float(at.z) / float(d) * air_far;
    float near_light = dot(cells[CELLS].rgb, LUMA);
    // (`haze`: the air near the eye bounded by the light around in its
    // direction where that is under the room's mean: no veil of the room's
    // light, windows included, in front of a dark corner.)
    float there = dot(seen_there, LUMA);
    if (haze > 0.0) near_light = lerp(near_light, min(near_light, there), haze);
    float cap = air * lerp(near_light, there, far);
    float3 c = scattered[at];
    float has = dot(c, LUMA);
    if (has > cap) {
        float3 held = c * (cap / has);
        // (`haze`: and in that light's colour, not the sky's the probes gave
        // it indoors, at the same luminance.)
        if (haze > 0.0) held = lerp(held, seen_there * (cap / max(there, 1e-6)), haze);
        scattered[at] = held;
    }
}
#endif

#ifdef REFLECT
RWTexture2D<float3> reflected : register(u0);
// Each texel of the reflections' image (half the picture's size): the light
// the points around send along the reflected direction, as `raise` takes it
// along the normal; `level` is the share, `constant` the share of the
// title's sky kept, made no brighter than that.
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void reflect_light(uint3 at : SV_DispatchThreadID) {
    uint w, h;
    reflected.GetDimensions(w, h);
    if (at.x >= w || at.y >= h) return;
    float2 size = float2(width, height);
    int2 p = int2((float2(at.xy) + 0.5) * size / float2(w, h));
    float3 c = seen(p, size);
    // Nothing is reflected by the sky. (`sky_tint` > 0, diagnostics: those
    // texels painted yellow.)
    if (c.z >= 999.0) {
        if (sky_tint > 0.0) reflected[at.xy] = float3(sky_tint, sky_tint, 0.0);
        return;
    }
    float3 l = seen(p + int2(-1, 0), size), r = seen(p + int2(1, 0), size);
    float3 u = seen(p + int2(0, -1), size), d = seen(p + int2(0, 1), size);
    float3 dx = abs(l.z - c.z) < abs(r.z - c.z) ? c - l : r - c;
    float3 dy = abs(u.z - c.z) < abs(d.z - c.z) ? c - u : d - c;
    float3 n = normalize(cross(dy, dx) + float3(0, 0, -1e-9));
    if (dot(n, c) > 0.0) n = -n;
    float3 v = normalize(c);
    float3 ray = v - 2.0 * dot(v, n) * n;
    float2 g = (float2(p) + 0.5) / size * float2(PX, PY) - 0.5;
    int2 g0 = int2(floor(g));
    float2 f = g - float2(g0);
    float4 sr = 0, sg = 0, sb = 0;
    float sum = 0;
    for (int k = 0; k < 4; k++) {
        int2 q = clamp(g0 + int2(k & 1, k >> 1), int2(0, 0), int2(PX, PY) - 1);
        float z = seen(int2((float2(q) + 0.5) * size / float2(PX, PY)), size).z;
        float2 b = float2(k & 1 ? f.x : 1 - f.x, k >> 1 ? f.y : 1 - f.y);
        float wgt = (b.x * b.y + 1e-3) / (0.02 + abs(z - c.z) / c.z);
        uint at0 = (q.y * PX + q.x) * 3;
        sr += wgt * points[at0];
        sg += wgt * points[at0 + 1];
        sb += wgt * points[at0 + 2];
        sum += wgt;
    }
    float3 all = float3(sr.w, sg.w, sb.w) / sum;
    // Radiance from the first moments: three times the direction's share
    // for an even spread of directions, a little less for a smooth image.
    float3 found = all + 2.0 * float3(dot(sr.xyz, ray), dot(sg.xyz, ray), dot(sb.xyz, ray)) / sum;
    found = clamp(found, 0.1 * all, reflect_most * all);
    found = lerp(found, cells[CELLS].rgb, 0.2) * level;
    found = any(isnan(found)) || any(isinf(found)) ? 0.0 : max(found, 0.0);
    float3 was = reflected[at.xy];
    was = any(isnan(was)) || any(isinf(was)) ? 0.0 : max(was, 0.0);
    float has = dot(was, LUMA);
    was *= min(1.0, dot(found, LUMA) / max(has, 1e-6));
    reflected[at.xy] = lerp(found, was, constant);
}
#endif

#ifdef CLAMP
RWTexture2D<float3> reflected : register(u0);
// The values in VICTORY_AMBIENT_SPECULAR_CLAMP: the reflections held to
// `level` times the room's slow mean, downward only, with no depth read
// (Proudnoob4/VIctory-NVIDIA 17161c75, as nvbase fd3e8f03 has it).
//
// (`reflect_local`, version 4.) The light around the surface seen at a
// texel, at the share: the points' mean there (last frame's: the points are
// gathered later in the frame), between the four around, with a fifth of the
// room's mean as the raise takes it, times how open the surface is; never
// above the room's mean by luminance. Where no point was gathered yet, the
// room's mean. (Reading the points by the texel's place: 1mosce's
// `bound_light`, VIctory-NVIDIA 88e34a4c, GPL-3.0-or-later.)
float3 light_around(uint2 t, uint w, uint h, float3 room) {
    float2 g = (float2(t) + 0.5) / float2(w, h) * float2(PX, PY) - 0.5;
    int2 g0 = int2(floor(g));
    float2 f = g - float2(g0);
    float3 sum = 0;
    float open = 0.0, got = 0.0;
    for (int k = 0; k < 4; k++) {
        int2 q = clamp(g0 + int2(k & 1, k >> 1), int2(0, 0), int2(PX, PY) - 1);
        float b = (k & 1 ? f.x : 1.0 - f.x) * (k >> 1 ? f.y : 1.0 - f.y);
        uint i = q.y * PX + q.x;
        float4 o = cells[OPEN + i];
        if (o.y <= 0.0) continue;
        uint at0 = i * 3;
        sum += b * float3(points[at0].w, points[at0 + 1].w, points[at0 + 2].w);
        open += b * saturate(o.x);
        got += b;
    }
    if (got < 1e-3) return room;
    float3 around = lerp(sum / got, max(cells[CELLS].rgb, 0.0), 0.2) * level * (open / got);
    around = any(isnan(around)) || any(isinf(around)) ? room : max(around, 0.0);
    float la = dot(around, LUMA), lr = dot(room, LUMA);
    return la > lr ? around * (lr / max(la, 1e-6)) : around;
}
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void reflect_alpha(uint3 at : SV_DispatchThreadID) {
    uint w, h;
    reflected.GetDimensions(w, h);
    if (at.x >= w || at.y >= h) return;
    float3 room = max(cells[CELLS].rgb, 0.0) * level;
    // (`reflect_local`: toward the light around the surface seen there.)
    if (reflect_local > 0.0) room = lerp(room, light_around(at.xy, w, h, room), reflect_local);
    float3 was = reflected[at.xy];
    was = any((asuint(was) & 0x7f800000u) == 0x7f800000u) ? 0.0 : max(was, 0.0);
    float has = dot(was, LUMA);
    float cap = max(dot(room, LUMA), 1e-5);
    // VICTORY_AMBIENT_SPECULAR_CLAMP_TINT: the colour toward the room's, at
    // the same luminance (`room` is at the cap but for a black room).
    if (has > cap) reflected[at.xy] = lerp(was * (cap / has), room, saturate(clamp_tint));
}
#endif

#ifdef RAISE
RWTexture2D<uint> light : register(u0);
float3 unpack(uint v) {
    return float3(v & 511, (v >> 9) & 511, (v >> 18) & 511) * exp2(float(v >> 27) - 24.0);
}
uint pack(float3 c) {
    c = clamp(c, 0.0, 65408.0);
    float top = max(c.r, max(c.g, c.b));
    int e = clamp(int(floor(log2(max(top, 1e-9)))) + 16, 0, 31);
    float scale = exp2(float(24 - e));
    if (top * scale >= 511.5) { e = min(e + 1, 31); scale = exp2(float(24 - e)); }
    uint3 m = min(uint3(c * scale + 0.5), 511u);
    return m.r | (m.g << 9) | (m.b << 18) | (uint(e) << 27);
}
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void raise(uint3 at : SV_DispatchThreadID) {
    float2 size = float2(width, height);
    if (at.x >= width || at.y >= height) return;
    int2 p = int2(at.xy);
    float3 c = seen(p, size);
    float3 l = seen(p + int2(-1, 0), size), r = seen(p + int2(1, 0), size);
    float3 u = seen(p + int2(0, -1), size), d = seen(p + int2(0, 1), size);
    float3 dx = abs(l.z - c.z) < abs(r.z - c.z) ? c - l : r - c;
    float3 dy = abs(u.z - c.z) < abs(d.z - c.z) ? c - u : d - c;
    float3 n = normalize(cross(dy, dx) + float3(0, 0, -1e-9));
    if (dot(n, c) > 0.0) n = -n;
    // How open it is (as in beloooo's cd9f78ce).
    float open = 1.0;
    float px = min(radius * size.y / (2.0 * tan_y * c.z), 128.0);
    float noise = frac(52.9829189 * frac(dot(float2(p), float2(0.06711056, 0.00583715))));
    if (strength > 0.0 && px >= 1.5 && c.z < 400.0) {
        float sum = 0.0;
        const int N = 12;
        for (int i = 0; i < N; i++) {
            float a = i * 2.399963 + noise * 6.2831853;
            float2 o = float2(cos(a), sin(a)) * (sqrt((i + 0.5) / N) * px);
            float3 v = seen(p + int2(round(o)), size) - c;
            float vv = dot(v, v);
            float over = dot(v, n) - 0.004 * c.z - 0.005;
            sum += max(over, 0.0) / sqrt(vv + 1e-6) * saturate(1.0 - vv / (radius * radius));
        }
        open = saturate(1.0 - strength * 2.0 * sum / N);
    }
    float3 found;
    if (constant > 0.0) {
        found = float3(1.0, 0.98, 0.94) * constant * open;
        light[p] = pack(found);
        return;
    }
    // Between the four points around, those at its own depth first; which
    // four is dithered a little.
    float2 g = (float2(p) + 0.5) / size * float2(PX, PY) - 0.5 + (noise - 0.5) * 0.5;
    int2 g0 = int2(floor(g));
    float2 f = g - float2(g0);
    float4 sr = 0, sg = 0, sb = 0;
    float sum = 0;
    for (int k = 0; k < 4; k++) {
        int2 q = clamp(g0 + int2(k & 1, k >> 1), int2(0, 0), int2(PX, PY) - 1);
        float z = seen(int2((float2(q) + 0.5) * size / float2(PX, PY)), size).z;
        float2 b = float2(k & 1 ? f.x : 1 - f.x, k >> 1 ? f.y : 1 - f.y);
        float w = (b.x * b.y + 1e-3) / (0.02 + abs(z - c.z) / c.z);
        uint at0 = (q.y * PX + q.x) * 3;
        sr += w * points[at0];
        sg += w * points[at0 + 1];
        sb += w * points[at0 + 2];
        sum += w;
    }
    float3 all = float3(sr.w, sg.w, sb.w) / sum;
    found = all + 1.2 * float3(dot(sr.xyz, n), dot(sg.xyz, n), dot(sb.xyz, n)) / sum;
    found = clamp(found, 0.2 * all, 2.5 * all);
    found = lerp(found, cells[CELLS].rgb, 0.2) * level * open;
    // (`settle`: the bound below is as the screen's level alone would make
    // it, never lower; `bounce`: the least light, what `found` lacks of it
    // added in its colour.)
    bool steady = settle > 0.0 && cells[STATE + 2].w > 0.0;
    float bound = dot(found, LUMA) * (steady ? max(1.0, 1.0 / max(cells[STATE + 2].x, 1e-3)) : 1.0);
    if (steady && bounce > 0.0) {
        float3 fill = cells[STATE + 1].rgb * level * open;
        float lf = dot(fill, LUMA);
        found += fill * (max(lf - dot(found, LUMA), 0.0) / max(lf, 1e-6));
    }
    float3 was = unpack(light[p]);
    // Magenta/violet garbage the probes' memory held (green far under red and
    // blue): dropped, as VIctory-Belobug-AMD does (ambient.rs, "Filter magenta
    // garbage probes"). Seen on an RTX 5080 as a purple-blue glow on a lit
    // sheet of paper in the prison cell; not an AMD-only fault.
    if (was.g < 0.5 * min(was.r, was.b) && max(was.r, was.b) > 0.02) was = 0.0;
    // And the bluer kind of it (blue over 2.5x green and over red): left as
    // a faint violet by the line above. The sky's light keeps green above
    // 0.4x blue, sunsets keep blue low, so neither is touched.
    if (was.b > 2.5 * was.g && was.b > was.r && was.b > 0.02) was = 0.0;
    // What the program left counts as far as it can be true: the sky's light
    // outdoors, not the blocks of other memory.
    float top = max(bound * most, 1e-6);
    float has = dot(was, LUMA);
    was *= min(1.0, top / max(has, 1e-6));
    // (`indoor`: the estimate raised after the bound above, which stays the
    // estimate's: where the title left the sky's light above it, outdoors,
    // nothing changes.)
    float3 now = max(was, found * indoor);
    // (`detail`, version 4: a near crease shade on all of it, the title's
    // light and the estimate: contact, as an arm against the body, the folds
    // of a cover, a pillow on the bed.)
    if (detail > 0.0) now *= saturate(1.0 - detail * crease(p, size, c, n, NEAR_RADIUS, NEAR_PIXELS, 8, noise));
    light[p] = pack(now);
    if (once > 0.0) {
        // At the places the next keep reads, the share of the light that is
        // the title's own.
        float2 gc = (float2(p) + 0.5) / size * float2(CX, CY);
        uint2 cell = min(uint2(gc), uint2(CX - 1, CY - 1));
        uint2 k = min(uint2((gc - float2(cell)) * 5.0), uint2(4, 4));
        uint2 q = uint2((float2(cell) + (float2(k) + 0.5) / 5.0) * size / float2(CX, CY));
        if (q.x == uint(p.x) && q.y == uint(p.y)) {
            float share = dot(was, LUMA) / max(dot(now, LUMA), 1e-6);
            cells[SHARES + (cell.y * CX + cell.x) * 25 + k.y * 5 + k.x] = float4(share, 1.0, 0.0, 0.0);
        }
    }
}
// (Diagnostics builds, after `raise`: what the stand-in gave this frame, for
// the line of its swings.) Means by luminance of the diffuse light written
// (at the cells' 64x36 places), of the estimate at the points, of the light
// seen on screen (the cells); the room's slow mean, the level ratio and the
// bounce's least light. Both tagged with the frame.
groupshared float3 g_measure[256];
[RootSignature(RS)]
[numthreads(256, 1, 1)]
void measure(uint3 t : SV_GroupThreadID) {
    uint i = t.x;
    float3 m = 0;
    for (uint j = i; j < CELLS; j += 256) {
        uint2 q = uint2(j % CX, j / CX);
        uint2 p = min(uint2((float2(q) + 0.5) * float2(width, height) / float2(CX, CY)), uint2(width - 1, height - 1));
        m.x += dot(unpack(light[p]), LUMA);
        m.z += dot(max(cells[j].rgb, 0.0), LUMA);
    }
    for (uint n = i; n < PX * PY; n += 256) {
        uint a = n * 3;
        m.y += dot(float3(points[a].w, points[a + 1].w, points[a + 2].w), LUMA);
    }
    g_measure[i] = m;
    GroupMemoryBarrierWithGroupSync();
    for (uint stride = 128; stride > 0; stride >>= 1) {
        if (i < stride) g_measure[i] += g_measure[i + stride];
        GroupMemoryBarrierWithGroupSync();
    }
    if (i != 0) return;
    float3 all = g_measure[0];
    bool steady = settle > 0.0 && cells[STATE + 2].w > 0.0;
    cells[STATE + 3] = float4(all.x / CELLS, all.y / (PX * PY), all.z / CELLS, asfloat(tag));
    cells[STATE + 4] = float4(
        dot(cells[CELLS].rgb, LUMA),
        steady ? cells[STATE + 2].x : 1.0,
        steady && bounce > 0.0 ? dot(cells[STATE + 1].rgb, LUMA) * level : 0.0,
        asfloat(tag));
}
#endif
"#;

/// Bytes of the cells' buffer and of the points'.
const CELLS: u64 = 64 * 36;
/// The first float4 of version 3's state in the cells (`STATE` in
/// `SOURCE`), and how many there are (three of the state, two of the
/// diagnostics' measure).
const STATE: u64 = 2 * CELLS + 1 + 25 * CELLS;
const STATE_SLOTS: u64 = 5;
/// Then version 4's openness of each point (`OPEN` in `SOURCE`).
const OPEN: u64 = STATE + STATE_SLOTS;
const OPEN_SLOTS: u64 = 160 * 90;
const CELL_BYTES: u64 = (OPEN + OPEN_SLOTS) * 16;
const POINT_BYTES: u64 = 160 * 90 * 48;

struct Pass {
    root: ID3D12RootSignature,
    keep: ID3D12PipelineState,
    mean: ID3D12PipelineState,
    /// `steady_mean`, with `VICTORY_LIGHT_FALLBACK_SETTLE`.
    steady_mean: Option<ID3D12PipelineState>,
    place: ID3D12PipelineState,
    gather: ID3D12PipelineState,
    raise: ID3D12PipelineState,
    air: ID3D12PipelineState,
    reflect: ID3D12PipelineState,
    clamp: ID3D12PipelineState,
    /// The measure of the swings (diagnostics builds, unless
    /// `VICTORY_LIGHT_FALLBACK_SWINGS=0`).
    #[cfg(feature = "diagnostics")]
    measure: Option<ID3D12PipelineState>,
    cells: ID3D12Resource,
    points: ID3D12Resource,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn make(device: &ID3D12Device, buffer: impl Fn(u64) -> Option<ID3D12Resource>) -> windows::core::Result<Pass> {
    let mut root: Option<ID3D12RootSignature> = None;
    let mut pipeline = |part: &str, entry| -> windows::core::Result<ID3D12PipelineState> {
        let code = crate::host::compile(&format!("#define {part}\n{SOURCE}"), entry, s!("cs_5_1"))?;
        // SAFETY: the root signature is inside the shader; plain creations.
        unsafe {
            if root.is_none() {
                root = Some(device.CreateRootSignature(0, &code)?);
            }
            let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            };
            device.CreateComputePipelineState(&desc)
        }
    };
    let keep = pipeline("KEEP", s!("keep"))?;
    let mean = pipeline("KEEP", s!("mean"))?;
    let steady_mean = if steady().settle > 0.0 { Some(pipeline("KEEP", s!("steady_mean"))?) } else { None };
    #[cfg(feature = "diagnostics")]
    let measure = if swings_on() { Some(pipeline("RAISE", s!("measure"))?) } else { None };
    let place = pipeline("PLACE", s!("place"))?;
    let gather = pipeline("GATHER", s!("gather"))?;
    let raise = pipeline("RAISE", s!("raise"))?;
    let air = pipeline("AIR", s!("clear_air"))?;
    let reflect = pipeline("REFLECT", s!("reflect_light"))?;
    let clamp = pipeline("CLAMP", s!("reflect_alpha"))?;
    let made = |bytes| buffer(bytes).ok_or_else(windows::core::Error::empty);
    Ok(Pass {
        root: root.ok_or_else(windows::core::Error::empty)?,
        keep,
        mean,
        steady_mean,
        place,
        gather,
        raise,
        air,
        reflect,
        clamp,
        #[cfg(feature = "diagnostics")]
        measure,
        cells: made(CELL_BYTES)?,
        points: made(POINT_BYTES)?,
    })
}

fn pass() -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let host = host()?;
        make(&host.device, |bytes| host.uav_buffer(bytes))
            .inspect_err(|e| tracing::warn!(error = %e, "no stand-in for the indirect light"))
            .ok()
    })
    .as_ref()
}

fn uav_barrier(list: &ID3D12GraphicsCommandList) {
    let barrier = D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, ..Default::default() };
    // SAFETY: an open list; the barrier names no resource.
    unsafe { list.ResourceBarrier(&[barrier]) };
}

/// Whether the light of a frame has been kept: the estimate has something
/// to begin with.
static KEPT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What the passes read and write, as views in the heap the list has set.
pub(crate) struct Views {
    /// The image the title's program just wrote.
    pub(crate) image: D3D12_GPU_DESCRIPTOR_HANDLE,
    /// The scene's depth, for [`Role::Resolve`] and [`Role::Miss`] (none
    /// for the miss program's clamp, which reads none).
    pub(crate) depth: Option<D3D12_GPU_DESCRIPTOR_HANDLE>,
    /// The size of the image, and how many slices it has.
    pub(crate) size: [u32; 2],
    pub(crate) slices: u32,
    /// The size of the depth (the image's but for [`Role::Miss`]).
    pub(crate) depth_size: [u32; 2],
    /// [`Role::Miss`]: held down to the room's slow mean without depth
    /// ([`LayerMode::Clamp`]).
    pub(crate) clamp: bool,
}

/// For the line every ten seconds: what the stand-in for reflections did.
struct Said {
    /// Dispatches of the miss program it followed, frames they were in,
    /// and those it left as they were: of water, and before a frame's
    /// light was kept (or no tables).
    ran: AtomicU64,
    frames: AtomicU64,
    water: AtomicU64,
    not_ready: AtomicU64,
    last_frame: AtomicU64,
    /// Bit 0 opaque surfaces, 1 alpha, 2 water, 3 others.
    layers: AtomicU64,
}

static SAID_MISS: Said = Said {
    ran: AtomicU64::new(0),
    frames: AtomicU64::new(0),
    water: AtomicU64::new(0),
    not_ready: AtomicU64::new(0),
    last_frame: AtomicU64::new(u64::MAX),
    layers: AtomicU64::new(0),
};

/// Per value of the miss program's first root constant, for the line:
/// dispatches seen, followed by the estimate, by the clamp, painted.
static BY_VALUE: Mutex<Vec<(u32, [u64; 4])>> = Mutex::new(Vec::new());

fn count_value(layer: u32, what: usize) {
    let mut by = BY_VALUE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, n)) = by.iter_mut().find(|(v, _)| *v == layer) {
        n[what] += 1;
    } else if by.len() < 16 {
        // (A few values are expected; the rest are not counted.)
        let mut n = [0; 4];
        n[what] = 1;
        by.push((layer, n));
    }
}

/// For the line: `0: 107 seen, 107 estimate; 2: 106 seen` (and cleared).
fn told_values() -> String {
    let mut by = std::mem::take(&mut *BY_VALUE.lock().unwrap_or_else(|e| e.into_inner()));
    if by.is_empty() {
        return "none".to_owned();
    }
    by.sort_unstable_by_key(|(v, _)| *v);
    by.iter()
        .map(|(v, n)| {
            let parts: Vec<String> = n
                .iter()
                .zip(["seen", "estimate", "clamp", "painted"])
                .filter(|(n, _)| **n > 0)
                .map(|(n, name)| format!("{n} {name}"))
                .collect();
            format!("{v}: {}", parts.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// What came of a dispatch of the miss program, counted for the line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum MissNote {
    /// A dispatch, of this first root constant (all of them, whatever then
    /// comes of it).
    Seen(u32),
    Ran(u32, LayerMode),
    /// Of a value left as the title has it ([`LayerMode::Left`]).
    Water,
    NotReady,
    /// Painted (`VICTORY_AMBIENT_SPECULAR_TINT`).
    Painted(Painted),
    /// A dispatch of the screen probes' miss program held down
    /// (`VICTORY_AMBIENT_PROBE_CLAMP`).
    ProbeCapped,
    /// One left as the title has it: before a frame's light was kept, or no
    /// buffer of rays found.
    ProbeLeft,
}

/// Dispatches painted since the last line: of the screen probes' miss
/// program, of programs that shade hits.
static PAINTED_OTHERS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Dispatches of the screen probes' miss program since the last line: held
/// down, left.
static PROBE_CAPPED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Counts what came of a dispatch of the miss program (or of the screen
/// probes'); every ten seconds an info line says it, so a run shows that the
/// stand-in ran and where.
pub(crate) fn note_miss(note: MissNote) {
    use AtomicOrdering::Relaxed;
    if specular().is_none() && *tint() == Tint::default() && probe_clamp().is_none() {
        return;
    }
    let s = &SAID_MISS;
    match note {
        MissNote::Seen(layer) => count_value(layer, 0),
        MissNote::Ran(layer, mode) => {
            s.ran.fetch_add(1, Relaxed);
            s.layers.fetch_or(1 << layer.min(3), Relaxed);
            count_value(layer, if mode == LayerMode::Clamp { 2 } else { 1 });
            let frame = crate::frame::current();
            if s.last_frame.swap(frame, Relaxed) != frame {
                s.frames.fetch_add(1, Relaxed);
            }
        }
        MissNote::Water => {
            s.water.fetch_add(1, Relaxed);
        }
        MissNote::NotReady => {
            s.not_ready.fetch_add(1, Relaxed);
        }
        MissNote::Painted(Painted::Layer(layer)) => count_value(layer, 3),
        MissNote::Painted(Painted::Probe) => {
            PAINTED_OTHERS[0].fetch_add(1, Relaxed);
        }
        MissNote::Painted(Painted::Hit) => {
            PAINTED_OTHERS[1].fetch_add(1, Relaxed);
        }
        MissNote::ProbeCapped => {
            PROBE_CAPPED[0].fetch_add(1, Relaxed);
        }
        MissNote::ProbeLeft => {
            PROBE_CAPPED[1].fetch_add(1, Relaxed);
        }
    }
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    let Some(since) = *last else {
        *last = Some(now);
        return;
    };
    if now.duration_since(since).as_secs_f32() < 10.0 {
        return;
    }
    *last = Some(now);
    let layers = s.layers.swap(0, Relaxed);
    let named: Vec<&str> = [(1, "0 opaque"), (2, "1 alpha"), (4, "2 (water?)"), (8, "other")]
        .iter()
        .filter(|(bit, _)| layers & bit != 0)
        .map(|(_, name)| *name)
        .collect();
    let Specular { share, sky } = specular().unwrap_or(Specular { share: 0.0, sky: 0.0 });
    let painted = tint();
    let painted = if *painted == Tint::default() {
        String::new()
    } else {
        format!(
            "; painted (VICTORY_AMBIENT_SPECULAR_TINT, the structure builder {}): {:?}{}{}{}",
            if crate::pipeline::builder_runs() { "on: painted texels are rays that missed" } else { "off" },
            painted.layers,
            if painted.sky { " and sky" } else { "" },
            if painted.probe {
                format!(", the probes' misses ({} dispatches)", PAINTED_OTHERS[0].swap(0, Relaxed))
            } else {
                String::new()
            },
            if painted.hit { format!(", hits ({} dispatches)", PAINTED_OTHERS[1].swap(0, Relaxed)) } else { String::new() },
        )
    };
    let probe = match probe_clamp() {
        Some(ProbeClamp { share, sky }) => format!(
            "; the screen probes' misses (CS_ScreenProbe_RayMiss, VICTORY_AMBIENT_PROBE_CLAMP={share},{sky}, \
             VICTORY_AMBIENT_PROBE_TINT={}{}): {} dispatches held down to {share} of the room's slow mean, {} left \
             (before a frame's light was kept, or no buffer of rays found)",
            probe_tint(),
            if crate::pipeline::builder_runs() { ", off: the structure builder runs" } else { "" },
            PROBE_CAPPED[0].swap(0, Relaxed),
            PROBE_CAPPED[1].swap(0, Relaxed),
        ),
        None => String::new(),
    };
    tracing::info!(
        "a stand-in for reflections (VICTORY_AMBIENT_SPECULAR={share},{sky}; by CS_RayMiss's first root constant: {}; \
         VICTORY_AMBIENT_SPECULAR_CLAMP_TINT={}{painted}) \
         in the last {:.0} s: {} frames, {} dispatches of CS_RayMiss followed (surfaces: {}), each by the estimate along \
         the reflected direction or the clamp to the room's mean put in right after it (before CS_ResolveScreenSpace); \
         dispatches by first root constant: {}; {} of values left \
         and {} before a frame's light was kept (or with no image or depth found) left as the title had them{probe}",
        self::layers().told(),
        specular_clamp_tint(),
        now.duration_since(since).as_secs_f32(),
        s.frames.swap(0, Relaxed),
        s.ran.swap(0, Relaxed),
        if named.is_empty() { "none".to_owned() } else { named.join(", ") },
        told_values(),
        s.water.swap(0, Relaxed),
        s.not_ready.swap(0, Relaxed),
    );
}

/// After the title's program of that role, in `list` with the program's view
/// heap set. Replaces the list's compute root signature and pipeline; false
/// if it recorded nothing.
pub(crate) fn after(list: &HostList, role: Role, views: &Views) -> bool {
    use std::sync::atomic::Ordering;
    // (Only painted.)
    if matches!(role, Role::ProbeMiss | Role::Hit) {
        return false;
    }
    let Some(pass) = pass() else {
        return false;
    };
    // The share of the estimate, and the constant (for reflections: the
    // share of the title's sky kept); the keep runs for any stand-in (the
    // clamp of the probes' misses reads its slow mean).
    let (level, constant) = match (role, set(), specular()) {
        (Role::Miss, _, Some(s)) => (s.share, s.sky),
        (Role::Miss, _, None) => return false,
        (Role::Radiance, Set::Off, _) if specular().is_some() || probe_clamp().is_some() => (0.0, 0.0),
        (_, Set::Off, _) => return false,
        (_, Set::Estimate(level), _) => (level_now(level), 0.0f32),
        (_, Set::Constant(level), _) => (0.0, level),
    };
    let estimate = role == Role::Miss || constant == 0.0;
    if role != Role::Radiance && estimate && !KEPT.load(Ordering::Relaxed) {
        if role == Role::Miss {
            note_miss(MissNote::NotReady);
        }
        return false;
    }
    if role == Role::Air && (constant > 0.0 || air() == 0.0) {
        return false;
    }
    static SAID: Mutex<u32> = Mutex::new(0);
    {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if *said < 5 {
            *said += 1;
            let Steady { settle, bounce } = steady();
            let Refine { reflect, detail, haze } = refine();
            tracing::info!(
                ?role,
                size = ?views.size,
                level,
                constant,
                clamp = views.clamp,
                indoor = indoor(),
                settle,
                bounce,
                reflect,
                detail,
                haze,
                "a stand-in for the indirect light"
            );
        }
    }
    // (`settle`: the seconds since the last keep, by the clock.)
    let dt = if role == Role::Radiance { since_last_keep() } else { 0.0 };
    #[cfg(feature = "diagnostics")]
    if role == Role::Radiance {
        swings_note_keep();
    }
    list.keep(&pass.cells);
    list.keep(&pass.points);
    let [strength, radius] = shade();
    let floats = [level, constant, strength, radius, 0.1, 0.45];
    let mut words = [0u32; ROOT_WORDS];
    for (to, v) in words.iter_mut().zip(floats) {
        *to = v.to_bits();
    }
    words[6] = views.depth_size[0];
    words[7] = views.depth_size[1];
    words[8] = 0.04f32.to_bits();
    words[9] = most_now().to_bits();
    words[10] = air().to_bits();
    words[11] = if once() { 1.0f32 } else { 0.0 }.to_bits();
    // (Diagnostics: the texels the estimate leaves as sky painted yellow.)
    words[12] = if role == Role::Miss && tint().sky { TINT_LEVEL } else { 0.0 }.to_bits();
    words[13] = specular_clamp_tint().to_bits();
    let k = knobs();
    words[14] = k.robust.to_bits();
    words[15] = k.air_far.to_bits();
    words[16] = k.reflect_most.to_bits();
    words[17] = k.mirror_most.to_bits();
    words[18] = indoor().to_bits();
    let steady = steady();
    let steady_mean = pass.steady_mean.as_ref().filter(|_| steady.settle > 0.0);
    words[19] = if steady_mean.is_some() { steady.settle } else { 0.0 }.to_bits();
    words[20] = dt.to_bits();
    words[21] = steady.bounce.to_bits();
    words[22] = RATE_STOPS.to_bits();
    // (The frame, as 1 or more: the measure's tag.)
    let tag = (crate::frame::current() as u32).max(1);
    words[23] = tag;
    // (Version 4's three.)
    let Refine { reflect, detail, haze } = refine();
    words[24] = reflect.to_bits();
    words[25] = detail.to_bits();
    words[26] = haze.to_bits();
    let l = &list.list;
    // SAFETY: an open list with the heap of the views set; the title's
    // program has just used both views, so their textures are in the states
    // these views need; buffers the list keeps.
    unsafe {
        uav_barrier(l);
        l.SetComputeRootSignature(&pass.root);
        l.SetComputeRoot32BitConstants(0, ROOT_WORDS as u32, words.as_ptr().cast(), 0);
        // (The clamp reads no depth; the table is set to a view of the heap
        // all the same.)
        l.SetComputeRootDescriptorTable(1, views.depth.unwrap_or(views.image));
        l.SetComputeRootDescriptorTable(2, views.image);
        l.SetComputeRootUnorderedAccessView(3, pass.cells.GetGPUVirtualAddress());
        l.SetComputeRootUnorderedAccessView(4, pass.points.GetGPUVirtualAddress());
        let run = |pso: &ID3D12PipelineState, x, y, z| {
            l.SetPipelineState(pso);
            l.Dispatch(x, y, z);
            uav_barrier(l);
        };
        match role {
            Role::Radiance => {
                run(&pass.keep, 8, 9, 1);
                match steady_mean {
                    Some(steady_mean) => run(steady_mean, 1, 1, 1),
                    None => run(&pass.mean, 1, 1, 1),
                }
                KEPT.store(true, Ordering::Relaxed);
            }
            Role::Air => run(&pass.air, views.size[0].div_ceil(8), views.size[1].div_ceil(8), views.slices.div_ceil(2)),
            Role::Resolve => {
                if constant == 0.0 {
                    run(&pass.place, 8, 9, 1);
                    run(&pass.gather, 20, 45, 1);
                }
                run(&pass.raise, views.size[0].div_ceil(8), views.size[1].div_ceil(8), 1);
                #[cfg(feature = "diagnostics")]
                if constant == 0.0
                    && let Some(measure) = &pass.measure
                {
                    run(measure, 1, 1, 1);
                    swings_read_back(list, pass, tag);
                }
            }
            Role::ProbeMiss | Role::Hit => {}
            Role::Miss if views.clamp => {
                run(&pass.clamp, views.size[0].div_ceil(8), views.size[1].div_ceil(8), 1);
            }
            Role::Miss => {
                // The points afresh, from this frame's depth: the diffuse
                // stand-in makes them later in the frame.
                run(&pass.place, 8, 9, 1);
                run(&pass.gather, 20, 45, 1);
                run(&pass.reflect, views.size[0].div_ceil(8), views.size[1].div_ceil(8), 1);
            }
        }
    }
    true
}

/// How a series' change from one frame to the next is told: as stops (the
/// log2 of the ratio: lights) or as a difference (the title's exposure
/// metering, whose values may be logarithms or below 0).
#[cfg(feature = "diagnostics")]
#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    Stops,
    Difference,
}

/// A change of a series between two measured frames.
#[cfg(feature = "diagnostics")]
#[derive(Clone, Copy, PartialEq, Debug)]
struct Jump {
    frame: u64,
    from: f32,
    to: f32,
}

/// The least light a series in stops is told at (below it, black).
#[cfg(feature = "diagnostics")]
const BLACK: f32 = 1e-5;

/// One series of the swings' line: the largest change from one measured
/// frame to the next, and the lowest and highest value, since the last line.
#[cfg(feature = "diagnostics")]
#[derive(Clone, Copy, PartialEq, Debug)]
struct Swing {
    by: By,
    last: Option<f32>,
    largest: Option<Jump>,
    low: f32,
    high: f32,
    count: u32,
}

#[cfg(feature = "diagnostics")]
impl Swing {
    const fn new(by: By) -> Self {
        Swing { by, last: None, largest: None, low: f32::INFINITY, high: f32::NEG_INFINITY, count: 0 }
    }

    /// The size of a change (stops or difference), signed.
    fn change(&self, from: f32, to: f32) -> f32 {
        match self.by {
            By::Stops => (to.max(BLACK) / from.max(BLACK)).log2(),
            By::Difference => to - from,
        }
    }

    /// The value of the series at a measured frame (not finite: passed over,
    /// and the next change is from the last finite value).
    fn push(&mut self, frame: u64, v: f32) -> Option<f32> {
        if !v.is_finite() {
            return None;
        }
        self.count += 1;
        self.low = self.low.min(v);
        self.high = self.high.max(v);
        let change = match self.last {
            Some(from) => {
                let c = self.change(from, v);
                if self.largest.is_none_or(|j| c.abs() > self.change(j.from, j.to).abs()) {
                    self.largest = Some(Jump { frame, from, to: v });
                }
                Some(c)
            }
            None => None,
        };
        self.last = Some(v);
        change
    }

    /// The spread since the last line (stops: of the highest over the
    /// lowest; else the difference), and a new window that keeps the last
    /// value, so the first change of the next window is counted.
    fn take(&mut self) -> (Option<Jump>, Option<f32>, u32) {
        let spread = (self.count > 0).then(|| self.change(self.low, self.high));
        let told = (self.largest, spread, self.count);
        *self = Swing { last: self.last, ..Swing::new(self.by) };
        told
    }

    /// `+0.62 stops at frame 1234 (0.031 -> 0.048), 1.40 over the window`.
    fn told(&mut self) -> String {
        let unit = if self.by == By::Stops { " stops" } else { "" };
        match self.take() {
            (_, _, 0) => "not measured".to_owned(),
            (Some(j), Some(spread), _) => format!(
                "{:+.2}{unit} at frame {} ({:.4} -> {:.4}), {spread:.2}{unit} over the window",
                self.change(j.from, j.to),
                j.frame,
                j.from,
                j.to
            ),
            (_, spread, _) => format!("one value, {:.2}{unit} over the window", spread.unwrap_or(0.0)),
        }
    }
}

/// `VICTORY_LIGHT_FALLBACK_SWINGS` (diagnostics builds): unset, `1` or
/// empty: on, a line every 5 s of how much the stand-in's light and the
/// title's exposure metering changed from frame to frame; a file name: also
/// a row per measured frame into that file (comma-separated); `0`: off, no
/// measure. Measures whatever version runs (1, 2 or 3), so they can be told
/// apart by the same numbers.
#[cfg(feature = "diagnostics")]
fn swings_set() -> &'static (bool, Option<String>) {
    static SET: OnceLock<(bool, Option<String>)> = OnceLock::new();
    SET.get_or_init(|| match std::env::var("VICTORY_LIGHT_FALLBACK_SWINGS") {
        Err(_) => (true, None),
        Ok(v) if v.trim() == "0" => (false, None),
        Ok(v) if v.trim().is_empty() || v.trim() == "1" => (true, None),
        Ok(file) => (true, Some(file.trim().to_owned())),
    })
}

#[cfg(feature = "diagnostics")]
fn swings_on() -> bool {
    swings_set().0
}

/// The series of the stand-in, in the order of its measure: the diffuse
/// light it wrote, its estimate at the points, the light seen on screen,
/// the room's slow mean (settled with version 3), the level ratio and the
/// bounce's least light (version 3).
#[cfg(feature = "diagnostics")]
const OURS: [&str; 6] = ["light written", "estimate", "screen's light", "room's slow mean", "level ratio", "bounce"];

/// The title's exposure metering, read back every frame: a 1x1 and a 5x1
/// RGBA32F target (`crate::list::read_back`), 4 + 20 values.
#[cfg(feature = "diagnostics")]
const METERING: usize = 24;

#[cfg(feature = "diagnostics")]
struct Swings {
    ours: [Swing; 6],
    metering: [Swing; METERING],
    /// The metering's values by the frame they landed in (the last 128), for
    /// the rows of the file.
    metered: std::collections::VecDeque<(u64, [f32; METERING])>,
    /// The metering as last landed (each target keeps its last values).
    metering_now: [f32; METERING],
    measured: u64,
    not_ready: u64,
    keeps: u64,
    frames_kept: u64,
    last_keep_frame: u64,
    last_tag: u32,
    since: Option<std::time::Instant>,
    file: Option<std::io::BufWriter<std::fs::File>>,
    file_tried: bool,
}

#[cfg(feature = "diagnostics")]
static SWINGS: Mutex<Option<Swings>> = Mutex::new(None);

#[cfg(feature = "diagnostics")]
fn with_swings<R>(f: impl FnOnce(&mut Swings) -> R) -> R {
    let mut s = SWINGS.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(|| Swings {
        ours: [
            Swing::new(By::Stops),
            Swing::new(By::Stops),
            Swing::new(By::Stops),
            Swing::new(By::Stops),
            Swing::new(By::Stops),
            Swing::new(By::Stops),
        ],
        metering: [Swing::new(By::Difference); METERING],
        metered: std::collections::VecDeque::new(),
        metering_now: [f32::NAN; METERING],
        measured: 0,
        not_ready: 0,
        keeps: 0,
        frames_kept: 0,
        last_keep_frame: u64::MAX,
        last_tag: 0,
        since: None,
        file: None,
        file_tried: false,
    }))
}

/// A keep of the light seen (`CS_CacheScreenSpaceRadiance` followed), for
/// the line: how many a frame.
#[cfg(feature = "diagnostics")]
fn swings_note_keep() {
    if !swings_on() {
        return;
    }
    let frame = crate::frame::current();
    with_swings(|s| {
        s.keeps += 1;
        if s.last_keep_frame != frame {
            s.last_keep_frame = frame;
            s.frames_kept += 1;
        }
    });
}

/// The title's exposure metering as a read back hands it over (one row of
/// 16 or 80 bytes: its 1x1 and 5x1 RGBA32F targets), in the frame it lands.
#[cfg(feature = "diagnostics")]
pub(crate) fn note_metering(values: &[f32]) {
    if !swings_on() || fallback() == 0 {
        return;
    }
    let at = match values.len() {
        4 => 0,
        20 => 4,
        _ => return,
    };
    let frame = crate::frame::current();
    with_swings(|s| {
        for (i, &v) in values.iter().enumerate() {
            s.metering[at + i].push(frame, v);
            s.metering_now[at + i] = v;
        }
        let now = s.metering_now;
        match s.metered.back_mut() {
            Some((f, row)) if *f == frame => *row = now,
            _ => {
                s.metered.push_back((frame, now));
                if s.metered.len() > 128 {
                    s.metered.pop_front();
                }
            }
        }
    });
}

/// Read-back buffers of the measure, by turn: one is read when its turn
/// comes again (16 measures later, long after its list ran) and copied into
/// anew.
#[cfg(feature = "diagnostics")]
struct Ring {
    slots: Vec<(ID3D12Resource, u32)>,
    next: usize,
}
// SAFETY: D3D12 objects are free-threaded.
#[cfg(feature = "diagnostics")]
unsafe impl Send for Ring {}

#[cfg(feature = "diagnostics")]
const RING_SLOTS: usize = 16;
#[cfg(feature = "diagnostics")]
const MEASURE_BYTES: u64 = 2 * 16;

/// After `measure` (diagnostics): the measure of `RING_SLOTS` resolves ago
/// read and counted, and this one's copied into its read-back buffer.
#[cfg(feature = "diagnostics")]
fn swings_read_back(list: &HostList, pass: &Pass, tag: u32) {
    static RING: Mutex<Option<Ring>> = Mutex::new(None);
    let mut ring = RING.lock().unwrap_or_else(|e| e.into_inner());
    if ring.is_none() {
        let Some(host) = host() else {
            return;
        };
        let slots: Option<Vec<_>> = (0..RING_SLOTS).map(|_| host.read_back_buffer(MEASURE_BYTES).map(|b| (b, 0))).collect();
        let Some(slots) = slots else {
            return;
        };
        *ring = Some(Ring { slots, next: 0 });
    }
    let Some(ring) = ring.as_mut() else {
        return;
    };
    let at = ring.next % RING_SLOTS;
    ring.next += 1;
    let held = ring.slots[at].1;
    let buffer = &ring.slots[at].0;
    if held != 0 {
        let mut values = [0f32; 8];
        let mut data = std::ptr::null_mut();
        let range = D3D12_RANGE { Begin: 0, End: MEASURE_BYTES as usize };
        // SAFETY: a read-back buffer of ours of MEASURE_BYTES; read while no
        // list of this frame writes it (its copy was 16 measures ago; a copy
        // not yet run leaves the old tag, which is checked).
        unsafe {
            if buffer.Map(0, Some(&range), Some(&mut data)).is_ok() && !data.is_null() {
                std::ptr::copy_nonoverlapping(data.cast::<f32>().cast_const(), values.as_mut_ptr(), 8);
                buffer.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
            }
        }
        if values[3].to_bits() == held && values[7].to_bits() == held {
            swings_count(held, [values[0], values[1], values[2], values[4], values[5], values[6]]);
        } else {
            with_swings(|s| s.not_ready += 1);
        }
    }
    let l = &list.list;
    let source = STATE + 3;
    // SAFETY: an open list; the cells' buffer (ours, the list keeps it) was
    // last used as unordered access by `measure` just before, and goes back
    // to it; the read-back buffer is ours, in the copy's state, and kept.
    unsafe {
        l.ResourceBarrier(&[crate::host::transition(
            &pass.cells,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
        )]);
        l.CopyBufferRegion(buffer, 0, &pass.cells, source * 16, MEASURE_BYTES);
        l.ResourceBarrier(&[crate::host::transition(
            &pass.cells,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        )]);
    }
    list.keep(buffer);
    ring.slots[at].1 = tag;
}

/// A measured frame's values ([`OURS`]): counted, written as a row if a file
/// is named, and every 5 s the line.
#[cfg(feature = "diagnostics")]
fn swings_count(frame: u32, ours: [f32; 6]) {
    use std::io::Write;
    with_swings(|s| {
        if frame == s.last_tag {
            return;
        }
        s.last_tag = frame;
        let frame = u64::from(frame);
        s.measured += 1;
        let mut changes = [f32::NAN; 6];
        for (i, &v) in ours.iter().enumerate() {
            if let Some(c) = s.ours[i].push(frame, v) {
                changes[i] = c;
            }
        }
        if let Some(name) = swings_set().1.as_deref() {
            if s.file.is_none() && !s.file_tried {
                s.file_tried = true;
                match std::fs::File::create(name) {
                    Ok(f) => {
                        let mut w = std::io::BufWriter::new(f);
                        let _ = write!(
                            w,
                            "frame,light_written,estimate,screen_light,room_slow_mean,level_ratio,bounce,\
                             light_written_change_stops,estimate_change_stops,screen_light_change_stops,room_slow_mean_change_stops"
                        );
                        for i in 0..4 {
                            let _ = write!(w, ",metering_1x1_{i}");
                        }
                        for i in 0..20 {
                            let _ = write!(w, ",metering_5x1_{i}");
                        }
                        let _ = writeln!(w);
                        s.file = Some(w);
                    }
                    Err(e) => tracing::warn!(error = %e, file = name, "VICTORY_LIGHT_FALLBACK_SWINGS: no file for the rows"),
                }
            }
            let metered = s.metered.iter().rev().find(|(f, _)| *f <= frame).map(|(_, m)| *m);
            if let Some(w) = s.file.as_mut() {
                let mut row = format!("{frame}");
                for v in ours.iter().chain(&changes[..4]) {
                    row.push_str(&format!(",{v:.6}"));
                }
                for v in metered.unwrap_or([f32::NAN; METERING]) {
                    if v.is_finite() {
                        row.push_str(&format!(",{v:.6}"));
                    } else {
                        row.push(',');
                    }
                }
                let _ = writeln!(w, "{}", row.replace("NaN", ""));
            }
        }
        let now = std::time::Instant::now();
        let Some(since) = s.since else {
            s.since = Some(now);
            return;
        };
        let seconds = now.duration_since(since).as_secs_f32();
        if seconds < 5.0 {
            return;
        }
        s.since = Some(now);
        if let Some(w) = s.file.as_mut() {
            let _ = w.flush();
        }
        let Steady { settle, bounce } = steady();
        let Refine { reflect, detail, haze } = refine();
        let ours: Vec<String> = OURS.iter().zip(s.ours.iter_mut()).map(|(name, w)| format!("{name} {}", w.told())).collect();
        // The metering: the 1x1's four values each, and of the 5x1 the one
        // that changed most.
        let mut metering: Vec<String> = (0..4).map(|i| format!("1x1[{i}] {}", s.metering[i].told())).collect();
        let most = (4..METERING)
            .filter_map(|i| s.metering[i].largest.map(|j| (i, (j.to - j.from).abs())))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        metering.push(match most {
            Some(i) => format!("5x1[{}] {}", i - 4, s.metering[i].told()),
            None => "5x1 not measured".to_owned(),
        });
        for m in &mut s.metering[4..] {
            m.take();
        }
        let keeps_a_frame = if s.frames_kept > 0 { s.keeps as f32 / s.frames_kept as f32 } else { 0.0 };
        tracing::info!(
            "fallback lighting swings (VICTORY_LIGHT_FALLBACK={}, settle {settle} s, bounce {bounce}, reflect {reflect}, \
             detail {detail}, haze {haze}) in the last {seconds:.1} s: \
             {} frames measured, {} measures not back yet; light seen kept {} times in {} frames ({keeps_a_frame:.2} a frame); \
             largest change from one measured frame to the next, and spread: {}; the title's exposure metering (read back, \
             as differences): {}",
            fallback(),
            s.measured,
            s.not_ready,
            s.keeps,
            s.frames_kept,
            ours.join("; "),
            metering.join("; "),
        );
        s.measured = 0;
        s.not_ready = 0;
        s.keeps = 0;
        s.frames_kept = 0;
    });
}

/// The paint of `VICTORY_AMBIENT_SPECULAR_TINT` (diagnostics): before a
/// dispatch of the miss program of a listed value its rays' image is kept
/// (each texel's three channels as halves), and after it every texel that
/// differs is painted the value's colour, so one picture shows the surfaces
/// each value's rays are of, though the three may share an image. The same
/// for a program that shades hits (`hit`). The screen probes' miss program
/// writes a buffer by ray: its dwords are kept, and those that differ after
/// it are given the colour as R9G9B9E5 (`keep_dwords`, `paint_dwords`).
const TINT_SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=4, b0), DescriptorTable(UAV(u0)), UAV(u1)"
#ifdef DWORDS
// The first dword of the view, how many, the colour, threads in a row of
// groups.
cbuffer Set : register(b0) { uint first; uint count; uint colour; uint row; };
RWByteAddressBuffer target : register(u0);
RWByteAddressBuffer before : register(u1);
[RootSignature(RS)]
[numthreads(256, 1, 1)]
void keep_dwords(uint3 at : SV_DispatchThreadID) {
    uint i = at.y * row + at.x;
    if (i >= count) return;
    before.Store(i * 4, target.Load((first + i) * 4));
}
[RootSignature(RS)]
[numthreads(256, 1, 1)]
void paint_dwords(uint3 at : SV_DispatchThreadID) {
    uint i = at.y * row + at.x;
    if (i >= count) return;
    if (target.Load((first + i) * 4) != before.Load(i * 4)) target.Store((first + i) * 4, colour);
}
#else
cbuffer Set : register(b0) { float3 colour; uint unused; };
RWTexture2D<float3> image : register(u0);
RWByteAddressBuffer before : register(u1);
uint2 packed(float3 c) {
    uint3 h = f32tof16(c);
    return uint2(h.r | (h.g << 16), h.b);
}
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void keep_before(uint3 at : SV_DispatchThreadID) {
    uint w, h;
    image.GetDimensions(w, h);
    if (at.x >= w || at.y >= h) return;
    before.Store2((at.y * w + at.x) * 8, packed(image[at.xy]));
}
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void paint(uint3 at : SV_DispatchThreadID) {
    uint w, h;
    image.GetDimensions(w, h);
    if (at.x >= w || at.y >= h) return;
    if (any(packed(image[at.xy]) != before.Load2((at.y * w + at.x) * 8))) image[at.xy] = colour;
}
#endif
"#;

/// `VICTORY_AMBIENT_PROBE_CLAMP`: before a dispatch of the screen probes'
/// miss program every dword of its rays' light view is kept and marked
/// (`mark`); after it, a dword still marked was not written by it and is put
/// back, and one it wrote is held down to `share` of the room's slow mean
/// (`hold`), as `reflect_alpha` holds the reflections: by luminance, all
/// three channels by the same factor (the hue kept), never brighter (the
/// factor at most 1, and a packing that came out brighter is not written),
/// at least `sky` of the ray's own light kept. The mark (mantissas 0,
/// exponent 31) is no value the program packs: at that exponent its largest
/// channel has a mantissa of 256 or more, and black has a small exponent.
const PROBE_SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=7, b0), DescriptorTable(UAV(u0)), UAV(u1), UAV(u2)"
// The first dword of the view, how many, threads in a row of groups, the
// share, the least share of the ray's own light kept, the byte of the slow
// mean in the cells, how far the held light's colour goes toward the room's
// (VICTORY_AMBIENT_PROBE_TINT, 0 to 1).
cbuffer Set : register(b0) { uint first; uint count; uint row; float share; float sky; uint mean_at; float tint; };
RWByteAddressBuffer target : register(u0);
RWByteAddressBuffer before : register(u1);
RWByteAddressBuffer cells : register(u2);
static const uint MARK = 0xF8000000u;
static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);
float3 unpack(uint v) {
    return float3(v & 511, (v >> 9) & 511, (v >> 18) & 511) * exp2(float(v >> 27) - 24.0);
}
uint pack(float3 c) {
    c = clamp(c, 0.0, 65408.0);
    float top = max(c.r, max(c.g, c.b));
    int e = clamp(int(floor(log2(max(top, 1e-9)))) + 16, 0, 31);
    float scale = exp2(float(24 - e));
    if (top * scale >= 511.5) { e = min(e + 1, 31); scale = exp2(float(24 - e)); }
    uint3 m = min(uint3(c * scale + 0.5), 511u);
    return m.r | (m.g << 9) | (m.b << 18) | (uint(e) << 27);
}
[RootSignature(RS)]
[numthreads(256, 1, 1)]
void mark(uint3 at : SV_DispatchThreadID) {
    uint i = at.y * row + at.x;
    if (i >= count) return;
    uint to = (first + i) * 4;
    before.Store(i * 4, target.Load(to));
    target.Store(to, MARK);
}
[RootSignature(RS)]
[numthreads(256, 1, 1)]
void hold(uint3 at : SV_DispatchThreadID) {
    uint i = at.y * row + at.x;
    if (i >= count) return;
    uint to = (first + i) * 4;
    uint v = target.Load(to);
    if (v == MARK) {
        target.Store(to, before.Load(i * 4));
        return;
    }
    float3 room = max(asfloat(cells.Load3(mean_at)), 0.0);
    room = any((asuint(room) & 0x7f800000u) == 0x7f800000u) ? 0.0 : room;
    float cap = max(dot(room, LUMA) * share, 1e-5);
    float3 c = unpack(v);
    float has = dot(c, LUMA);
    if (has <= cap) return;
    float f = max(cap / has, sky);
    if (f >= 1.0) return;
    float3 down = c * f;
    // Toward the room's colour at the same luminance: the sky's blue held
    // down is still blue on floors and ceilings.
    down = lerp(down, room * (dot(down, LUMA) / max(dot(room, LUMA), 1e-6)), saturate(tint));
    uint held = pack(down);
    if (dot(unpack(held), LUMA) < has) target.Store(to, held);
}
"#;

/// Views of the painted images and buffers: a slot comes round after this
/// many painted dispatches (with `hit`, a hundred or so a frame: some 40
/// frames, past any list still to run).
const TINT_VIEWS: u32 = 4096;
/// The most of a buffer painted (64 MiB: 2^24 dwords; rows of at most
/// 65,535 groups of 256 threads, as many rows as needed).
const TINT_DWORDS: u64 = 1 << 24;
/// Threads in a row of groups of the buffer's passes.
const TINT_ROW: u32 = 65_535 * 256;

struct TintPass {
    root: ID3D12RootSignature,
    keep: ID3D12PipelineState,
    paint: ID3D12PipelineState,
    keep_dwords: ID3D12PipelineState,
    paint_dwords: ID3D12PipelineState,
    /// The clamp of the probes' misses (`PROBE_SOURCE`, its own root
    /// signature; the same heap of views).
    hold_root: ID3D12RootSignature,
    mark: ID3D12PipelineState,
    hold: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    step: u32,
    next: std::sync::atomic::AtomicU32,
    /// The image as it was, and its size in bytes (made larger as needed);
    /// the same for the probes' buffer.
    before: Mutex<Option<(u64, ID3D12Resource)>>,
    before_dwords: Mutex<Option<(u64, ID3D12Resource)>>,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for TintPass {}
// SAFETY: as above.
unsafe impl Sync for TintPass {}

fn make_tint(device: &ID3D12Device) -> windows::core::Result<TintPass> {
    // A pipeline of `source`, with the root signature in `root` (made from
    // the first shader of that text).
    let pipeline = |root: &mut Option<ID3D12RootSignature>,
                    source: &str,
                    entry|
     -> windows::core::Result<ID3D12PipelineState> {
        let code = crate::host::compile(source, entry, s!("cs_5_1"))?;
        // SAFETY: the root signature is inside the shader (the same text for
        // every shader of a source); plain creations.
        unsafe {
            if root.is_none() {
                *root = Some(device.CreateRootSignature(0, &code)?);
            }
            let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&*root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            };
            device.CreateComputePipelineState(&desc)
        }
    };
    let mut root: Option<ID3D12RootSignature> = None;
    let dwords = format!("#define DWORDS 1\n{TINT_SOURCE}");
    let keep = pipeline(&mut root, TINT_SOURCE, s!("keep_before"))?;
    let paint = pipeline(&mut root, TINT_SOURCE, s!("paint"))?;
    let keep_dwords = pipeline(&mut root, &dwords, s!("keep_dwords"))?;
    let paint_dwords = pipeline(&mut root, &dwords, s!("paint_dwords"))?;
    let mut hold_root: Option<ID3D12RootSignature> = None;
    let mark = pipeline(&mut hold_root, PROBE_SOURCE, s!("mark"))?;
    let hold = pipeline(&mut hold_root, PROBE_SOURCE, s!("hold"))?;
    let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
    // SAFETY: plain creations and a plain query.
    let (views, step) = unsafe {
        let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: kind,
            NumDescriptors: TINT_VIEWS,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        })?;
        (views, device.GetDescriptorHandleIncrementSize(kind))
    };
    Ok(TintPass {
        root: root.ok_or_else(windows::core::Error::empty)?,
        keep,
        paint,
        keep_dwords,
        paint_dwords,
        hold_root: hold_root.ok_or_else(windows::core::Error::empty)?,
        mark,
        hold,
        views,
        step,
        next: std::sync::atomic::AtomicU32::new(0),
        before: Mutex::new(None),
        before_dwords: Mutex::new(None),
    })
}

fn tint_pass() -> Option<&'static TintPass> {
    static PASS: OnceLock<Option<TintPass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let host = host()?;
        make_tint(&host.device)
            .inspect_err(|e| tracing::warn!(error = %e, "no paint of the reflections, nor clamp of the probes' misses"))
            .ok()
    })
    .as_ref()
}

/// What is painted: an image (its groups of 8x8), or dwords of a buffer
/// (the first in the view, how many).
enum Target {
    Image { groups: [u32; 2] },
    Dwords { first: u32, count: u32 },
}

/// A dispatch being painted: kept before it, painted after
/// ([`tint_before`], [`tint_buffer_before`], [`tint_after`]).
pub(crate) struct Tinting {
    resource: ID3D12Resource,
    before: ID3D12Resource,
    view: D3D12_GPU_DESCRIPTOR_HANDLE,
    target: Target,
    colour: [f32; 3],
    what: Painted,
    /// Held down instead of painted (`VICTORY_AMBIENT_PROBE_CLAMP`).
    hold: Option<Hold>,
}

/// What the clamp of the probes' misses reads: the stand-in's cells (the
/// slow mean), the share, the least share of a ray's own light kept.
struct Hold {
    cells: ID3D12Resource,
    share: f32,
    sky: f32,
}

impl TintPass {
    fn record(&self, list: &HostList, t: &Tinting, paint: bool) {
        if let (Some(hold), Target::Dwords { first, count }) = (&t.hold, &t.target) {
            self.record_hold(list, t, hold, [*first, *count], paint);
            return;
        }
        let (pso, words, groups) = match t.target {
            Target::Image { groups } => {
                let c = if paint { t.colour } else { [0.0; 3] };
                (if paint { &self.paint } else { &self.keep }, [c[0].to_bits(), c[1].to_bits(), c[2].to_bits(), 0], groups)
            }
            Target::Dwords { first, count } => {
                let groups = count.div_ceil(256);
                (
                    if paint { &self.paint_dwords } else { &self.keep_dwords },
                    [first, count, rgb9e5(t.colour), TINT_ROW],
                    [groups.min(65_535), groups.div_ceil(65_535)],
                )
            }
        };
        list.keep(&t.resource);
        list.keep(&t.before);
        list.keep(&self.views);
        let l = &list.list;
        uav_barrier(l);
        // SAFETY: an open list; our heap and a view of it made for a live
        // resource the list keeps, in the state the title's dispatch of it
        // needs (unordered access); a buffer the list keeps.
        unsafe {
            l.SetDescriptorHeaps(&[Some(self.views.clone())]);
            l.SetComputeRootSignature(&self.root);
            l.SetComputeRoot32BitConstants(0, 4, words.as_ptr().cast(), 0);
            l.SetComputeRootDescriptorTable(1, t.view);
            l.SetComputeRootUnorderedAccessView(2, t.before.GetGPUVirtualAddress());
            l.SetPipelineState(pso);
            l.Dispatch(groups[0], groups[1], 1);
        }
        uav_barrier(l);
    }

    /// The clamp of the probes' misses: before the dispatch (`after` false)
    /// the view's dwords kept and marked, after it held down or put back.
    fn record_hold(&self, list: &HostList, t: &Tinting, hold: &Hold, [first, count]: [u32; 2], after: bool) {
        let groups = count.div_ceil(256);
        let words =
            [first, count, TINT_ROW, hold.share.to_bits(), hold.sky.to_bits(), (CELLS * 16) as u32, probe_tint().to_bits()];
        list.keep(&t.resource);
        list.keep(&t.before);
        list.keep(&hold.cells);
        list.keep(&self.views);
        let l = &list.list;
        uav_barrier(l);
        // SAFETY: an open list; our heap and a view of it made for a live
        // buffer the list keeps, in the state the title's dispatch of it needs
        // (unordered access, `bind` made it so); buffers the list keeps, in
        // unordered access as every buffer of the stand-in.
        unsafe {
            l.SetDescriptorHeaps(&[Some(self.views.clone())]);
            l.SetComputeRootSignature(&self.hold_root);
            l.SetComputeRoot32BitConstants(0, 7, words.as_ptr().cast(), 0);
            l.SetComputeRootDescriptorTable(1, t.view);
            l.SetComputeRootUnorderedAccessView(2, t.before.GetGPUVirtualAddress());
            l.SetComputeRootUnorderedAccessView(3, hold.cells.GetGPUVirtualAddress());
            l.SetPipelineState(if after { &self.hold } else { &self.mark });
            l.Dispatch(groups.min(65_535), groups.div_ceil(65_535), 1);
        }
        uav_barrier(l);
    }

    /// A slot of our heap for the next view: its CPU and GPU handles.
    fn slot(&self) -> (D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_GPU_DESCRIPTOR_HANDLE) {
        let slot = self.next.fetch_add(1, AtomicOrdering::Relaxed) % TINT_VIEWS;
        // SAFETY: plain queries of our heap.
        unsafe {
            (
                D3D12_CPU_DESCRIPTOR_HANDLE {
                    ptr: self.views.GetCPUDescriptorHandleForHeapStart().ptr + (slot * self.step) as usize,
                },
                D3D12_GPU_DESCRIPTOR_HANDLE {
                    ptr: self.views.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(slot * self.step),
                },
            )
        }
    }
}

/// A buffer of at least `bytes` for what was there before, kept in `held`.
fn before_buffer(held: &Mutex<Option<(u64, ID3D12Resource)>>, bytes: u64) -> Option<ID3D12Resource> {
    let mut held = held.lock().unwrap_or_else(|e| e.into_inner());
    match held.as_ref() {
        Some((size, buffer)) if *size >= bytes => Some(buffer.clone()),
        _ => {
            let buffer = host()?.uav_buffer(bytes)?;
            *held = Some((bytes, buffer.clone()));
            Some(buffer)
        }
    }
}

/// The colour of a painted dispatch, if it is painted.
fn painted(what: Painted) -> Option<[f32; 3]> {
    match what {
        Painted::Layer(layer) => tint_colour(layer),
        Painted::Probe => tint().probe.then(|| painted_colour(what)),
        Painted::Hit => tint().hit.then(|| painted_colour(what)),
    }
}

/// Before a dispatch of the miss program of a value, or of a program that
/// shades hits, that writes `texture` (its rays' image), if it is painted:
/// the image kept. Sets the list's view heap, compute root signature and
/// pipeline (the caller binds the title's again).
pub(crate) fn tint_before(list: &HostList, texture: &ID3D12Resource, what: Painted) -> Option<Tinting> {
    let colour = painted(what)?;
    let pass = tint_pass()?;
    let host = host()?;
    // SAFETY: a live resource.
    let d = unsafe { texture.GetDesc() };
    // (R11G11B10_FLOAT.)
    if d.Format.0 != 26
        || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || d.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 == 0
    {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(?what, format = d.Format.0, flags = d.Flags.0, "rays' paint: an image that cannot be painted");
        });
        return None;
    }
    if let Painted::Layer(_) = what {
        MISS_IMAGE.store(windows::core::Interface::as_raw(texture) as usize, AtomicOrdering::Relaxed);
    }
    let before = before_buffer(&pass.before, d.Width * u64::from(d.Height) * 8)?;
    let view = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: d.Format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
    };
    let (cpu, gpu) = pass.slot();
    // SAFETY: a slot of our heap; a live texture that allows unordered access.
    unsafe { host.device.CreateUnorderedAccessView(texture, None::<&ID3D12Resource>, Some(&view), cpu) };
    let t = Tinting {
        resource: texture.clone(),
        before,
        view: gpu,
        target: Target::Image { groups: [(d.Width as u32).div_ceil(8), d.Height.div_ceil(8)] },
        colour,
        what,
        hold: None,
    };
    pass.record(list, &t, false);
    Some(t)
}

/// Where a raw view of a buffer for `len` bytes from byte `offset` starts
/// (on 16 bytes, as a raw view must): the view's first element, the first
/// dword to paint in it, how many dwords. None for none or too many, or
/// bytes that are not whole dwords.
pub(crate) fn dword_window(offset: u64, len: u64) -> Option<(u64, u32, u32)> {
    if len == 0 || offset % 4 != 0 || len % 4 != 0 || len / 4 > TINT_DWORDS {
        return None;
    }
    let start = offset / 16 * 16;
    Some((start / 4, ((offset - start) / 4) as u32, (len / 4) as u32))
}

/// Before a dispatch of the screen probes' miss program, with `probe`
/// painted, after the title's binding (the buffer is then in the state the
/// dispatch needs): the `len` bytes from byte `offset` of `buffer` (the host
/// copy its rays' light view is of) kept. Sets the list's view heap, compute
/// root signature and pipeline (the caller binds the title's again).
pub(crate) fn tint_buffer_before(list: &HostList, buffer: &ID3D12Resource, offset: u64, len: u64) -> Option<Tinting> {
    let colour = painted(Painted::Probe)?;
    buffer_before(list, buffer, offset, len, colour, None)
}

/// The same for a program that shades hits and writes no image the paint
/// knows, but a buffer view of the screen probes' rays' light (with `hit`):
/// the dwords it changes painted blue as R9G9B9E5, beside the misses' cyan.
pub(crate) fn tint_hit_buffer_before(list: &HostList, buffer: &ID3D12Resource, offset: u64, len: u64) -> Option<Tinting> {
    let colour = painted(Painted::Hit)?;
    let mut t = buffer_before(list, buffer, offset, len, colour, None)?;
    t.what = Painted::Hit;
    Some(t)
}

/// The title memory of the screen probes' rays' light (address, bytes), as
/// the last dispatch of their miss program had it (`probe`, `hit`).
static PROBE_LIGHT_AT: Mutex<Option<(u64, u64)>> = Mutex::new(None);

pub(crate) fn note_probe_light(address: u64, len: u64) {
    *PROBE_LIGHT_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some((address, len));
}

pub(crate) fn probe_light_at() -> Option<(u64, u64)> {
    *PROBE_LIGHT_AT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The image the miss program's paint last kept (its rays' image), by its
/// host resource, to tell whether a program that shades hits writes the same.
static MISS_IMAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn miss_image() -> usize {
    MISS_IMAGE.load(AtomicOrdering::Relaxed)
}

/// Before a dispatch of the screen probes' miss program, with
/// `VICTORY_AMBIENT_PROBE_CLAMP` set and the title's rays finding nothing,
/// after the title's binding: the `len` bytes from byte `offset` of `buffer`
/// (the host copy its rays' light view is of) kept and marked, to be held
/// down after it ([`tint_after`]). None (counted as left) before a frame's
/// light was kept: the slow mean is not there yet. Sets the list's view
/// heap, compute root signature and pipeline (the caller binds the title's
/// again).
pub(crate) fn probe_clamp_before(list: &HostList, buffer: &ID3D12Resource, offset: u64, len: u64) -> Option<Tinting> {
    let ProbeClamp { share, sky } = probe_clamp()?;
    let share = if crate::ambient::hybrid() { crate::live::FB_PROBE.get().max(0.05) } else { share };
    let held = KEPT
        .load(AtomicOrdering::Relaxed)
        .then(pass)
        .flatten()
        .and_then(|pass| buffer_before(list, buffer, offset, len, [0.0; 3], Some(Hold { cells: pass.cells.clone(), share, sky })));
    if held.is_none() {
        note_miss(MissNote::ProbeLeft);
    }
    held
}

/// [`tint_buffer_before`] and [`probe_clamp_before`]: a raw view of the
/// buffer's dwords in our heap, and what is there kept (and marked, to be
/// held down).
fn buffer_before(
    list: &HostList,
    buffer: &ID3D12Resource,
    offset: u64,
    len: u64,
    colour: [f32; 3],
    hold: Option<Hold>,
) -> Option<Tinting> {
    let pass = tint_pass()?;
    let host = host()?;
    // SAFETY: a live resource.
    let d = unsafe { buffer.GetDesc() };
    let window = dword_window(offset, len).filter(|_| {
        d.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER
            && d.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 != 0
            && offset + len <= d.Width
    });
    let Some((element, first, count)) = window else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(offset, len, width = d.Width, flags = d.Flags.0, "probes' paint: a buffer that cannot be painted");
        });
        return None;
    };
    let before = before_buffer(&pass.before_dwords, u64::from(count) * 4)?;
    let view = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_UAV {
                FirstElement: element,
                NumElements: first + count,
                StructureByteStride: 0,
                CounterOffsetInBytes: 0,
                Flags: D3D12_BUFFER_UAV_FLAG_RAW,
            },
        },
    };
    let (cpu, gpu) = pass.slot();
    // SAFETY: a slot of our heap; a live buffer that allows unordered access
    // and covers the range.
    unsafe { host.device.CreateUnorderedAccessView(buffer, None::<&ID3D12Resource>, Some(&view), cpu) };
    let t = Tinting {
        resource: buffer.clone(),
        before,
        view: gpu,
        target: Target::Dwords { first, count },
        colour,
        what: Painted::Probe,
        hold,
    };
    pass.record(list, &t, false);
    Some(t)
}

/// After the dispatch [`tint_before`], [`tint_buffer_before`] or
/// [`probe_clamp_before`] kept the image or buffer for: what it changed
/// painted, or held down. Sets the list's view heap, compute root signature
/// and pipeline.
pub(crate) fn tint_after(list: &HostList, t: &Tinting) {
    let Some(pass) = tint_pass() else {
        return;
    };
    pass.record(list, t, true);
    note_miss(if t.hold.is_some() { MissNote::ProbeCapped } else { MissNote::Painted(t.what) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_versions() {
        assert_eq!(parse_fallback(""), 0);
        assert_eq!(parse_fallback("0"), 0);
        assert_eq!(parse_fallback("x"), 0);
        assert_eq!(parse_fallback(" 1 "), 1);
        assert_eq!(parse_fallback(&(FALLBACK_VERSIONS + 1).to_string()), 0);
        // Off: no switch gets a value.
        for name in ["VICTORY_AMBIENT", "VICTORY_AMBIENT_SPECULAR", "VICTORY_AMBIENT_PROBE_CLAMP"] {
            assert_eq!(preset(0, name), None);
        }
        // Version 1: the tested parts, each as its own parser reads it.
        assert_eq!(preset(1, "VICTORY_AMBIENT").map(parse), Some(Set::Estimate(0.8)));
        assert_eq!(preset(1, "VICTORY_AMBIENT_SPECULAR").and_then(parse_specular), Some(Specular { share: 1.0, sky: 0.0 }));
        let layers = parse_layers(preset(1, "VICTORY_AMBIENT_SPECULAR_LAYERS"), preset(1, "VICTORY_AMBIENT_SPECULAR_CLAMP"), None);
        assert_eq!([layers.mode(0), layers.mode(1), layers.mode(2)], [LayerMode::Clamp, LayerMode::Clamp, LayerMode::Left]);
        assert_eq!(preset(1, "VICTORY_AMBIENT_PROBE_CLAMP").and_then(parse_probe_clamp), Some(ProbeClamp { share: 1.0, sky: 0.0 }));
        assert_eq!(preset(1, "VICTORY_AMBIENT_PROBE_TINT").map(parse_share), Some(0.75));
        assert_eq!(preset(1, "VICTORY_AMBIENT_SHADE"), None);
        // Unset, the knobs are as the passes were before them.
        let before = Knobs { robust: 0.0, most: 4.0, air_far: 1.0, reflect_most: 3.0, mirror_most: 0.0 };
        assert_eq!(parse_knobs(|name| preset(0, name).map(str::to_owned)), before);
        assert_eq!(parse_knobs(|name| preset(1, name).map(str::to_owned)), before);
        // 2: calm.
        let calm = parse_knobs(|name| preset(2, name).map(str::to_owned));
        assert_eq!(calm, Knobs { robust: 4.0, most: 2.0, air_far: 0.5, ..before });
        assert_eq!(preset(2, "VICTORY_AMBIENT_PROBE_TINT").map(parse_share), Some(1.0));
        assert_eq!(preset(2, "VICTORY_AMBIENT").map(parse), Some(Set::Estimate(0.8)));
        assert_eq!(preset(1, "VICTORY_AMBIENT_DEPTH_PLANE"), None);
        // 3: version 1 and its own two, none of version 2's.
        assert_eq!(parse_knobs(|name| preset(3, name).map(str::to_owned)), before);
        for name in [
            "VICTORY_AMBIENT",
            "VICTORY_AMBIENT_AIR",
            "VICTORY_AMBIENT_SPECULAR",
            "VICTORY_AMBIENT_SPECULAR_LAYERS",
            "VICTORY_AMBIENT_SPECULAR_CLAMP",
            "VICTORY_AMBIENT_SPECULAR_CLAMP_TINT",
            "VICTORY_AMBIENT_PROBE_CLAMP",
            "VICTORY_AMBIENT_PROBE_TINT",
            "VICTORY_AMBIENT_DEPTH_PLANE",
            "VICTORY_AMBIENT_ROBUST",
        ] {
            assert_eq!(preset(3, name), preset(1, name), "{name}");
        }
        let at = |v: u8| steady_of(|name| preset(v, name).map(str::to_owned));
        assert_eq!(at(3), Steady { settle: 2.0, bounce: 0.04 });
        for v in 0..=2 {
            assert_eq!(at(v), Steady { settle: 0.0, bounce: 0.0 }, "{v}");
        }
        assert_eq!(parse_fallback("3"), 3);
        // 4: version 3 and its own three, and the held-down reflections and
        // probe rays in the room's colour; nothing else of version 2.
        assert_eq!(parse_fallback("4"), 4);
        assert_eq!(parse_knobs(|name| preset(4, name).map(str::to_owned)), before);
        assert_eq!(at(4), at(3));
        for name in [
            "VICTORY_AMBIENT",
            "VICTORY_AMBIENT_AIR",
            "VICTORY_AMBIENT_SPECULAR",
            "VICTORY_AMBIENT_SPECULAR_LAYERS",
            "VICTORY_AMBIENT_SPECULAR_CLAMP",
            "VICTORY_AMBIENT_PROBE_CLAMP",
            "VICTORY_AMBIENT_DEPTH_PLANE",
            "VICTORY_AMBIENT_ROBUST",
            "VICTORY_LIGHT_FALLBACK_INDOOR",
        ] {
            assert_eq!(preset(4, name), preset(3, name), "{name}");
        }
        for name in ["VICTORY_AMBIENT_SPECULAR_CLAMP_TINT", "VICTORY_AMBIENT_PROBE_TINT"] {
            assert_eq!(preset(4, name).map(parse_share), Some(1.0), "{name}");
            assert_eq!(preset(3, name).map(parse_share), Some(0.75), "{name}");
        }
        let refined = |v: u8| refine_of(|name| preset(v, name).map(str::to_owned));
        assert_eq!(refined(4), Refine { reflect: 1.0, detail: 1.0, haze: 1.0 });
        // Versions 0 to 3 have none of them: version 3 is as it was.
        for v in 0..=3 {
            assert_eq!(refined(v), Refine::default(), "{v}");
        }
        // Out of range: the default.
        assert_eq!(number_at_least(Some("-1"), 0.0, 3.0), 3.0);
        assert_eq!(number_at_least(Some("nan"), 0.0, 3.0), 3.0);
        assert_eq!(number_at_least(Some(" 2 "), 0.0, 3.0), 2.0);
    }

    #[test]
    fn settings() {
        assert_eq!(parse(""), Set::Off);
        assert_eq!(parse("off"), Set::Off);
        assert_eq!(parse("0"), Set::Off);
        assert_eq!(parse("0.8"), Set::Estimate(0.8));
        assert_eq!(parse("constant:0.3"), Set::Constant(0.3));
        assert_eq!(parse("constant:nan"), Set::Off);
    }

    #[test]
    fn specular_settings() {
        assert_eq!(parse_specular(""), None);
        assert_eq!(parse_specular("0"), None);
        assert_eq!(parse_specular("off"), None);
        assert_eq!(parse_specular("1"), Some(Specular { share: 1.0, sky: 0.0 }));
        assert_eq!(parse_specular("0.6, 0.25"), Some(Specular { share: 0.6, sky: 0.25 }));
        assert_eq!(parse_specular("0.6,7"), Some(Specular { share: 0.6, sky: 1.0 }));
        assert_eq!(parse_specular("0.6,x"), Some(Specular { share: 0.6, sky: 0.0 }));
    }

    #[test]
    fn probe_clamp_settings() {
        assert_eq!(parse_probe_clamp(""), None);
        assert_eq!(parse_probe_clamp("0"), None);
        assert_eq!(parse_probe_clamp("off"), None);
        assert_eq!(parse_probe_clamp("-1"), None);
        assert_eq!(parse_probe_clamp("1"), Some(ProbeClamp { share: 1.0, sky: 0.0 }));
        assert_eq!(parse_probe_clamp(" 0.5 , 0.1 "), Some(ProbeClamp { share: 0.5, sky: 0.1 }));
        // The least share kept is between 0 and 1: never brighter.
        assert_eq!(parse_probe_clamp("2,3"), Some(ProbeClamp { share: 2.0, sky: 1.0 }));
        assert_eq!(parse_probe_clamp("0.5,-1"), Some(ProbeClamp { share: 0.5, sky: 0.0 }));
        assert_eq!(parse_probe_clamp("0.5,x"), Some(ProbeClamp { share: 0.5, sky: 0.0 }));
        assert_eq!(parse_probe_clamp("inf"), None);
    }

    #[test]
    fn tint_shares() {
        assert_eq!(parse_share(""), 0.0);
        assert_eq!(parse_share("x"), 0.0);
        assert_eq!(parse_share("-1"), 0.0);
        assert_eq!(parse_share(" 0.5 "), 0.5);
        assert_eq!(parse_share("3"), 1.0);
        assert_eq!(parse_share("nan"), 0.0);
        // The constants reach the shaders.
        assert!(PROBE_SOURCE.contains("num32BitConstants=7") && PROBE_SOURCE.contains("uint mean_at; float tint; }"));
        assert!(SOURCE.contains(&format!("num32BitConstants={ROOT_WORDS}")));
        assert!(SOURCE.contains("float sky_tint; float clamp_tint; float robust; float air_far;"));
        assert!(SOURCE.contains("float reflect_most; float mirror_most; float indoor; float settle;"));
        assert!(SOURCE.contains("float dt; float bounce; float rate; uint tag;\n"));
        assert!(SOURCE.contains("float reflect_local; float detail; float haze;\n};"));
        // The 19th word is the indoor factor, which the raise applies after
        // the bound on the title's light; then version 3's five, then
        // version 4's three.
        assert_eq!(ROOT_WORDS, 27);
        assert!(SOURCE.contains("float3 now = max(was, found * indoor);"));
    }

    #[test]
    fn indoor_factor() {
        // Unset or out of range: 1, the raise as it was.
        for set in [None, Some(""), Some("x"), Some("nan"), Some("inf"), Some("0"), Some("0.2"), Some("3.5"), Some("-1.3")] {
            assert_eq!(parse_indoor(set), 1.0, "{set:?}");
        }
        assert_eq!(parse_indoor(Some("1.3")), 1.3);
        assert_eq!(parse_indoor(Some(" 1.6 ")), 1.6);
        assert_eq!(parse_indoor(Some("0.25")), 0.25);
        assert_eq!(parse_indoor(Some("3")), 3.0);
        // Not one of a version's switches: no version sets it.
        for v in 0..=FALLBACK_VERSIONS {
            assert_eq!(preset(v, "VICTORY_LIGHT_FALLBACK_INDOOR"), None);
        }
    }

    #[test]
    fn steady_settings() {
        // SETTLE: 0.1 to 30 s, else off; BOUNCE only with it, 0 to 1.
        for set in [None, Some(""), Some("x"), Some("0"), Some("0.05"), Some("31"), Some("nan"), Some("-2")] {
            assert_eq!(parse_settle(set), 0.0, "{set:?}");
        }
        assert_eq!(parse_settle(Some(" 2 ")), 2.0);
        assert_eq!(parse_settle(Some("0.1")), 0.1);
        let of = |settle: Option<&'static str>, bounce: Option<&'static str>| {
            steady_of(move |name| match name {
                "VICTORY_LIGHT_FALLBACK_SETTLE" => settle.map(str::to_owned),
                "VICTORY_LIGHT_FALLBACK_BOUNCE" => bounce.map(str::to_owned),
                _ => None,
            })
        };
        assert_eq!(of(Some("3"), Some("0.1")), Steady { settle: 3.0, bounce: 0.1 });
        assert_eq!(of(Some("3"), Some("7")), Steady { settle: 3.0, bounce: 1.0 });
        assert_eq!(of(Some("3"), None), Steady { settle: 3.0, bounce: 0.0 });
        assert_eq!(of(None, Some("0.1")), Steady { settle: 0.0, bounce: 0.0 });
        assert_eq!(of(Some("0"), Some("0.1")), Steady { settle: 0.0, bounce: 0.0 });
    }

    /// The settled level: follows by the clock, not by frames; slower down
    /// than up; never faster than the rate; holds on a hitch; ends where
    /// the screen is.
    #[test]
    fn the_level_settles() {
        let (tau, fall, rate) = (2.0, 2.0, RATE_STOPS);
        // No time, no change; the same value, no change.
        assert_eq!(settle_to(-3.0, 1.0, 0.0, tau, fall, rate), -3.0);
        assert_eq!(settle_to(-3.0, -3.0, 0.1, tau, fall, rate), -3.0);
        // Up by the exponential's share.
        let up = settle_to(0.0, 1.0, 0.1, tau, fall, rate);
        assert!((up - (1.0 - (-0.05f32).exp())).abs() < 1e-6, "{up}");
        // Down twice as slowly.
        let down = settle_to(0.0, -1.0, 0.1, tau, fall, rate);
        assert!((down + (1.0 - (-0.025f32).exp())).abs() < 1e-6, "{down}");
        assert!(down.abs() < up);
        // Frame rate: 30 steps of 1/30 s land where 10 of 1/10 s do.
        let walk = |steps: u32, dt: f32| (0..steps).fold(0.0, |l, _| settle_to(l, 1.0, dt, tau, fall, rate));
        assert!((walk(30, 1.0 / 30.0) - walk(10, 0.1)).abs() < 1e-4);
        // A large step: no more than the rate a second.
        let jump = settle_to(0.0, 12.0, 0.1, tau, fall, rate);
        assert!((jump - rate * 0.1).abs() < 1e-6, "{jump}");
        let fall_far = settle_to(0.0, -12.0, 0.2, tau, fall, rate);
        assert!((fall_far + rate * 0.2).abs() < 1e-6, "{fall_far}");
        // A hitch counts as DT_MOST at most.
        assert_eq!(settle_to(0.0, 12.0, 5.0, tau, fall, rate), settle_to(0.0, 12.0, DT_MOST, tau, fall, rate));
        // Standing still, it ends at the screen's level.
        let still = (0..600).fold(-6.0, |l, _| settle_to(l, 1.0, 1.0 / 17.0, tau, fall, rate));
        assert!((still - 1.0).abs() < 1e-3, "{still}");
        // Not finite: kept, or taken.
        assert_eq!(settle_to(2.0, f32::NAN, 0.1, tau, fall, rate), 2.0);
        assert_eq!(settle_to(f32::NAN, 2.0, 0.1, tau, fall, rate), 2.0);
        // A camera turn from a window (3 stops above) to a wall and back
        // within a second: the level moves well under one stop.
        let mut l = 3.0;
        let mut lowest = l;
        for i in 0..17 {
            let now = if i < 8 { 0.0 } else { 3.0 };
            l = settle_to(l, now, 1.0 / 17.0, tau, fall, rate);
            lowest = f32::min(lowest, l);
        }
        assert!(3.0 - lowest < 0.5, "{lowest}");
        // The shader does the same.
        assert!(SOURCE.contains("float t = max(now < was ? tau * fall : tau, 1e-3);"));
        assert!(SOURCE.contains("return was + clamp(step, -rate * dt, rate * dt);"));
        assert!(SOURCE.contains(&format!("#define LEVEL_RATIO_MOST {LEVEL_RATIO_MOST:.1}")));
        assert!(SOURCE.contains("#define FALL_MEAN 2.0") && SOURCE.contains("#define FALL_BRIGHT 3.0"));
        assert!(SOURCE.contains("#define STATE (SHARES + 25 * CELLS)"));
        assert_eq!(STATE, 2 * CELLS + 1 + 25 * CELLS);
    }

    #[test]
    fn the_level_ratio_is_bounded() {
        assert_eq!(level_ratio(1.0, 1.0), 1.0);
        assert_eq!(level_ratio(2.0, 1.0), 2.0);
        assert_eq!(level_ratio(100.0, 1.0), LEVEL_RATIO_MOST);
        assert_eq!(level_ratio(0.0, 1.0), 1.0 / LEVEL_RATIO_MOST);
        // A black screen: the most (a mean of nothing scaled is nothing).
        assert_eq!(level_ratio(1.0, 0.0), LEVEL_RATIO_MOST);
        assert_eq!(level_ratio(f32::NAN, 1.0), 1.0);
        assert_eq!(level_ratio(f32::INFINITY, f32::INFINITY), 1.0);
    }

    #[test]
    fn the_bounce_is_a_least_light() {
        const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
        let luma = |c: [f32; 3]| c.iter().zip(LUMA).map(|(c, l)| c * l).sum::<f32>();
        let fill = [0.3, 0.2, 0.1];
        // Darker than the fill: raised to the fill's luminance.
        let dark = with_bounce([0.01, 0.01, 0.02], fill);
        assert!((luma(dark) - luma(fill)).abs() < 1e-6, "{dark:?}");
        // Black: the fill.
        assert_eq!(with_bounce([0.0; 3], fill), fill);
        // Brighter: as it was.
        let bright = [1.0, 1.0, 1.0];
        assert_eq!(with_bounce(bright, fill), bright);
        // No fill: as it was.
        assert_eq!(with_bounce([0.01, 0.02, 0.03], [0.0; 3]), [0.01, 0.02, 0.03]);
        // The shader adds it the same way, and with SETTLE off the raise's
        // bound is version 1's.
        assert!(SOURCE.contains("found += fill * (max(lf - dot(found, LUMA), 0.0) / max(lf, 1e-6));"));
        assert!(SOURCE.contains("float bound = dot(found, LUMA) * (steady ? max(1.0, 1.0 / max(cells[STATE + 2].x, 1e-3)) : 1.0);"));
        assert!(SOURCE.contains("float top = max(bound * most, 1e-6);"));
    }

    #[test]
    fn refine_settings() {
        let of = |reflect: Option<&'static str>, detail: Option<&'static str>, haze: Option<&'static str>| {
            refine_of(move |name| match name {
                "VICTORY_LIGHT_FALLBACK_REFLECT" => reflect.map(str::to_owned),
                "VICTORY_LIGHT_FALLBACK_DETAIL" => detail.map(str::to_owned),
                "VICTORY_LIGHT_FALLBACK_HAZE" => haze.map(str::to_owned),
                _ => None,
            })
        };
        assert_eq!(of(None, None, None), Refine::default());
        assert_eq!(of(Some("x"), Some("-1"), Some("nan")), Refine::default());
        assert_eq!(of(Some(" 0.5 "), Some("2"), Some("0")), Refine { reflect: 0.5, detail: 1.0, haze: 0.0 });
        // Unset, every new path is passed over in the shaders.
        assert!(SOURCE.contains("if (reflect_local > 0.0) room = lerp(room, light_around(at.xy, w, h, room), reflect_local);"));
        assert!(SOURCE.contains("if (detail > 0.0) now *= saturate("));
        assert!(SOURCE.contains("if (haze > 0.0) near_light = lerp("));
        assert!(SOURCE.contains("if (haze > 0.0) held = lerp("));
        assert!(SOURCE.contains("if (reflect_local > 0.0) {\n        int2 pp"));
        // The openness of the points lies after the state, in the buffer.
        assert!(SOURCE.contains("#define OPEN (STATE + 5)") && STATE_SLOTS == 5);
        assert_eq!(CELL_BYTES, (OPEN + 160 * 90) * 16);
        assert!(SOURCE.contains(&format!("#define NEAR_RADIUS {NEAR_RADIUS}")));
    }

    /// The reflections held to the light around: off, as version 3; never
    /// brighter than version 3's hold; darker where the light around is; in
    /// its colour with the tint at 1; texels under the cap left.
    #[test]
    fn reflections_are_held_to_the_light_around() {
        let sky = [4.0, 8.0, 20.0];
        let room = [0.06, 0.04, 0.02];
        let dark = [0.004, 0.003, 0.002];
        let v3 = held_reflection(sky, room, dark, 0.0, 0.75);
        // Off: the room's mean, whatever the light around (V3's hold).
        assert!((luma3(v3) - luma3(room)).abs() < 1e-6);
        assert_eq!(v3, held_reflection(sky, room, [9.0; 3], 0.0, 0.75));
        // On: the light around, darker in a dark corner.
        let v4 = held_reflection(sky, room, dark, 1.0, 1.0);
        assert!((luma3(v4) - luma3(dark)).abs() < 1e-6, "{v4:?}");
        assert!(v4.iter().zip(dark).all(|(a, b)| (a - b).abs() < 1e-6), "{v4:?}");
        // Brighter around (a sunlit floor): no more than the room's mean.
        let lit = held_reflection(sky, room, [1.0, 0.8, 0.5], 1.0, 1.0);
        assert!(luma3(lit) <= luma3(room) + 1e-6, "{lit:?}");
        // Half way: between the two.
        let half = held_reflection(sky, room, dark, 0.5, 1.0);
        assert!(luma3(half) < luma3(room) && luma3(half) > luma3(dark));
        // The sky's blue: a quarter kept at 0.75 (bluer than the room), none at 1.
        assert!(v3[2] / v3[0] > 2.0 * room[2] / room[0], "{v3:?}");
        let warm = held_reflection(sky, room, room, 1.0, 1.0);
        assert!((warm[2] / warm[0] - room[2] / room[0]).abs() < 1e-4, "{warm:?}");
        // Under the cap: as the title has it.
        assert_eq!(held_reflection([0.001; 3], room, dark, 1.0, 1.0), [0.001; 3]);
        // The shader holds and tints the same way, toward what it holds to.
        assert!(SOURCE.contains("if (has > cap) reflected[at.xy] = lerp(was * (cap / has), room, saturate(clamp_tint));"));
        assert!(SOURCE.contains("return la > lr ? around * (lr / max(la, 1e-6)) : around;"));
    }

    /// The near shade: a flat floor and a convex body are open; an inner
    /// corner (an arm against the body, a pillow on the bed) is shaded; far
    /// off (past the radius) nothing counts.
    #[test]
    fn the_near_shade_finds_contact() {
        let up = [0.0, 1.0, 0.0];
        let z = 1.5;
        let r = NEAR_RADIUS;
        let ring = |f: &dyn Fn(f32, f32) -> [f32; 3]| -> Vec<[f32; 3]> {
            (0..8)
                .map(|i| {
                    let a = i as f32 * 2.399963;
                    let d = ((i as f32 + 0.5) / 8.0).sqrt() * r * 0.9;
                    f(a.cos() * d, a.sin() * d)
                })
                .collect()
        };
        let flat = ring(&|x, y| [x, 0.0, y]);
        assert_eq!(crease_of(&flat, up, z, r), 0.0);
        // A convex body (a shoulder): the surface falls away from the plane.
        let convex = ring(&|x, y| [x, -2.0 * (x * x + y * y), y]);
        assert_eq!(crease_of(&convex, up, z, r), 0.0);
        // An inner corner: half the surfaces rise as a wall at x > 0.
        let corner = ring(&|x, y| if x > 0.0 { [0.01, x * 1.5, y] } else { [x, 0.0, y] });
        let shade = (1.0 - crease_of(&corner, up, z, r)).clamp(0.0, 1.0);
        assert!(shade < 0.9 && shade > 0.2, "{shade}");
        // A wall past the radius: nothing.
        let far = ring(&|x, y| [x + r, 1.0, y]);
        assert!(crease_of(&far, up, z, r) < 1e-3);
        // The shader's measure is the raise's, at its own radius.
        assert!(SOURCE.contains("float over = dot(v, n) - 0.004 * c.z - 0.005;\n        sum += max(over, 0.0) / sqrt(vv + 1e-6) * saturate(1.0 - vv / (rad * rad));"));
        assert!(SOURCE.contains("return 2.0 * sum / taps;"));
    }

    /// The air's bound: off, as version 3; never higher; down to the light
    /// around near the eye in a dark direction; far off as before.
    #[test]
    fn the_air_is_held_to_the_light_around() {
        let (air, room) = (1.5, 0.05);
        for (there, far) in [(0.001, 0.0), (0.001, 0.5), (0.2, 0.0), (0.2, 1.0)] {
            let v3 = air * (room + (there - room) * far);
            assert_eq!(air_cap(air, room, there, far, 0.0), v3);
            assert!(air_cap(air, room, there, far, 1.0) <= v3 + 1e-7);
        }
        assert!((air_cap(air, room, 0.001, 0.0, 1.0) - air * 0.001).abs() < 1e-7);
        assert_eq!(air_cap(air, room, 0.2, 0.0, 1.0), air * room);
        assert!((air_cap(air, room, 0.001, 1.0, 1.0) - air_cap(air, room, 0.001, 1.0, 0.0)).abs() < 1e-7);
        assert!(SOURCE.contains("float cap = air * lerp(near_light, there, far);"));
    }

    /// Every pass of the stand-in compiles (D3DCompile, as at run time).
    #[cfg(windows)]
    #[test]
    fn the_passes_compile() {
        for (part, entry) in [
            ("KEEP", s!("keep")),
            ("KEEP", s!("mean")),
            ("KEEP", s!("steady_mean")),
            ("PLACE", s!("place")),
            ("GATHER", s!("gather")),
            ("RAISE", s!("raise")),
            ("RAISE", s!("measure")),
            ("AIR", s!("clear_air")),
            ("REFLECT", s!("reflect_light")),
            ("CLAMP", s!("reflect_alpha")),
        ] {
            let code = crate::host::compile(&format!("#define {part}\n{SOURCE}"), entry, s!("cs_5_1"));
            // SAFETY: a name of ours, nul-terminated.
            assert!(code.is_ok(), "{part} {:?}: {code:?}", unsafe { entry.to_string() });
        }
    }

    #[cfg(feature = "diagnostics")]
    #[test]
    fn swings_are_counted() {
        let mut s = Swing::new(By::Stops);
        assert_eq!(s.push(1, 0.1), None);
        // Doubling: +1 stop.
        assert!((s.push(2, 0.2).unwrap() - 1.0).abs() < 1e-6);
        assert!((s.push(3, 0.15).unwrap() + 0.415).abs() < 1e-3);
        // Not finite: passed over; the next change is from the last value.
        assert_eq!(s.push(4, f32::NAN), None);
        assert!((s.push(5, 0.6).unwrap() - 2.0).abs() < 1e-5);
        let (largest, spread, count) = s.take();
        assert_eq!(largest, Some(Jump { frame: 5, from: 0.15, to: 0.6 }));
        assert!((spread.unwrap() - 0.6f32.log2() + 0.1f32.log2()).abs() < 1e-5);
        assert_eq!(count, 4);
        // A new window keeps the last value: its first change counts.
        assert!((s.push(6, 0.3).unwrap() + 1.0).abs() < 1e-6);
        assert!(s.told().starts_with("-1.00 stops at frame 6 (0.6000 -> 0.3000)"), "{}", s.told());
        assert_eq!(s.told(), "not measured");
        // Black is BLACK: no endless stops.
        let mut b = Swing::new(By::Stops);
        b.push(1, 0.0);
        assert!((b.push(2, BLACK * 4.0).unwrap() - 2.0).abs() < 1e-5);
        // Differences for the metering.
        let mut d = Swing::new(By::Difference);
        d.push(1, -2.0);
        assert_eq!(d.push(2, 1.0), Some(3.0));
        assert!(d.told().starts_with("+3.00 at frame 2"));
    }

    /// The probes' hold with a tint, as `hold` does it: the luminance it
    /// held the ray to, whatever the tint, and the room's hue at 1.
    #[test]
    fn a_tinted_hold_keeps_the_luminance() {
        const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
        let luma = |c: [f32; 3]| c.iter().zip(LUMA).map(|(c, l)| c * l).sum::<f32>();
        let hold = |c: [f32; 3], room: [f32; 3], share: f32, tint: f32| {
            let cap = (luma(room) * share).max(1e-5);
            let f = cap / luma(c);
            let down = c.map(|v| v * f);
            let k = luma(down) / luma(room).max(1e-6);
            let to = room.map(|v| v * k);
            std::array::from_fn::<f32, 3, _>(|i| down[i] + (to[i] - down[i]) * tint)
        };
        let sky = [4.0, 8.0, 20.0];
        let room = [0.06, 0.04, 0.02];
        for tint in [0.0, 0.5, 1.0] {
            let held = hold(sky, room, 1.0, tint);
            assert!((luma(held) - luma(room)).abs() < 1e-6, "{tint}: {held:?}");
            assert!(luma(held) < luma(sky));
        }
        let full = hold(sky, room, 1.0, 1.0);
        assert!(full.iter().zip(room).all(|(a, b)| (a - b).abs() < 1e-6), "{full:?}");
        // Blue at 0, warm at 1.
        let none = hold(sky, room, 1.0, 0.0);
        assert!(none[2] > none[0] && full[0] > full[2]);
    }

    /// The clamp's mark is no R9G9B9E5 the probes' miss program packs: at
    /// the top exponent its largest channel has a mantissa of 256 or more
    /// ([`rgb9e5`] packs as it does), and the mark has none; the slow mean
    /// it reads is the cells' `CELLS`th float4.
    #[test]
    fn the_probe_mark_is_no_packed_light() {
        const MARK: u32 = 0xF800_0000;
        assert!(PROBE_SOURCE.contains("MARK = 0xF8000000u"));
        assert_eq!(MARK >> 27, 31);
        assert_eq!(MARK & ((1 << 27) - 1), 0);
        for c in [[1.0, 0.5, 0.0], [16.0, 16.0, 16.0], [40000.0, 0.0, 0.0], [60000.0, 0.0, 0.0], [1e9, 1e9, 1e9]] {
            let v = rgb9e5(c);
            let top = [v & 511, v >> 9 & 511, v >> 18 & 511].into_iter().max().unwrap_or(0);
            assert!(v != MARK && top >= 256, "{c:?} -> {v:#x}");
        }
        // Black and next to it: a small exponent.
        for c in [[0.0; 3], [0.0, 0.0, 1e-9]] {
            assert!(rgb9e5(c) >> 27 < 31, "{c:?}");
        }
        assert!(CELLS * 16 < CELL_BYTES);
        assert!(SOURCE.contains("cells[CELLS] = float4("));
    }

    #[test]
    fn layer_settings() {
        use LayerMode::{Clamp, Estimate, Left};
        // Unset: opaque and alpha by the estimate, as before; alpha off with
        // VICTORY_AMBIENT_SPECULAR_ALPHA=0.
        let today = parse_layers(None, None, None);
        assert_eq!(today, Layers { estimate: vec![0, 1], clamp: vec![] });
        assert_eq!([today.mode(0), today.mode(1), today.mode(2), today.mode(u32::MAX)], [Estimate, Estimate, Left, Left]);
        assert_eq!(parse_layers(Some(" "), None, Some("0")).estimate, vec![0]);
        assert_eq!(parse_layers(None, None, Some("1")).estimate, vec![0, 1]);
        // LAYERS wins over the old switch.
        assert_eq!(parse_layers(Some("0,1,2"), None, Some("0")).estimate, vec![0, 1, 2]);
        assert_eq!(parse_layers(Some("none"), None, None).estimate, Vec::<u32>::new());
        // A value in CLAMP is clamped, followed whether or not in LAYERS.
        let fix = parse_layers(Some("0,1,2"), Some("1,2"), None);
        assert_eq!([fix.mode(0), fix.mode(1), fix.mode(2), fix.mode(3)], [Estimate, Clamp, Clamp, Left]);
        assert_eq!(fix.told(), "0 estimate, 1 clamp, 2 clamp, others left");
        let alone = parse_layers(None, Some("2"), None);
        assert_eq!([alone.mode(0), alone.mode(1), alone.mode(2)], [Estimate, Estimate, Clamp]);
        assert_eq!(today.told(), "0 estimate, 1 estimate, others left");
        assert_eq!(parse_layers(Some("none"), None, None).told(), "others left");
        // Lists: commas, spaces, semicolons; repeats and words passed over.
        assert_eq!(parse_list(" 2 ;0, 2,x,,1 "), vec![2, 0, 1]);
        assert_eq!(parse_list(""), Vec::<u32>::new());
        assert_eq!(parse_list("-1,4294967295"), vec![u32::MAX]);
    }

    #[test]
    fn tint_settings() {
        let tint = |layers: Vec<u32>, sky, probe, hit| Tint { layers, sky, probe, hit };
        assert_eq!(parse_tint(""), Tint::default());
        assert_eq!(parse_tint("2"), tint(vec![2], false, false, false));
        assert_eq!(parse_tint("0,1,2"), tint(vec![0, 1, 2], false, false, false));
        assert_eq!(parse_tint("0,1,2,sky"), tint(vec![0, 1, 2], true, false, false));
        assert_eq!(parse_tint("SKY"), tint(vec![], true, false, false));
        // The screen probes' misses and the hits, by word, with the values.
        assert_eq!(parse_tint("0,1,2,probe"), tint(vec![0, 1, 2], false, true, false));
        assert_eq!(parse_tint("probe hit; 0"), tint(vec![0], false, true, true));
        assert_eq!(parse_tint("Hit"), tint(vec![], false, false, true));
        assert_eq!(parse_tint("probes,hits"), Tint::default());
        assert_eq!(painted_colour(Painted::Layer(2)), colour_of(2));
        assert_eq!(painted_colour(Painted::Probe), [0.0, TINT_LEVEL, TINT_LEVEL]);
        assert_eq!(painted_colour(Painted::Hit), [0.0, 0.0, TINT_LEVEL]);
        assert_eq!(colour_of(0), [TINT_LEVEL, 0.0, 0.0]);
        assert_eq!(colour_of(1), [0.0, TINT_LEVEL, 0.0]);
        assert_eq!(colour_of(2), [TINT_LEVEL, 0.0, TINT_LEVEL]);
        assert_eq!(colour_of(7), [0.0, TINT_LEVEL, TINT_LEVEL]);
    }

    #[test]
    fn counts_by_value() {
        count_value(2, 0);
        count_value(0, 0);
        count_value(0, 1);
        count_value(2, 3);
        assert_eq!(told_values(), "0: 1 seen, 1 estimate; 2: 1 seen, 1 painted");
        assert_eq!(told_values(), "none");
    }

    #[test]
    fn roles_by_name() {
        assert_eq!(role(b"..CS_ScreenProbes_TemporalResolve_a911b49c_Wrapped.."), Some(Role::Resolve));
        assert_eq!(role(b"..CS_CacheScreenSpaceRadiance_eed2fc35.."), Some(Role::Radiance));
        assert_eq!(role(b"CS_AccumulateLocalLightInscatteringVolume_7e2f5eef"), Some(Role::Air));
        assert_eq!(role(b"CS_TemporalResolve"), None);
        assert_eq!(role(b"..CS_RayMiss_de6b91a6_Wrapped.."), Some(Role::Miss));
        assert_eq!(role(b"..CS_RayMiss_Volumetrics_3c5d8c00_Wrapped.."), None);
        assert_eq!(role(b"..CS_ScreenProbe_RayMiss_80a88544_Wrapped.."), Some(Role::ProbeMiss));
        assert_eq!(role(b"trees_standard:CS_RaytracingResolve_0b1c2d3e_Wrapped"), Some(Role::Hit));
        // The probes' resolve stays the stand-in's, whatever else is named.
        assert_eq!(role(b"CS_ScreenProbes_TemporalResolve_a911b49c CS_RaytracingResolve"), Some(Role::Resolve));
    }

    /// R9G9B9E5 as DXGI has it: 16 is 256 at exponent 20 (256 * 2^(20-15-9)).
    #[test]
    fn colours_as_r9g9b9e5() {
        assert_eq!(rgb9e5([0.0, 16.0, 16.0]), 256 << 9 | 256 << 18 | 20 << 27);
        assert_eq!(rgb9e5([1.0, 0.5, 0.0]), 256 | 128 << 9 | 16 << 27);
        assert_eq!(rgb9e5([0.0; 3]), 0);
        assert_eq!(rgb9e5([f32::NAN, -1.0, 0.0]), 0);
        // Rounding up into the next exponent.
        assert_eq!(rgb9e5([511.9 / 256.0, 0.0, 0.0]) >> 27, 17);
        // Back again, within a step.
        let back = |v: u32| {
            let e = (v >> 27) as i32 - 15 - 9;
            [v & 511, v >> 9 & 511, v >> 18 & 511].map(|m| m as f32 * 2f32.powi(e))
        };
        for c in [[0.0, 16.0, 16.0], [3.0, 0.25, 7.5], [0.01, 0.02, 0.03]] {
            let b = back(rgb9e5(c));
            let step = c.iter().cloned().fold(0.0, f32::max) / 256.0;
            assert!(c.iter().zip(b).all(|(x, y)| (x - y).abs() <= step), "{c:?} -> {b:?}");
        }
    }

    #[test]
    fn a_buffer_is_painted_in_whole_dwords_from_16_bytes() {
        // From byte 0x1004: the view from 0x1000 (element 0x400), its second dword.
        assert_eq!(dword_window(0x1004, 64), Some((0x400, 1, 16)));
        assert_eq!(dword_window(0x2000, 4), Some((0x800, 0, 1)));
        assert_eq!(dword_window(0x2002, 4), None);
        assert_eq!(dword_window(0x2000, 6), None);
        assert_eq!(dword_window(0, 0), None);
        assert_eq!(dword_window(0, TINT_DWORDS * 4), Some((0, 0, TINT_DWORDS as u32)));
        assert_eq!(dword_window(0, TINT_DWORDS * 4 + 4), None);
        // The rows of groups reach every dword.
        let groups = (TINT_DWORDS as u32).div_ceil(256);
        assert!(u64::from(groups.div_ceil(65_535)) * u64::from(TINT_ROW) >= TINT_DWORDS);
    }

    /// The keep and raise as they act on the light, frame after frame, for
    /// surfaces that send out `a` of the light they get and the title's own
    /// light `title` on each (`VICTORY_AMBIENT_ONCE`'s model): the light it
    /// settles at on each surface.
    fn settle(level: f32, a: f32, title: &[f32], once: bool) -> Vec<f32> {
        let mut light = title.to_vec();
        let mut share = vec![1.0f32; title.len()];
        for _ in 0..500 {
            // Keep: what the surfaces sent out (the frame before), counted by
            // the share of the title's own light there with `once`.
            let sent: f32 = light
                .iter()
                .zip(&share)
                .map(|(l, s)| a * l * if once { *s } else { 1.0 })
                .sum::<f32>()
                / title.len() as f32;
            // Raise: never below the title's own light.
            for (i, t) in title.iter().enumerate() {
                light[i] = t.max(level * sent);
                share[i] = t / light[i].max(1e-6);
            }
        }
        light
    }

    /// Without it the stand-in's own light comes back to it: a lit wall and a
    /// dark one settle at `level a t / 2 / (1 - level a / 2)` on the dark one,
    /// a third more than one bounce at walls that send out 0.6, three
    /// quarters more at 0.9. With it, one bounce of the title's light.
    #[test]
    fn once_is_one_bounce_of_the_titles_light() {
        for a in [0.6f32, 0.9] {
            let one_bounce = 0.8 * a * 1.0 / 2.0;
            let fed = settle(0.8, a, &[1.0, 0.0], false)[1];
            let once = settle(0.8, a, &[1.0, 0.0], true)[1];
            assert!(
                (fed - one_bounce / (1.0 - 0.8 * a / 2.0)).abs() < 1e-4,
                "a={a}: fed back {fed}"
            );
            assert!((once - one_bounce).abs() < 1e-4, "a={a}: once {once}");
            assert!(fed > 1.3 * once);
        }
        // Where the title's light is above the estimate nothing changes.
        assert_eq!(settle(0.8, 0.6, &[1.0, 1.0], true), vec![1.0, 1.0]);
    }

    /// The passes compile with the system's compiler and the host takes them.
    #[test]
    fn the_passes_build() {
        let Some(host) = host() else {
            return;
        };
        make(&host.device, |bytes| host.uav_buffer(bytes)).expect("the passes");
        // (Made only with VICTORY_AMBIENT_SPECULAR_TINT or
        // VICTORY_AMBIENT_PROBE_CLAMP, so here by itself: the paint passes and
        // the clamp of the probes' misses, `mark` and `hold`.)
        make_tint(&host.device).expect("the paint and probe clamp passes");
    }
}
