//! Generated waves (plan M17, the groundwork for endless mode): instead of listing its
//! waves, an attack may give `generate`. Wave `n` (from 0) has at least `start + grow × n`
//! soldiers, drawn squad by squad from `mix` by weight (a unit joins from its `fromWave`),
//! all coming in at the first of `from`, or at one of the others the commander picks. The
//! draw is seeded by `seed` and the wave's number alone, so a mission's waves are the same
//! every time, and each wave is checked like a listed one.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::rng::Rng;
use crate::setup::FieldError;
use crate::setup::attack::{MAX_WAVES, WaveDef, WaveGroupDef};

/// The rng stream of generated waves.
const STREAM: u64 = 0x5741_5645; // "WAVE"

/// How an attack's waves are generated.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GenerateDef {
    /// How many waves.
    pub waves: u32,
    /// The first wave's soldiers, at least.
    pub start: u32,
    /// How many more each wave after it has.
    pub grow: u32,
    /// The units, each with its weight in the draw.
    pub mix: Vec<MixDef>,
    /// Entry names: the waves come in at the first, or at one of the others the commander
    /// picks.
    pub from: Vec<String>,
    /// The draw's seed (0 by default).
    #[serde(default)]
    pub seed: u64,
}

/// One unit of the mix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MixDef {
    /// A unit `id` from `units.json`.
    pub unit: String,
    pub weight: u32,
    /// The first wave it comes in (1 by default: from the start).
    #[serde(default = "first")]
    pub from_wave: u32,
}

fn first() -> u32 {
    1
}

/// The waves `def` generates, checked as far as the mix goes (the waves are then checked
/// like listed ones).
pub fn expand(def: &GenerateDef, content: &Content) -> Result<Vec<WaveDef>, FieldError> {
    let field = |name: &str| format!("attack.generate.{name}");
    if def.waves == 0 || def.waves as usize > MAX_WAVES {
        return Err(FieldError::new(
            field("waves"),
            format!("must be between 1 and {MAX_WAVES}, got {}", def.waves),
        ));
    }
    if def.start == 0 {
        return Err(FieldError::new(field("start"), "must be at least 1"));
    }
    let Some((first, rest)) = def.from.split_first() else {
        return Err(FieldError::new(field("from"), "name at least one entry"));
    };
    let mut units = Vec::with_capacity(def.mix.len());
    for (i, m) in def.mix.iter().enumerate() {
        let at = |name: &str| field(&format!("mix[{i}].{name}"));
        let unit = content
            .unit_id(&m.unit)
            .ok_or_else(|| FieldError::new(at("unit"), format!("unknown unit \"{}\"", m.unit)))?;
        if m.weight == 0 {
            return Err(FieldError::new(at("weight"), "must be at least 1"));
        }
        if m.from_wave == 0 {
            return Err(FieldError::new(at("fromWave"), "waves count from 1"));
        }
        units.push((unit, m));
    }
    if !def.mix.iter().any(|m| m.from_wave <= 1) {
        return Err(FieldError::new(field("mix"), "no unit for the first wave"));
    }
    let waves = (0..def.waves)
        .map(|n| {
            let mut rng = Rng::new(def.seed ^ u64::from(n), STREAM);
            let open: Vec<_> = units.iter().filter(|(_, m)| m.from_wave <= n + 1).collect();
            let total: u32 = open.iter().map(|(_, m)| m.weight).sum();
            let wanted = def.start.saturating_add(def.grow.saturating_mul(n));
            let mut counts = vec![0u32; open.len()];
            let mut soldiers = 0u32;
            while soldiers < wanted {
                let mut roll = rng.below(total);
                let i = open
                    .iter()
                    .position(|(_, m)| {
                        if roll < m.weight {
                            true
                        } else {
                            roll -= m.weight;
                            false
                        }
                    })
                    .unwrap_or(0);
                counts[i] += 1;
                soldiers += content.unit(open[i].0).squad_size.max(1);
            }
            WaveDef {
                groups: open
                    .iter()
                    .zip(counts)
                    .filter(|(_, count)| *count > 0)
                    .map(|((_, m), count)| WaveGroupDef {
                        unit: m.unit.clone(),
                        count,
                        from: first.clone(),
                        or: rest.to_vec(),
                        order: None,
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(waves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    fn def() -> GenerateDef {
        GenerateDef {
            waves: 8,
            start: 30,
            grow: 20,
            mix: vec![
                MixDef {
                    unit: "rifle_squad".into(),
                    weight: 3,
                    from_wave: 1,
                },
                MixDef {
                    unit: "tank".into(),
                    weight: 1,
                    from_wave: 4,
                },
            ],
            from: vec!["East".into(), "North east".into()],
            seed: 7,
        }
    }

    #[test]
    fn each_wave_is_stronger_its_units_come_when_they_may_and_the_seed_decides() {
        let content = shipped_content();
        let waves = expand(&def(), &content).unwrap();
        assert_eq!(waves.len(), 8);
        let soldiers = |w: &WaveDef| -> u32 {
            w.groups
                .iter()
                .map(|g| g.count * content.unit(content.unit_id(&g.unit).unwrap()).squad_size)
                .sum()
        };
        for (n, w) in waves.iter().enumerate() {
            let n = u32::try_from(n).unwrap();
            assert!(soldiers(w) >= 30 + 20 * n, "wave {n}: {w:?}");
            if n < 3 {
                assert!(w.groups.iter().all(|g| g.unit == "rifle_squad"), "{w:?}");
            }
            for g in &w.groups {
                assert_eq!(
                    (g.from.as_str(), g.or.as_slice()),
                    ("East", &["North east".to_string()][..])
                );
            }
        }
        assert!(
            waves[3..]
                .iter()
                .any(|w| w.groups.iter().any(|g| g.unit == "tank"))
        );
        // The same seed, the same waves; another, others.
        assert_eq!(expand(&def(), &content).unwrap(), waves);
        let other = GenerateDef { seed: 8, ..def() };
        assert_ne!(expand(&other, &content).unwrap(), waves);
    }

    #[test]
    fn the_generator_is_checked() {
        let content = shipped_content();
        let error = |d: GenerateDef| {
            let e = expand(&d, &content).unwrap_err();
            format!("{}: {}", e.field, e.problem)
        };
        assert_eq!(
            error(GenerateDef { waves: 0, ..def() }),
            "attack.generate.waves: must be between 1 and 1000, got 0"
        );
        assert_eq!(
            error(GenerateDef {
                from: Vec::new(),
                ..def()
            }),
            "attack.generate.from: name at least one entry"
        );
        let mut late = def();
        late.mix.retain(|m| m.unit == "tank");
        assert_eq!(
            error(late),
            "attack.generate.mix: no unit for the first wave"
        );
        let mut unknown = def();
        unknown.mix[1].unit = "tnak".into();
        assert_eq!(
            error(unknown),
            "attack.generate.mix[1].unit: unknown unit \"tnak\""
        );
    }
}
