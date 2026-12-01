//! The HUD as the MTrav0 build (Next) draws it (`VICTORY_PANEL_STYLE`, the
//! default; `revictory`: ReVIctory's egui HUD, [`super::ui::hud`]): a dark box
//! in the upper left corner with the frame rate large and coloured, a bar
//! graph of the recent frame times, and rows for the card, its memory by
//! kind, the processor with a bar per core, the run's memory and the PC's
//! commit. Painted in a 5x7 dot font into an image (Next's `host/panel.rs`,
//! copied as it is) from the overlay's own numbers ([`Stats`]), and shown by
//! the overlay as a texture at its own pixel size, so it goes wherever the
//! overlay goes (frame generation's UI layer too), beside the menu.

use std::sync::Mutex;

use super::ui::Stats;

const GLYPH: (u32, u32) = (5, 7);

const BASE_W: u32 = 540;
const BASE_H: u32 = 334;

const HISTORY: usize = 172;

// Palette (sRGB 0..255).
const BG: [u8; 3] = [18, 20, 25];
const BORDER: [u8; 3] = [56, 62, 74];
const GRAPH_BG: [u8; 3] = [11, 13, 17];
const GRAPH_GRID: [u8; 3] = [44, 48, 58];
const GRAPH_FLOOR: [u8; 3] = [112, 62, 34];
const BAR_BG: [u8; 3] = [34, 38, 46];
const BAR_FILL_LO: [u8; 3] = [88, 212, 232];
const BAR_FILL_HI: [u8; 3] = [116, 178, 252];
const LABEL: [u8; 3] = [108, 178, 252];
const WHITE: [u8; 3] = [240, 243, 248];
const MUTED: [u8; 3] = [170, 178, 192];
const SEP: [u8; 3] = [96, 104, 118];
const GREEN: [u8; 3] = [138, 236, 72];
const YELLOW: [u8; 3] = [245, 208, 66];
const ORANGE: [u8; 3] = [246, 134, 54];
const RED: [u8; 3] = [242, 76, 66];

/// Seven rows of five dots, the leftmost the highest bit.
#[rustfmt::skip]
const fn glyph(c: u8) -> [u8; 7] {
    match c {
        b'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        b'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        b'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        b'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        b'5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        b'6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        b'7' => [0b11111, 0b00001, 0b00010, 0b00010, 0b00100, 0b00100, 0b00100],
        b'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        b'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        b'A' => [0b00100, 0b01010, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        b'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        b'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111],
        b'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        b'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        b'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        b'G' => [0b01111, 0b10000, 0b10000, 0b10011, 0b10001, 0b10001, 0b01111],
        b'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        b'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        b'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        b'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        b'N' => [0b10001, 0b11001, 0b11001, 0b10101, 0b10011, 0b10011, 0b10001],
        b'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        b'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        b'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        b'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        b'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        b'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        b'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        b'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        b'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        b'.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        b'/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        b'-' => [0, 0, 0, 0b11111, 0, 0, 0],
        b'|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        b':' => [0, 0b00100, 0b00100, 0, 0b00100, 0b00100, 0],
        b' ' => [0; 7],
        _ => [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    }
}

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<[u8; 3]>,
}

impl Canvas {
    fn new(w: u32, h: u32, fill: [u8; 3]) -> Canvas {
        Canvas { w: w as usize, h: h as usize, rgb: vec![fill; (w * h) as usize] }
    }

    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, color: [u8; 3]) {
        let x1 = (x + w).min(self.w as u32) as usize;
        let y1 = (y + h).min(self.h as u32) as usize;
        for yy in (y as usize).min(y1)..y1 {
            self.rgb[yy * self.w + (x as usize).min(x1)..yy * self.w + x1].fill(color);
        }
    }

    fn border(&mut self, x: u32, y: u32, w: u32, h: u32, color: [u8; 3]) {
        if w == 0 || h == 0 {
            return;
        }
        self.rect(x, y, w, 1, color);
        self.rect(x, y + h - 1, w, 1, color);
        self.rect(x, y, 1, h, color);
        self.rect(x + w - 1, y, 1, h, color);
    }

    /// Draws `text` at `(x, y)` with integer glyph pixel size `px` (`2` => 10x14).
    /// Returns the ending `x` coordinate.
    fn text(&mut self, mut x: u32, y: u32, px: u32, color: [u8; 3], text: &str) -> u32 {
        let step = (GLYPH.0 + 1) * px;
        for ch in text.bytes() {
            let bits = glyph(ch.to_ascii_uppercase());
            for (row, &mask) in bits.iter().enumerate() {
                if mask == 0 {
                    continue;
                }
                for col in 0..GLYPH.0 {
                    if (mask >> (GLYPH.0 - 1 - col)) & 1 != 0 {
                        self.rect(x + col * px, y + row as u32 * px, px, px, color);
                    }
                }
            }
            x += step;
        }
        x
    }

    /// Draws `text` with `|` separators rendered in `SEP`.
    fn text_sep(&mut self, mut x: u32, y: u32, px: u32, color: [u8; 3], text: &str) -> u32 {
        for (i, part) in text.split('|').enumerate() {
            if i > 0 {
                x = self.text(x, y, px, SEP, "|");
            }
            x = self.text(x, y, px, color, part);
        }
        x
    }
}

/// Whether the HUD is this one (`VICTORY_PANEL_STYLE`: unset or `classic`;
/// `revictory` for ReVIctory's).
pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("VICTORY_PANEL_STYLE").map_or(true, |v| !v.trim().eq_ignore_ascii_case("revictory"))
    })
}

/// Integer scale for the picture's height in pixels: 1x up to 1440p, 2x at 4K.
fn scale(height: f32) -> u32 {
    if height >= 1800.0 { 2 } else { 1 }
}

/// What the box shows.
struct Snapshot {
    fps: f64,
    /// Frames presented, real and generated, while frame generation runs.
    presented_fps: Option<f64>,
    frame_ms: f64,
    gpu_ms: f64,
    gpu_pct: u32,
    submit_ms: f64,
    low1_fps: f64,
    max_ms: f64,
    draws: u64,
    dropped: u64,
    width: u32,
    height: u32,
    gpu_name: String,
    vram_used_gb: f64,
    vram_budget_gb: f64,
    vram_shared_gb: f64,
    vram_rt_gb: f64,
    vram_tex_gb: f64,
    vram_buf_gb: f64,
    vram_bvh_gb: f64,
    vram_oth_gb: f64,
    cpu_name: String,
    cpu_pct: f32,
    cores_pct: Vec<f32>,
    proc_ram_gb: f64,
    sys_ram_used_gb: f64,
    sys_ram_total_gb: f64,
    sys_commit_gb: f64,
    sys_commit_left_gb: f64,
    history_ms: Vec<f32>,
}

impl Snapshot {
    fn of(s: &Stats) -> Snapshot {
        let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
        let (used, budget) = s.vram_local.unwrap_or((0, 0));
        let [rt, tex, buf, bvh] = s.vram_parts;
        let skip = s.history.len().saturating_sub(HISTORY);
        Snapshot {
            fps: s.fps,
            presented_fps: s.generation.filter(|g| g.share > 0.0).map(|g| g.presented_fps),
            frame_ms: s.frame_ms,
            gpu_ms: s.card_ms,
            gpu_pct: s.card_busy.round().clamp(0.0, 100.0) as u32,
            submit_ms: s.submit_ms,
            low1_fps: s.low1_fps,
            max_ms: s.max_ms,
            draws: s.draws,
            dropped: s.dropped,
            width: s.size.0,
            height: s.size.1,
            gpu_name: s.gpu_name.clone(),
            vram_used_gb: gb(used),
            vram_budget_gb: gb(budget),
            vram_shared_gb: gb(s.vram_shared.unwrap_or(0)),
            vram_rt_gb: gb(rt),
            vram_tex_gb: gb(tex),
            vram_buf_gb: gb(buf),
            vram_bvh_gb: gb(bvh),
            vram_oth_gb: gb(s.vram_other.unwrap_or(0)),
            cpu_name: s.cpu_name.clone(),
            cpu_pct: s.cpu_pct,
            cores_pct: s.cores_pct.clone(),
            proc_ram_gb: gb(s.commit),
            sys_ram_used_gb: gb(s.ram_used),
            sys_ram_total_gb: gb(s.ram_total),
            sys_commit_gb: gb(s.commit_used),
            sys_commit_left_gb: gb(s.commit_total.saturating_sub(s.commit_used)),
            history_ms: s.history.iter().skip(skip).map(|h| h.1).collect(),
        }
    }
}

impl Canvas {
    /// The canvas `scale` times as large, as an image for the overlay.
    fn image(&self, scale: u32) -> egui::ColorImage {
        let s = scale.max(1) as usize;
        let (w, h) = (self.w * s, self.h * s);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let row = (y / s) * self.w;
            for x in 0..w {
                let [r, g, b] = self.rgb[row + x / s];
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba)
    }
}

/// The overlay's texture of the box, made again when the numbers change.
static TEXTURE: Mutex<Option<egui::TextureHandle>> = Mutex::new(None);

/// The HUD in the upper left corner, drawn from `stats`.
pub(crate) fn hud(ctx: &egui::Context, stats: &Stats) {
    let ppp = ctx.pixels_per_point().max(0.25);
    let scale = scale(ctx.content_rect().height() * ppp);
    let image = paint_hud(&Snapshot::of(stats)).image(scale);
    let size_px = image.size;
    let mut texture = TEXTURE.lock().unwrap_or_else(|e| e.into_inner());
    let handle = match texture.as_mut() {
        Some(handle) => {
            handle.set(image, egui::TextureOptions::NEAREST);
            handle
        }
        None => texture.insert(ctx.load_texture("victory classic hud", image, egui::TextureOptions::NEAREST)),
    };
    let size = egui::vec2(size_px[0] as f32 / ppp, size_px[1] as f32 / ppp);
    let id = handle.id();
    drop(texture);
    egui::Area::new(egui::Id::new("victory hud"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(12.0, 12.0))
        .interactable(false)
        .order(egui::Order::Background)
        .show(ctx, |ui| {
            ui.add(egui::Image::new(egui::load::SizedTexture::new(id, size)));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_is_painted_from_the_overlay_numbers() {
        let stats = Stats {
            fps: 13.0,
            frame_ms: 76.9,
            size: (3440, 1440),
            cores_pct: vec![50.0; 20],
            vram_local: Some((11 << 30, 12 << 30)),
            ..Stats::default()
        };
        let snap = Snapshot::of(&stats);
        assert_eq!((snap.width, snap.height), (3440, 1440));
        assert!(snap.presented_fps.is_none());
        let c = paint_hud(&snap);
        assert_eq!((c.w, c.h), (BASE_W as usize, BASE_H as usize));
        // Something besides the background was painted (text, border).
        assert!(c.rgb.iter().filter(|p| **p != BG).count() > 1000);
        let image = c.image(2);
        assert_eq!(image.size, [BASE_W as usize * 2, BASE_H as usize * 2]);
    }
}

fn fps_color(fps: f64) -> [u8; 3] {
    if fps >= 25.0 {
        GREEN
    } else if fps >= 14.0 {
        YELLOW
    } else {
        ORANGE
    }
}

fn frametime_color(ms: f32) -> [u8; 3] {
    if ms <= 38.0 {
        GREEN
    } else if ms <= 72.0 {
        YELLOW
    } else if ms <= 115.0 {
        ORANGE
    } else {
        RED
    }
}

fn trunc(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_owned() } else { s[..max].to_owned() }
}

/// Paints the full colour HUD canvas.
fn paint_hud(s: &Snapshot) -> Canvas {
    let mut c = Canvas::new(BASE_W, BASE_H, BG);
    c.border(0, 0, BASE_W, BASE_H, BORDER);

    // 1. Large coloured FPS header: the frames shown, twice those rendered
    // while frame generation puts one between each two (as the
    // fg-ui-layer-and-ram-opt build had it); the window's title says what
    // the proxy counted as shown.
    let fg = s.presented_fps.is_some();
    let shown_fps = s.presented_fps.unwrap_or(s.fps);
    let fps_str = format!("{:.0} FPS", shown_fps.round());
    c.text(14, 12, 4, fps_color(shown_fps), &fps_str);
    // Subtle FPS decimal & FG badge on the right of the header: the frames
    // rendered.
    let badge = if fg { format!("{:.1}X2 FG", s.fps) } else { format!("{:.1} FPS", s.fps) };
    c.text(BASE_W - 14 - badge.len() as u32 * 12, 24, 2, MUTED, &badge);

    // 2. Resolution | draws | GPU ms.
    let row2 = format!("{}X{} | {} DRAWS | GPU {:.1}MS", s.width, s.height, s.draws, s.gpu_ms);
    c.text_sep(14, 48, 2, WHITE, &trunc(&row2, 43));

    // 3. Frame | submit | 1% low | max.
    let row3 = format!(
        "FRAME {:.1} | SUB {:.1} | 1% {:.0} | MAX {:.0}",
        s.frame_ms, s.submit_ms, s.low1_fps, s.max_ms
    );
    c.text_sep(14, 68, 2, MUTED, &trunc(&row3, 43));

    // 4. Live frame-time sparkline graph.
    let (gx, gy, gw, gh) = (12u32, 90u32, BASE_W - 24, 76u32);
    c.rect(gx, gy, gw, gh, GRAPH_BG);
    c.border(gx, gy, gw, gh, BORDER);

    // Scale graph ceiling dynamically (min 100 ms, up to 200 ms if spikes exist).
    let peak = s.history_ms.iter().copied().fold(100.0f32, f32::max).min(220.0);
    let max_scale = if peak > 140.0 { 200.0 } else if peak > 90.0 { 133.0 } else { 100.0 };

    // Reference lines at 33 ms (30 FPS) and 66 ms (15 FPS).
    for &ref_ms in &[33.3f32, 66.7f32] {
        if ref_ms < max_scale {
            let ly = gy + gh - 2 - ((ref_ms / max_scale) * (gh - 4) as f32) as u32;
            c.rect(gx + 1, ly, gw - 2, 1, GRAPH_GRID);
            c.text(gx + 4, ly.saturating_sub(8), 1, MUTED, &format!("{:.0}", ref_ms));
        }
    }

    // Bars (3 px wide each, right-aligned so newest frame is on the right).
    let bar_w = 3u32;
    let slots = (gw - 4) / bar_w;
    let n = s.history_ms.len().min(slots as usize);
    let start_x = gx + gw - 2 - (n as u32) * bar_w;
    for (i, &ms) in s.history_ms[s.history_ms.len() - n..].iter().enumerate() {
        let frac = (ms / max_scale).clamp(0.02, 1.0);
        let h = ((frac * (gh - 4) as f32) as u32).max(2);
        let bx = start_x + i as u32 * bar_w;
        let by = gy + gh - 2 - h;
        let top_col = frametime_color(ms);
        // Warm base fill + crisp coloured cap/spike (matches reference style).
        let cap = h.min(if ms > 72.0 { h } else { 5 });
        if h > cap {
            c.rect(bx, by + cap, bar_w - 1, h - cap, GRAPH_FLOOR);
        }
        c.rect(bx, by, bar_w - 1, cap, top_col);
    }

    // 5. Hardware & memory rows.
    let val_x = 104u32;
    let max_chars = ((BASE_W - val_x - 10) / 12) as usize;

    // GPU
    c.text(14, 176, 2, LABEL, "GPU");
    let gpu_line = format!("{} {}%", trunc(&s.gpu_name, max_chars.saturating_sub(5)), s.gpu_pct);
    c.text(val_x, 176, 2, WHITE, &trunc(&gpu_line, max_chars));

    // VRAM
    c.text(14, 196, 2, LABEL, "VRAM");
    let vram_col = if s.vram_budget_gb > 0.0 && s.vram_used_gb / s.vram_budget_gb >= 0.92 {
        ORANGE
    } else {
        WHITE
    };
    let vram_line = format!(
        "{:.1}/{:.1} GB | SHR {:.1} GB",
        s.vram_used_gb, s.vram_budget_gb, s.vram_shared_gb
    );
    c.text_sep(val_x, 196, 2, vram_col, &trunc(&vram_line, max_chars));

    // VRAM breakdown (Render Targets | Textures/Pool | Card Buffers | BVH Arenas | Other/Driver)
    let vram_detail = format!(
        "RT {:.1} | TX {:.1} | BF {:.1} | BV {:.1} | O {:.1}",
        s.vram_rt_gb, s.vram_tex_gb, s.vram_buf_gb, s.vram_bvh_gb, s.vram_oth_gb
    );
    c.text_sep(14, 216, 2, MUTED, &trunc(&vram_detail, 43));

    // CPU + per-core bars
    c.text(14, 236, 2, LABEL, "CPU");
    let cpu_line = format!("{} {:.0}%", trunc(&s.cpu_name, max_chars.saturating_sub(5)), s.cpu_pct);
    c.text(val_x, 236, 2, WHITE, &trunc(&cpu_line, max_chars));

    let cores = s.cores_pct.len().clamp(1, 32);
    let area_w = BASE_W - val_x - 14;
    let gap = 2u32;
    let cw = ((area_w + gap) / cores as u32).saturating_sub(gap).max(4);
    let bar_h = 22u32;
    let bar_y = 256u32;
    for (i, &pct) in s.cores_pct.iter().take(cores).enumerate() {
        let bx = val_x + i as u32 * (cw + gap);
        c.rect(bx, bar_y, cw, bar_h, BAR_BG);
        let fh = ((pct / 100.0) * bar_h as f32).round() as u32;
        if fh > 0 {
            let fh = fh.min(bar_h);
            let col = if pct >= 85.0 { BAR_FILL_HI } else { BAR_FILL_LO };
            c.rect(bx, bar_y + bar_h - fh, cw, fh, col);
        }
    }

    // VICTORY
    c.text(14, 288, 2, LABEL, "VICTORY");
    let vic_line = format!("RAM {:.1} GB | DROP {}", s.proc_ram_gb, s.dropped);
    c.text_sep(val_x, 288, 2, WHITE, &trunc(&vic_line, max_chars));

    // RAM
    c.text(14, 308, 2, LABEL, "RAM");
    // What is left to commit is what ends a run on a PC of 32 GB: a list or
    // a texture the system refuses. Orange under 1.5 GB, red under 0.7.
    let ram_line = format!(
        "{:.1}/{:.1} | CMT {:.1} | LEFT {:.1}",
        s.sys_ram_used_gb, s.sys_ram_total_gb, s.sys_commit_gb, s.sys_commit_left_gb
    );
    let ram_col = match s.sys_commit_left_gb {
        left if left < 0.7 => RED,
        left if left < 1.5 => ORANGE,
        _ => WHITE,
    };
    c.text_sep(val_x, 308, 2, ram_col, &trunc(&ram_line, max_chars));

    c
}
