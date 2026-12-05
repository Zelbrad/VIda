//! `bindings.ini`: the keys and mouse buttons of the stand-in pad with
//! `VICTORY_KBM_GTA=1`. The file's format is Darner's
//! (codefloe.com/TrustNo1/Darner, GPL-3.0), plus a `[Driving]` section whose
//! keys count instead of their on-foot ones while the player drives.
//!
//! The file is `VICTORY_BINDINGS`, else `bindings.ini` beside the exe; a
//! missing one is written with [`DEFAULT`]. It is read once, at the start.

use std::path::PathBuf;
use std::sync::LazyLock;

use super::{A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP, VIEW, X, Y};
use super::PadState;

/// GTA PC keys on the console's pad buttons (the title's own prompts name
/// the pad buttons).
pub(super) const DEFAULT: &str = "\
# VIda key bindings (VICTORY_KBM_GTA=1). Edit while the game is closed.
# Delete this file to get the defaults back.
# Each line: <pad button or axis> = <keys>, several keys separated by commas.
# Keys: A-Z, 0-9, Space, Enter, Tab, Backspace, Esc, Shift, Ctrl, Alt
# (or LShift, RShift, LCtrl, RCtrl, LAlt, RAlt), CapsLock, Up, Down, Left,
# Right, Insert, Delete, Home, End, PageUp, PageDown, F3-F12,
# Mouse1 (left), Mouse2 (right), Mouse3 (middle), Mouse4, Mouse5,
# WheelUp, WheelDown (one short press per notch),
# or a Windows virtual key code such as 0xA2.
# The mouse is captured and turns the camera while you play; menus and the
# map free it. F2 or ~ turn the capture off and on.
# The wheel cycles the items of the slot picked in the weapon wheel (hold Tab).
# Sensitivity multiplies mouse look (VICTORY_MOUSE_SENS, when set, wins).
Sensitivity = 1.0

# Left stick. While driving, MoveUp also presses RT (gas) and MoveDown LT (brake / reverse).
MoveUp = W
MoveDown = S
MoveLeft = A
MoveRight = D
# Right stick from keys (the mouse looks too).
LookUp = I
LookDown = K
LookLeft = J
LookRight = L

RT = Mouse1
LT = Mouse2
# GTA VI's pad: A jumps, the left stick's click sprints, the right stick's
# click crouches.
# A: jump / climb, confirm
A = Space, Enter
# B: reload / melee, back
B = R, Backspace
X = X
# Y: get in / out of a vehicle
Y = F
# LB: weapon wheel
LB = Tab
# RB: cover
RB = Q
# L3: sprint
LS = Shift
# R3: crouch
RS = Ctrl, C, Mouse3, H
Menu = Esc, P
# View: camera
View = V
# D-pad up: phone
DpadUp = Up, M
# D-pad down: map / character wheel
DpadDown = Down, Z
DpadLeft = Left, G
# D-pad right: interact / talk
DpadRight = Right, E

# While driving, these keys count instead of their on-foot buttons.
[Driving]
# RB: handbrake
RB = Space
# L3: horn
LS = E
";

/// The mouse wheel as two keys no keyboard has: each notch a short press.
pub(super) const WHEEL_UP: u8 = 0x0E;
pub(super) const WHEEL_DOWN: u8 = 0x0F;

const BUTTONS: &[(&str, u32)] = &[
    ("A", A),
    ("B", B),
    ("X", X),
    ("Y", Y),
    ("LB", LEFT_SHOULDER),
    ("RB", RIGHT_SHOULDER),
    ("LS", LEFT_STICK),
    ("RS", RIGHT_STICK),
    ("Menu", MENU),
    ("View", VIEW),
    ("DpadUp", UP),
    ("DpadDown", DOWN),
    ("DpadLeft", LEFT),
    ("DpadRight", RIGHT),
];

/// Axes, in this order in [`Bindings::axes`].
const AXES: [&str; 10] =
    ["LT", "RT", "MoveLeft", "MoveRight", "MoveDown", "MoveUp", "LookLeft", "LookRight", "LookDown", "LookUp"];

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Bindings {
    /// (virtual key, button) on foot.
    pub buttons: Vec<(u8, u32)>,
    /// Keys of each of [`AXES`].
    pub axes: [Vec<u8>; 10],
    /// (virtual key, button) while driving, in place of those keys' on-foot buttons.
    pub driving: Vec<(u8, u32)>,
    pub sensitivity: Option<f32>,
}

fn key(name: &str) -> Option<u8> {
    let name = name.trim();
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0].to_ascii_uppercase());
    }
    if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
        return u8::from_str_radix(hex, 16).ok().filter(|&vk| vk != 0);
    }
    let upper = name.to_ascii_uppercase();
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) {
        // F1 is the overlay's menu, F2 the mouse lock.
        return (3..=12).contains(&n).then(|| 0x6F + n);
    }
    Some(match upper.as_str() {
        "MOUSE1" => 0x01,
        "MOUSE2" => 0x02,
        "MOUSE3" => 0x04,
        "MOUSE4" => 0x05,
        "MOUSE5" => 0x06,
        "WHEELUP" => WHEEL_UP,
        "WHEELDOWN" => WHEEL_DOWN,
        "BACKSPACE" | "BACK" => 0x08,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "SHIFT" => 0x10,
        "CTRL" | "CONTROL" => 0x11,
        "ALT" => 0x12,
        "CAPSLOCK" => 0x14,
        "ESC" | "ESCAPE" => 0x1B,
        "SPACE" => 0x20,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "INSERT" => 0x2D,
        "DELETE" => 0x2E,
        "LSHIFT" => 0xA0,
        "RSHIFT" => 0xA1,
        "LCTRL" => 0xA2,
        "RCTRL" => 0xA3,
        "LALT" => 0xA4,
        "RALT" => 0xA5,
        _ => return None,
    })
}

/// Whether held key `held` is the key a binding names: the same key, or the
/// left or right one of plain Shift, Ctrl or Alt (keys are read left and right).
pub(super) fn same_key(bound: u8, held: u8) -> bool {
    bound == held || matches!((bound, held), (0x10, 0xA0 | 0xA1) | (0x11, 0xA2 | 0xA3) | (0x12, 0xA4 | 0xA5))
}

/// The file's bindings, and one line of complaint per line not understood
/// (those lines are skipped; the rest still count).
pub(super) fn parse(text: &str) -> (Bindings, Vec<String>) {
    let mut b = Bindings::default();
    let mut bad = Vec::new();
    let mut driving = false;
    for (n, line) in text.lines().enumerate() {
        let line = line.split(['#', ';']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            match line[1..line.len() - 1].trim().to_ascii_lowercase().as_str() {
                "driving" => driving = true,
                "" | "foot" | "onfoot" | "on foot" => driving = false,
                other => {
                    bad.push(format!("line {}: unknown section [{other}]", n + 1));
                    driving = false;
                }
            }
            continue;
        }
        let Some((name, keys)) = line.split_once('=') else {
            bad.push(format!("line {}: no '='", n + 1));
            continue;
        };
        let name = name.trim();
        if name.eq_ignore_ascii_case("Sensitivity") {
            match keys.trim().parse::<f32>() {
                Ok(v) if v.is_finite() && v > 0.0 => b.sensitivity = Some(v),
                _ => bad.push(format!("line {}: Sensitivity {:?} is not a number above 0", n + 1, keys.trim())),
            }
            continue;
        }
        let mut vks = Vec::new();
        for k in keys.split(',').map(str::trim).filter(|k| !k.is_empty()) {
            match key(k) {
                Some(vk) => vks.push(vk),
                None => bad.push(format!("line {}: unknown key {k:?}", n + 1)),
            }
        }
        if let Some(&(_, bit)) = BUTTONS.iter().find(|(b, _)| b.eq_ignore_ascii_case(name)) {
            let list = if driving { &mut b.driving } else { &mut b.buttons };
            list.extend(vks.into_iter().map(|vk| (vk, bit)));
        } else if let Some(i) = AXES.iter().position(|a| a.eq_ignore_ascii_case(name)) {
            if driving {
                bad.push(format!("line {}: {name} is an axis; [Driving] takes buttons only", n + 1));
            } else {
                b.axes[i].extend(vks);
            }
        } else {
            bad.push(format!("line {}: unknown button or axis {name:?}", n + 1));
        }
    }
    (b, bad)
}

impl Bindings {
    /// The pad from the keys `held` says are down. `driving`: the
    /// `[Driving]` keys count in place of their on-foot buttons, and the move
    /// keys up and down press the right and left triggers instead of the stick.
    pub(super) fn pad(&self, held: impl Fn(u8) -> bool, driving: bool) -> PadState {
        let in_drive = |vk: u8| self.driving.iter().any(|&(d, _)| same_key(d, vk) || same_key(vk, d));
        let mut buttons = self
            .buttons
            .iter()
            .filter(|&&(vk, _)| !(driving && in_drive(vk)) && held(vk))
            .fold(0, |all, &(_, bit)| all | bit);
        if driving {
            buttons = self.driving.iter().filter(|&&(vk, _)| held(vk)).fold(buttons, |all, &(_, bit)| all | bit);
        }
        let axis = |i: usize| -> f32 { if self.axes[i].iter().any(|&vk| held(vk)) { 1.0 } else { 0.0 } };
        let (lt, rt, down, up) = (axis(0), axis(1), axis(4), axis(5));
        let (left_trigger, right_trigger, left_y) =
            if driving { (lt.max(down), rt.max(up), 0.0) } else { (lt, rt, up - down) };
        PadState {
            buttons,
            left_trigger,
            right_trigger,
            left_x: axis(3) - axis(2),
            left_y,
            right_x: axis(7) - axis(6),
            right_y: axis(9) - axis(8),
        }
    }
}

#[cfg_attr(test, allow(dead_code))]
fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VICTORY_BINDINGS").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    Some(std::env::current_exe().ok()?.parent()?.join("bindings.ini"))
}

/// The bindings in use: the file's, or [`DEFAULT`] (written as the file when
/// there is none).
#[cfg_attr(test, allow(dead_code))]
pub(super) fn get() -> &'static Bindings {
    static BINDINGS: LazyLock<Bindings> = LazyLock::new(|| {
        let path = path();
        let text = match path.as_ref().map(std::fs::read_to_string) {
            Some(Ok(text)) => {
                tracing::info!(path = %path.as_ref().unwrap().display(), "key bindings read");
                text
            }
            Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                let path = path.as_ref().unwrap();
                match std::fs::write(path, DEFAULT.replace('\n', "\r\n")) {
                    Ok(()) => tracing::info!(path = %path.display(), "key bindings: default file written"),
                    Err(e) => tracing::warn!(path = %path.display(), error = %e, "key bindings: default file not written"),
                }
                DEFAULT.to_owned()
            }
            Some(Err(e)) => {
                tracing::warn!(error = %e, "key bindings not readable: defaults used");
                DEFAULT.to_owned()
            }
            None => DEFAULT.to_owned(),
        };
        let (b, bad) = parse(&text);
        for line in &bad {
            tracing::warn!("bindings.ini {line} (skipped)");
        }
        b
    });
    &BINDINGS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_reads_without_complaint() {
        let (b, bad) = parse(DEFAULT);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(b.sensitivity, Some(1.0));
        assert!(b.buttons.contains(&(b'C', RIGHT_STICK)));
        assert!(b.buttons.contains(&(0x20, A)));
        assert!(b.buttons.contains(&(0x11, RIGHT_STICK)));
        assert!(b.buttons.contains(&(0x10, LEFT_STICK)));
        assert!(b.buttons.contains(&(b'E', RIGHT)));
        assert_eq!(b.driving, vec![(0x20, RIGHT_SHOULDER), (b'E', LEFT_STICK)]);
        assert_eq!(b.axes[5], vec![b'W']);
        assert_eq!(b.axes[1], vec![0x01]);
    }

    #[test]
    fn driving_swaps_space_and_e_and_turns_w_s_into_the_triggers() {
        let (b, _) = parse(DEFAULT);
        let held = |keys: &'static [u8]| move |vk: u8| keys.iter().any(|&k| same_key(vk, k));
        let foot = b.pad(held(&[0x20, b'E', b'W']), false);
        assert_eq!(foot.buttons, A | RIGHT);
        assert_eq!((foot.left_y, foot.right_trigger), (1.0, 0.0));
        let car = b.pad(held(&[0x20, b'E', b'W']), true);
        assert_eq!(car.buttons, RIGHT_SHOULDER | LEFT_STICK);
        assert_eq!((car.left_y, car.right_trigger, car.left_trigger), (0.0, 1.0, 0.0));
        let brake = b.pad(held(&[b'S']), true);
        assert_eq!((brake.left_y, brake.left_trigger), (0.0, 1.0));
        // In the car Left Ctrl stays R3, Left Shift L3 (the horn).
        assert_eq!(b.pad(held(&[0xA2, 0xA0]), true).buttons, RIGHT_STICK | LEFT_STICK);
    }

    #[test]
    fn bad_lines_are_named_and_skipped() {
        let (b, bad) = parse("A = Space, Nope\nFoo = X\n[Driving]\nMoveUp = W\nB = R");
        assert_eq!(b.buttons, vec![(0x20, A)]);
        assert_eq!(b.driving, vec![(b'R', B)]);
        assert_eq!(bad.len(), 3, "{bad:?}");
    }
}
