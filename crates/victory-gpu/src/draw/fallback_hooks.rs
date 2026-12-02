//! The hooks of the fallback lighting (`crate::fallback`, `VICTORY_LIGHT_FALLBACK`): ported from
//! BackseatDrivers-Unbound/VIctory-Flamingo-Drive 9bbd35e (`draw.rs`: `ambient`, `miss_layer`,
//! `table_texture`, `probe_before`, `tint_after`, `stencil_view`), where that tree has them for its
//! `crate::ambient`. Ours keeps its own stand-in (`crate::ambient`) for when the fallback is off;
//! with `VICTORY_LIGHT_FALLBACK` set, these hooks run and ours does not. The diagnostics' paints
//! (`VICTORY_AMBIENT_SPECULAR_TINT`) are not ported; the probes' clamp, which uses the same
//! before/after pair, is.

use super::*;
use crate::fallback::{LayerMode, MissNote, Role};

/// Whether the fallback lighting is on (a version of `VICTORY_LIGHT_FALLBACK`) and the structure
/// builder is not running (it is off while the title's rays find something).
pub(super) fn fallback_on() -> bool {
    crate::fallback::fallback() > 0 && crate::fallback::on()
}

/// Told once per (role, what): where a hook went, or why it left a dispatch as the title had it.
pub(super) fn told(role: Role, what: &'static str) {
    static TOLD: std::sync::Mutex<Vec<(Role, &'static str)>> = std::sync::Mutex::new(Vec::new());
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    if told.len() < 64 && !told.contains(&(role, what)) {
        told.push((role, what));
        tracing::info!(?role, what, "fallback lighting: a hook (told once per role and what)");
    }
}

impl State {
    /// Before the binding of a dispatch of `p`: nothing to do unless it is the screen probes' miss
    /// program (`probe_before`, after the binding). Kept for the order the source tree has.
    /// After `bind` of a dispatch of the screen probes' miss program, with
    /// VICTORY_AMBIENT_PROBE_CLAMP: the host copy its rays' light view is of
    /// (`crate::fallback::PROBE_LIGHT`) kept and marked, to be held down to
    /// the room's slow mean after it (`crate::fallback::probe_clamp_before`).
    /// The caller binds again: the list then has another heap, root
    /// signature and pipeline.
    pub(super) fn fb_probe_before(&mut self, list: &HostList, p: &HostPipeline) -> Option<crate::fallback::Tinting> {
        let stage = p.stages.first()?;
        if stage.shader.fallback != Some(Role::ProbeMiss) || !fallback_on() {
            return None;
        }
        if !crate::fallback::probe_clamp_on() {
            return None;
        }
        told(Role::ProbeMiss, "reached before its dispatch (probes' clamp)");
        let at = crate::fallback::PROBE_LIGHT;
        let t = stage.translated();
        let writes = t
            .used
            .iter()
            .any(|u| u.kind == ResourceType::Uav && u.root == RootType::Table && (u.slot, u.table_offset_dwords) == at);
        let view = match self.roots_ref(true).get(usize::from(at.0)) {
            Some(Root::Table(table)) if writes => crate::descriptor::view(table + u64::from(at.1) * 4),
            _ => None,
        };
        let copy = view.as_ref().and_then(crate::descriptor::host::buffer_copy);
        if let Some((_, address, len)) = &copy {
            crate::fallback::note_probe_light(*address, *len);
        }
        // The clamp: a view of 32-bit elements only (R32_TYPELESS, _FLOAT,
        // _UINT, _SINT), one dword a ray. Told once: the view and its copy.
        let format = match &view {
            Some(View::Unordered(_, _, Some(d))) if d[1] == 1 => Some(d[0]),
            _ => None,
        };
        let dwords = matches!(format, Some(39 | 41 | 42 | 43));
        {
            static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !TOLD.swap(true, Ordering::Relaxed) {
                tracing::info!(
                    program = %p.name,
                    ?at,
                    writes,
                    format = ?format,
                    rays = ?copy.as_ref().map(|(_, _, len)| len / 4),
                    held = copy.is_some() && dwords,
                    "fallback lighting, probes' clamp (VICTORY_AMBIENT_PROBE_CLAMP): the screen probes' miss \
                     program's rays' light, R9G9B9E5 in 32-bit elements, held down after each of its dispatches"
                );
            }
        }
        if copy.is_none() || !dwords {
            told(Role::ProbeMiss, if copy.is_none() { "left: no host copy of its rays' buffer" } else { "left: its rays' view is not of 32-bit elements" });
            crate::fallback::note_miss(MissNote::ProbeLeft);
            return None;
        }
        let (shadow, address, len) = copy?;
        let tinting = crate::fallback::probe_clamp_before(list, &shadow.buffer, shadow.offset(address), len)?;
        self.host_pipeline = 0;
        self.host_roots = [0; 2];
        self.host_heaps_set = false;
        // Our pass bound its own view heap: the title's are bound again by the next `bind`, which here
        // sets heaps only when they differ from those it noted (unlike Flamingo's, which also sets them
        // when `host_heaps_set` is false). Without this the title's dispatch ran with our heap bound and
        // the card stopped (VIda2 run 2, device removed 1 s after the probes' clamp first ran).
        self.host_heaps = [0; 2];
        Some(tinting)
    }

    /// After a dispatch that [`Self::fb_probe_before`] kept the buffer of:
    /// the rays it wrote held down.
    pub(super) fn fb_tint_after(&mut self, list: &HostList, tinting: &crate::fallback::Tinting) {
        crate::fallback::tint_after(list, tinting);
        self.host_pipeline = 0;
        self.host_roots = [0; 2];
        self.host_heaps_set = false;
        // Our pass bound its own view heap: the title's are bound again by the next `bind`, which here
        // sets heaps only when they differ from those it noted (unlike Flamingo's, which also sets them
        // when `host_heaps_set` is false). Without this the title's dispatch ran with our heap bound and
        // the card stopped (VIda2 run 2, device removed 1 s after the probes' clamp first ran).
        self.host_heaps = [0; 2];
    }

    /// A dispatch of the miss program: counted by its first root constant
    /// for the stand-in's line.
    pub(super) fn fb_seen_miss(&self, p: &HostPipeline) {
        let layer = self.fb_miss_layer(p);
        crate::fallback::note_miss(MissNote::Seen(layer));
    }

    /// After a dispatch of `p` (direct, or indirect for the miss program): the fallback lighting's
    /// pass, where `p` is one of the programs it follows. Whether it recorded anything (the caller
    /// then binds the title's state again).
    pub(super) fn fb_after(&mut self, list: &HostList, p: &HostPipeline) -> bool {
        let Some(role) = p.stages.first().and_then(|s| s.shader.fallback) else {
            return false;
        };
        if !fallback_on() {
            return false;
        }
        told(role, "reached after its dispatch");
        if role == Role::Miss {
            self.fb_seen_miss(p);
        }
        if self.fb_ambient(list, p, role) {
            self.host_pipeline = 0;
            self.host_roots[1] = 0;
            true
        } else {
            false
        }
    }

    /// The stand-in for the indirect light after a dispatch of `p`
    /// (`crate::fallback`). Whether it recorded anything.
    fn fb_ambient(&self, list: &HostList, p: &HostPipeline, role: Role) -> bool {
        use crate::fallback::{AIR, DEPTH, LIGHT, MISS_DEPTH, MISS_LIGHT, RADIANCE, Views};
        // (Only held down around the dispatch: `fb_probe_before`.)
        if matches!(role, Role::ProbeMiss | Role::Hit) {
            return false;
        }
        // No stand-in for reflections (the stand-in is on for another part):
        // the miss program as the title has it, not counted as left.
        if role == Role::Miss && !crate::fallback::specular_on() {
            return false;
        }
        let Some(t) = p.stages.first().map(|s| s.translated()) else {
            return false;
        };
        // Which surfaces the miss program's rays are of (its first root
        // constant): water's reflections are left as they are (the depth
        // here is of what lies under it).
        let layer = match role {
            Role::Miss => self.fb_miss_layer(p),
            _ => 0,
        };
        let mode = crate::fallback::layer_mode(layer);
        if role == Role::Miss && mode == LayerMode::Left {
            crate::fallback::note_miss(MissNote::Water);
            return false;
        }
        // The clamp reads no depth.
        let miss_clamp = role == Role::Miss && mode == LayerMode::Clamp;
        let Some(heap) = (self.heaps[0] != 0).then(|| crate::descriptor::heap(self.heaps[0] as This).host()).flatten()
        else {
            told(role, "left: no view heap bound");
            return false;
        };
        let entry = |kind: ResourceType, (slot, offset): (u8, u32)| {
            t.used.iter().find(|u| {
                u.kind == kind && u.root == RootType::Table && (u.slot, u.table_offset_dwords) == (slot, offset)
            })?;
            let Some(Root::Table(table)) = self.roots_ref(true).get(usize::from(slot)) else {
                return None;
            };
            // A view of a texture the title placed in its memory is a placed
            // record; its host texture is the one placed_texture names.
            let view = crate::descriptor::view(table + u64::from(offset) * 4)?;
            let view = crate::descriptor::host::placed_texture(&view).unwrap_or(view);
            let resource = match view {
                View::Shader(r, _) | View::Unordered(r, ..) => r,
                _ => return None,
            };
            let start = match self.ambient_tables.iter().find(|m| m.0 == slot) {
                Some(m) => m.1,
                None => self.user_value(true, slot, RootType::Table, 0),
            };
            let host = crate::resource::host_resource(resource as This)?;
            // SAFETY: a live resource.
            let desc = unsafe { host.GetDesc() };
            Some((desc, heap.gpu_handle((start + offset * 4) / 32)))
        };
        let at = match role {
            Role::Resolve => LIGHT,
            Role::Radiance => RADIANCE,
            Role::Air => AIR,
            Role::Miss | Role::ProbeMiss | Role::Hit => MISS_LIGHT,
        };
        // A depth-stencil texture's view of its stencil plane is no depth
        // (`stencil_view`).
        let stencil_at = |(slot, offset): (u8, u32)| {
            let Some(Root::Table(table)) = self.roots_ref(true).get(usize::from(slot)) else {
                return false;
            };
            stencil_view(crate::descriptor::view(table + u64::from(offset) * 4))
        };
        let depth_like = |d: &D3D12_RESOURCE_DESC| {
            use windows::Win32::Graphics::Dxgi::Common::{
                DXGI_FORMAT_D24_UNORM_S8_UINT, DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_D32_FLOAT_S8X24_UINT,
                DXGI_FORMAT_R24G8_TYPELESS, DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32G8X24_TYPELESS,
            };
            d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
                && matches!(
                    d.Format,
                    DXGI_FORMAT_R32_TYPELESS
                        | DXGI_FORMAT_D32_FLOAT
                        | DXGI_FORMAT_R32G8X24_TYPELESS
                        | DXGI_FORMAT_D32_FLOAT_S8X24_UINT
                        | DXGI_FORMAT_R24G8_TYPELESS
                        | DXGI_FORMAT_D24_UNORM_S8_UINT
                )
        };
        let scan = |kind: ResourceType, fits: &dyn Fn(&D3D12_RESOURCE_DESC) -> bool| {
            t.used
                .iter()
                .filter(|u| u.kind == kind && u.root == RootType::Table)
                .filter(|u| kind != ResourceType::Srv || !stencil_at((u.slot, u.table_offset_dwords)))
                .filter_map(|u| entry(kind, (u.slot, u.table_offset_dwords)))
                .find(|(desc, _)| fits(desc))
        };
        let image = match role {
            Role::Miss => entry(ResourceType::Uav, at).or_else(|| {
                scan(ResourceType::Uav, &|d| d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D && d.Format.0 == 26)
            }),
            _ => entry(ResourceType::Uav, at),
        };
        let usual_depth = |at: (u8, u32)| if stencil_at(at) { None } else { entry(ResourceType::Srv, at) };
        // (`VICTORY_AMBIENT_DEPTH_PLANE=1`: the depth plane's own place first,
        // if it holds a depth of the image's size.)
        let depth_plane = || {
            let size = image.as_ref().map(|(d, _)| (d.Width, d.Height));
            (crate::fallback::depth_plane_first() && !stencil_at(crate::fallback::DEPTH_PLANE))
                .then(|| entry(ResourceType::Srv, crate::fallback::DEPTH_PLANE))
                .flatten()
                .filter(|(d, _)| depth_like(d) && size == Some((d.Width, d.Height)))
        };
        // The picture's depth where our own stand-in (`crate::ambient::DEPTH`, (0,688): the depth
        // plane of the depth-stencil target) reads it, of the image's size; no format asked (our host
        // textures are not always of a depth format; Flamingo's (0,464) is the stencil plane here).
        let ours_depth = || {
            let size = image.as_ref().map(|(d, _)| (d.Width, d.Height));
            (!stencil_at(crate::ambient::DEPTH))
                .then(|| entry(ResourceType::Srv, crate::ambient::DEPTH))
                .flatten()
                .filter(|(d, _)| d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D && size == Some((d.Width, d.Height)))
        };
        let wide_depth = |d: &D3D12_RESOURCE_DESC| {
            use windows::Win32::Graphics::Dxgi::Common::{
                DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_D32_FLOAT_S8X24_UINT, DXGI_FORMAT_R32_TYPELESS,
                DXGI_FORMAT_R32G8X24_TYPELESS,
            };
            matches!(
                d.Format,
                DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT
            )
        };
        let depth = match role {
            Role::Resolve => ours_depth().or_else(depth_plane).or_else(|| usual_depth(DEPTH)).or_else(|| {
                let size = image.as_ref().map(|(d, _)| (d.Width, d.Height));
                scan(ResourceType::Srv, &|d| depth_like(d) && size == Some((d.Width, d.Height)))
            }),
            Role::Miss if miss_clamp => None,
            Role::Miss => usual_depth(MISS_DEPTH)
                .filter(|(d, _)| {
                    image.as_ref().is_some_and(|(i, _)| {
                        d.Width.abs_diff(i.Width * 2) <= 1 && u64::from(d.Height).abs_diff(u64::from(i.Height) * 2) <= 1
                    })
                })
                .or_else(|| {
                    // The picture's depth: twice the rays' image each way.
                    let half = image.as_ref().map(|(d, _)| (d.Width, d.Height));
                    scan(ResourceType::Srv, &|d| {
                        depth_like(d)
                            && wide_depth(d)
                            && half.is_some_and(|(w, h)| {
                                d.Width.abs_diff(w * 2) <= 1 && u64::from(d.Height).abs_diff(u64::from(h) * 2) <= 1
                            })
                    })
                })
                .or_else(|| {
                    // In cutscenes the miss program's own places hold no depth of the picture; the
                    // picture's depth is still in the frame's table, at a place this program does
                    // not read: every place of that table, a 32-bit depth with stencil first, then
                    // any 32-bit depth of that size.
                    use windows::Win32::Graphics::Dxgi::Common::{
                        DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_D32_FLOAT_S8X24_UINT, DXGI_FORMAT_R32_TYPELESS,
                        DXGI_FORMAT_R32G8X24_TYPELESS,
                    };
                    let (w, h) = image.as_ref().map(|(d, _)| (d.Width, d.Height))?;
                    let Some(Root::Table(table)) = self.roots_ref(true).first() else { return None };
                    let start = match self.ambient_tables.iter().find(|m| m.0 == 0) {
                        Some(m) => m.1,
                        None => self.user_value(true, 0, RootType::Table, 0),
                    };
                    let mut plain = None;
                    for offset in (0..1600u32).step_by(8) {
                        let Some(view) = crate::descriptor::view(table + u64::from(offset) * 4) else { continue };
                        if stencil_view(Some(view.clone())) {
                            continue;
                        }
                        let view = crate::descriptor::host::placed_texture(&view).unwrap_or(view);
                        let View::Shader(resource, _) = view else { continue };
                        let Some(host) = crate::resource::host_resource(resource as This) else { continue };
                        // SAFETY: a live resource.
                        let d = unsafe { host.GetDesc() };
                        let fits = d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
                            && d.Width.abs_diff(w * 2) <= 1
                            && u64::from(d.Height).abs_diff(u64::from(h) * 2) <= 1;
                        if !fits {
                            continue;
                        }
                        let found = (d, heap.gpu_handle((start + offset * 4) / 32));
                        match d.Format {
                            DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => return Some(found),
                            DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_D32_FLOAT if plain.is_none() => plain = Some(found),
                            _ => {}
                        }
                    }
                    plain
                }),
            Role::Radiance | Role::Air | Role::ProbeMiss | Role::Hit => image,
        };
        // The clamp goes on without depth: its own image's size stands in.
        let depth = match (depth, miss_clamp) {
            (Some(depth), _) => Some(Some(depth)),
            (None, true) => Some(None),
            (None, false) => None,
        };
        let (Some((of, image)), Some(depth)) = (image, depth) else {
            told(role, if image.is_none() { "left: its image not found in its tables" } else { "left: no depth found" });
            if role == Role::Miss {
                crate::fallback::note_miss(MissNote::NotReady);
            }
            return false;
        };
        let (seen, depth) = match depth {
            Some((seen, depth)) => (seen, Some(depth)),
            None => (of, None),
        };
        // (R32_UINT holding R9G9B9E5; R11G11B10_FLOAT.)
        let format = if role == Role::Resolve { 42 } else { 26 };
        let volume = of.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D;
        // The miss program's image is of half the picture's size, its depth
        // (32-bit) of the whole.
        let sizes = match role {
            Role::Miss if miss_clamp => true,
            Role::Miss => {
                use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_FLOAT;
                (wide_depth(&seen) || seen.Format == DXGI_FORMAT_R32_FLOAT)
                    && seen.Width >= of.Width
                    && seen.Height >= of.Height
                    && seen.Width <= of.Width * 4
            }
            _ => (seen.Width, seen.Height) == (of.Width, of.Height),
        };
        if of.Format.0 != format || !sizes || volume != (role == Role::Air) {
            told(role, "left: another image (format, size or dimension) than expected");
            tracing::debug!(?role, format = of.Format.0, w = of.Width, h = of.Height, dw = seen.Width, dh = seen.Height, "fallback lighting: another image");
            if role == Role::Miss {
                crate::fallback::note_miss(MissNote::NotReady);
            }
            return false;
        }
        let ran = crate::fallback::after(list, role, &Views {
            image,
            depth,
            size: [of.Width as u32, of.Height],
            slices: u32::from(of.DepthOrArraySize),
            depth_size: [seen.Width as u32, seen.Height],
            clamp: miss_clamp,
        });
        told(role, if ran { "ran" } else { "its pass did not run (fallback::after)" });
        if ran && role == Role::Miss {
            crate::fallback::note_miss(MissNote::Ran(layer, mode));
        }
        ran
    }

    /// The miss program's first root constant (which surfaces its rays are
    /// of); `u32::MAX` if it reads none.
    fn fb_miss_layer(&self, p: &HostPipeline) -> u32 {
        p.stages
            .first()
            .and_then(|s| {
                s.translated()
                    .used
                    .iter()
                    .find(|u| u.root == RootType::Constants)
                    .and_then(|u| match self.roots_ref(true).get(usize::from(u.slot)) {
                        Some(Root::Constants(c)) => c.first().copied(),
                        _ => None,
                    })
            })
            .unwrap_or(u32::MAX)
    }
}

/// Whether a view is of a depth-stencil texture's stencil plane (formats
/// X32_TYPELESS_G8X24_UINT, X24_TYPELESS_G8_UINT, or a 2D view of plane 1).
/// (Word 6 of a 2D view's record is its plane.)
fn stencil_view(view: Option<View>) -> bool {
    let view = view.map(|v| crate::descriptor::host::placed_texture(&v).unwrap_or(v));
    match view {
        Some(View::Shader(_, Some(d))) => matches!(crate::resource::pc_format(d[0]), 22 | 47) || (d[1] == 4 && d[6] == 1),
        _ => false,
    }
}
