//! `harness mission describe`: a mission in words, for reading instead of playing: who holds
//! what, where the player deploys, what's for sale and what the budget buys, each wave with
//! its squads, soldiers, armour, entries and arrival, the objective and the score's tiers.

use std::fmt::Write;
use std::path::Path;

use sim::setup::{ObjectiveDef, SideAbilitiesDef};
use sim::{ContentDef, MapDef, MissionSetup, Start};

use super::{display, map_of};
use crate::hash::{load_content, load_json};

pub fn run(path: &Path, map: Option<&Path>, content: &Path) -> Result<bool, String> {
    let setup: MissionSetup = load_json(path)?;
    let map_file = map_of(map, path, content)?;
    let map: MapDef = load_json(&map_file)?;
    let def = load_content(content)?;
    print!("{}", describe(&display(path), &setup, &map, &def));
    Ok(true)
}

/// Seconds as `m:ss`.
fn clock(seconds: f32) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a mission's length
    let s = seconds.round().max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[allow(clippy::too_many_lines)] // one section after another
pub fn describe(file: &str, setup: &MissionSetup, map: &MapDef, content: &ContentDef) -> String {
    let mut out = String::new();
    let name = setup
        .briefing
        .as_ref()
        .map_or("(no briefing)", |b| b.name.as_str());
    let _ = writeln!(out, "{name}: {file} on {}", map.name);
    if let Some(b) = &setup.briefing {
        let _ = writeln!(out, "  \"{}\"", b.text);
    }
    let _ = writeln!(
        out,
        "\nthe player defends: {}",
        if matches!(setup.player, sim::forces::Side::Defender) {
            "yes"
        } else {
            "no, attacks"
        }
    );
    let p = |v: sim::core::math::Vec2| format!("({}, {})", v.x, v.y);
    let _ = writeln!(
        out,
        "homes: defender {}, attacker {}",
        p(setup.home.defender),
        p(setup.home.attacker)
    );
    let _ = writeln!(out, "defender holds: {}", list(&setup.territory.defender));
    let _ = writeln!(out, "attacker holds: {}", list(&setup.territory.attacker));
    let cost = |id: &str| content.units.iter().find(|u| u.id == id).map(|u| u.cost);
    match &setup.start {
        Start::Prep(prep) => {
            let _ = writeln!(
                out,
                "\nprep: budget {}, deploy in {}",
                prep.budget,
                list(&prep.deploy)
            );
            let units: Vec<String> = prep
                .units
                .iter()
                .map(|u| match (cost(u), prep.limits.get(u)) {
                    (Some(c), Some(most)) => format!("{u} {c} (at most {most})"),
                    (Some(c), None) => {
                        format!("{u} {c} ({} for the budget)", prep.budget / c.max(1))
                    }
                    (None, _) => format!("{u} (unknown)"),
                })
                .collect();
            let _ = writeln!(out, "  units: {}", list(&units));
            let structures: Vec<String> = prep
                .structures
                .iter()
                .map(|s| match prep.limits.get(s) {
                    Some(most) => format!("{s} (at most {most})"),
                    None => s.clone(),
                })
                .collect();
            let _ = writeln!(out, "  structures: {}", list(&structures));
            if !prep.defense.is_empty() {
                let _ = writeln!(
                    out,
                    "  placed before the start: {} squads, {} structures, {} zones",
                    prep.defense.squads.len(),
                    prep.defense.structures.len(),
                    prep.defense.zones.len()
                );
            }
        }
        Start::Assault { squads } => {
            let _ = writeln!(
                out,
                "\nno prep: {} groups placed, the assault from the start",
                squads.len()
            );
        }
    }
    supplies(&mut out, setup);
    waves(&mut out, setup, map, content);
    abilities(&mut out, "defender", setup.abilities.defender.as_ref());
    abilities(&mut out, "attacker", setup.abilities.attacker.as_ref());
    match &setup.objective {
        Some(ObjectiveDef::HoldTheLine { keep, seconds }) => {
            let _ = writeln!(
                out,
                "\nobjective: hold {} for {}",
                list(keep),
                clock(*seconds)
            );
        }
        Some(ObjectiveDef::Demolish {
            bridges,
            keep,
            seconds,
        }) => {
            let _ = writeln!(
                out,
                "\nobjective: blow {} within {}, keeping {}",
                list(bridges),
                clock(*seconds),
                list(keep)
            );
        }
        None => {
            let _ = writeln!(out, "\nno objective: the battle never ends on its own");
        }
    }
    if let Some(score) = &setup.score {
        let w = score.per;
        let t = score.tiers;
        let _ = writeln!(
            out,
            "score per: held {}, retaken {}, kept {}, Supplies {}, second left {}",
            w.held, w.retaken, w.kept, w.supplies, w.seconds_left
        );
        let _ = writeln!(
            out,
            "tiers: bronze any win, silver {}, gold {}, platinum {}, diamond {} (set them from harness battle --defense … --seeds 1..40)",
            t.silver, t.gold, t.platinum, t.diamond
        );
    }
    out
}

/// The command post, what kills pay and how many squads may stand.
fn supplies(out: &mut String, setup: &MissionSetup) {
    let post = setup.command_post.map_or_else(
        || "none".to_owned(),
        |p| format!("({}, {})", p.at.x, p.at.y),
    );
    let s = &setup.supplies;
    let _ = writeln!(
        out,
        "\ncommand post: {post}; a kill pays {} of the soldier's cost; at most {} squads of the defender's, {} of the attacker's; the attacker starts with {}",
        s.bounty, s.max_squads.defender, s.max_squads.attacker, s.attacker.start
    );
}

/// Who commands the attack: `doctrine steamroller`, `phases: … then a pool of …`.
fn commander(a: &sim::setup::Attack) -> String {
    match (&a.doctrine, a.phases.as_slice()) {
        (Some(d), _) => format!("doctrine {d}"),
        (None, []) => "scripted (no doctrine)".to_owned(),
        (None, phases) => {
            let phase = |p: &sim::setup::PhaseDef| {
                let names = p.doctrines.join(" / ");
                let pool = if p.doctrines.len() > 1 {
                    "a pool of "
                } else {
                    ""
                };
                match &p.until {
                    None => format!("{pool}{names}"),
                    Some(u) => format!("{pool}{names} until {u:?}"),
                }
            };
            format!(
                "phases: {}",
                phases.iter().map(phase).collect::<Vec<_>>().join(", then ")
            )
        }
    }
}

fn waves(out: &mut String, setup: &MissionSetup, map: &MapDef, content: &ContentDef) {
    let a = &setup.attack;
    let commander = commander(a);
    let _ = writeln!(
        out,
        "\nattack: {commander}, a wave every {} s at momentum 0",
        a.interval
    );
    let generated = a.generate.as_ref().and_then(|g| {
        let content = sim::content::Content::load(content).ok()?;
        let waves = sim::setup::generated_waves(g, &content).ok()?;
        let _ = writeln!(
            out,
            "  generated: {} waves from seed {}, at least {} soldiers and {} more each wave",
            g.waves, g.seed, g.start, g.grow
        );
        Some(waves)
    });
    let listed = generated.as_ref().unwrap_or(&a.waves);
    for (i, f) in a.fronts.iter().enumerate() {
        let sim::setup::OpensDef::Taken { sector } = &f.opens;
        let _ = writeln!(
            out,
            "  front {}: {}; its groups wait until the attacker takes {sector}",
            i + 1,
            list(&f.entries.iter().map(String::as_str).collect::<Vec<_>>())
        );
    }
    let unit = |id: &str| content.units.iter().find(|u| u.id == id);
    let mut used: Vec<&str> = Vec::new();
    let (mut squads_all, mut soldiers_all, mut armour_all) = (0, 0, 0);
    for (i, wave) in listed.iter().enumerate() {
        let (mut squads, mut soldiers, mut armour) = (0, 0, 0);
        let mut parts: Vec<String> = Vec::new();
        for g in &wave.groups {
            squads += g.count;
            if let Some(u) = unit(&g.unit) {
                let n = g.count * u.squad_size;
                soldiers += n;
                if u.armor > 0 {
                    armour += n;
                }
            }
            if !used.contains(&g.from.as_str()) {
                used.push(&g.from);
            }
            let or = if g.or.is_empty() {
                String::new()
            } else {
                format!(" (or {})", g.or.join(", "))
            };
            parts.push(format!("{} ×{} from {}{or}", g.unit, g.count, g.from));
        }
        #[allow(clippy::cast_precision_loss)] // a few waves
        let at = i as f32 * a.interval;
        let _ = writeln!(
            out,
            "  wave {} at {}: {squads} squads, {soldiers} soldiers, {armour} in armour: {}",
            i + 1,
            clock(at),
            parts.join(", ")
        );
        squads_all += squads;
        soldiers_all += soldiers;
        armour_all += armour;
    }
    let _ = writeln!(
        out,
        "  in all: {} waves, {squads_all} squads, {soldiers_all} soldiers, {armour_all} in armour",
        listed.len()
    );
    let unused: Vec<&str> = map
        .entries
        .iter()
        .map(|e| e.name.as_str())
        .filter(|e| !used.contains(e))
        .collect();
    let _ = writeln!(
        out,
        "entries used: {}; not used: {}",
        list(&used),
        list(&unused)
    );
}

fn abilities(out: &mut String, side: &str, a: Option<&SideAbilitiesDef>) {
    let Some(a) = a else {
        return;
    };
    let _ = writeln!(out, "{side} abilities: {}", list(&a.uses));
    if !a.assets.is_empty() {
        let names: Vec<&str> = a
            .assets
            .iter()
            .map(sim::setup::DefenseStructure::structure)
            .collect();
        let _ = writeln!(out, "  assets placed: {}", list(&names));
    }
    if !a.air_entries.is_empty() {
        let _ = writeln!(out, "  planes fly from: {}", list(&a.air_entries));
    }
}

/// `A, B, C`, or `none`.
fn list<T: AsRef<str>>(items: &[T]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(", ")
    }
}
