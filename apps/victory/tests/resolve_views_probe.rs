//! Lists the views the title's reflection resolves read and write, to find
//! where the see-through surfaces' resolve (`CS_TemporalResolve1_Alpha`)
//! keeps its reflections and depth, as `crate::ambient` has them for the
//! opaque one (`REFLECTED`, `REFLECT_DEPTH`, `SKY_PROBE`).
//!
//! `VICTORY_PROBE_RPF=<shaders.rpf> VICTORY_PROBE_NAMES=<name,name,..>`, then
//! `cargo test -p victory --test resolve_views_probe -- --ignored --nocapture`.

use victory_shader::{Container, FourCC};

#[test]
#[ignore = "needs the title's shaders.rpf"]
fn resolve_views() {
    let rpf = std::env::var("VICTORY_PROBE_RPF").expect("VICTORY_PROBE_RPF");
    let names = std::env::var("VICTORY_PROBE_NAMES").expect("VICTORY_PROBE_NAMES");
    let bytes = std::fs::read(&rpf).expect("the archive");
    for record in victory_game::sgd5::records(&bytes) {
        let Some(name) = record.name.filter(|n| names.split(',').any(|w| n.contains(w.trim()))) else {
            continue;
        };
        let container = record.unpack().expect("unpacked");
        let c = Container::parse(&container).expect("a container");
        let part = c.part(FourCC::DXIL).or(c.part(FourCC::ACCC)).expect("a program");
        for p in victory_shader::native_programs(part.data).expect("programs") {
            println!("== {name} {:?}", p.stage);
            let mut used = p.used.clone();
            used.sort_by_key(|u| (u.slot, u.table_offset_dwords));
            for u in used {
                println!(
                    "  {:?} {:?} slot {} at {} (register {}, {} dwords)",
                    u.kind, u.root, u.slot, u.table_offset_dwords, u.lower_bound, u.dwords
                );
            }
        }
    }
}
