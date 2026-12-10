//! `harness battle --ai`: how the enemy commander fought (plan M17). Per battle, the
//! doctrines it played (from when, and why), its reports by kind and the sectors they
//! named; then over every battle, how often each doctrine played, how often it changed,
//! and the share of each kind of report: whether it stays varied over a long battle.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use sim::ai::Report;
use sim::map::MapDef;

use crate::battle::Result;

/// A report's kind, as the timeline writes it.
fn kind(r: &Report) -> &'static str {
    match r {
        Report::Probing { .. } => "probing",
        Report::Massing { .. } => "massing",
        Report::Attacking { .. } => "attacking",
        Report::ReserveCommitted { .. } => "reserve",
        Report::Regrouping { .. } => "regrouping",
        Report::Avoiding { .. } => "avoiding",
        Report::Shifting { .. } => "shifting",
        Report::Exploiting { .. } => "exploiting",
        Report::Changing { .. } => "changing",
        Report::Column { .. } => "column",
        Report::Fixing { .. } => "fixing",
        Report::Bypassing { .. } => "bypassing",
        Report::Sieging { .. } => "sieging",
        Report::Infiltrating { .. } => "infiltrating",
    }
}

/// The sector a report names, if it names one.
fn sector(r: &Report) -> Option<sim::core::ids::SectorId> {
    match *r {
        Report::Probing { sector }
        | Report::Massing { sector, .. }
        | Report::Attacking { sector }
        | Report::ReserveCommitted { sector }
        | Report::Regrouping { sector }
        | Report::Avoiding { sector }
        | Report::Exploiting { sector }
        | Report::Fixing { sector }
        | Report::Bypassing { sector }
        | Report::Sieging { sector } => Some(sector),
        Report::Shifting { to, .. } => Some(to),
        Report::Infiltrating { through } => Some(through),
        Report::Changing { .. } | Report::Column { .. } => None,
    }
}

/// `played: Recon in force 0s (Plan) → Siege 312s (Artillery) · reports: massing 12, … ·
/// targets: Old town 7, …`
pub fn line(map: &MapDef, r: &Result) -> String {
    let played: Vec<String> = r
        .played
        .iter()
        .map(|(t, name, why)| format!("{name} {t}s ({why})"))
        .collect();
    let mut kinds: BTreeMap<&str, u32> = BTreeMap::new();
    let mut targets: BTreeMap<String, u32> = BTreeMap::new();
    for (_, report) in &r.reports {
        *kinds.entry(kind(report)).or_default() += 1;
        if let Some(s) = sector(report) {
            let name = map
                .sectors
                .get(usize::from(s.0))
                .map_or_else(|| format!("sector {}", s.0), |x| x.name.clone());
            *targets.entry(name).or_default() += 1;
        }
    }
    let mut targets: Vec<(String, u32)> = targets.into_iter().collect();
    targets.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let counted = |m: &mut dyn Iterator<Item = (String, u32)>| {
        m.map(|(k, n)| format!("{k} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "played: {} · reports: {} · targets: {}",
        if played.is_empty() {
            "nothing".into()
        } else {
            played.join(" → ")
        },
        counted(&mut kinds.into_iter().map(|(k, n)| (k.to_string(), n))),
        counted(&mut targets.into_iter())
    )
}

/// `doctrines: Siege 9, Feint 6, … · changes 3.2 a battle · reports: massing 31%, …`
#[allow(clippy::cast_precision_loss)] // counts are small
pub fn summary(results: &[Result]) -> String {
    let mut doctrines: BTreeMap<&str, u32> = BTreeMap::new();
    let mut kinds: BTreeMap<&str, u32> = BTreeMap::new();
    let mut changes = 0usize;
    for r in results {
        changes += r.played.len().saturating_sub(1);
        for (_, name, _) in &r.played {
            *doctrines.entry(name.as_str()).or_default() += 1;
        }
        for (_, report) in &r.reports {
            *kinds.entry(kind(report)).or_default() += 1;
        }
    }
    let mut doctrines: Vec<(&str, u32)> = doctrines.into_iter().collect();
    doctrines.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let all: u32 = kinds.values().sum();
    let mut out = String::from("ai: doctrines ");
    let _ = write!(
        out,
        "{}",
        doctrines
            .iter()
            .map(|(d, n)| format!("{d} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = write!(
        out,
        " · changes {:.1} a battle · reports ",
        changes as f64 / results.len().max(1) as f64
    );
    let _ = write!(
        out,
        "{}",
        kinds
            .iter()
            .map(|(k, n)| format!("{k} {:.0}%", f64::from(*n) * 100.0 / f64::from(all.max(1))))
            .collect::<Vec<_>>()
            .join(", ")
    );
    out
}
