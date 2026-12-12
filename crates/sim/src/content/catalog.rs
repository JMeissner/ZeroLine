//! The catalog: display data for the client, built from the validated content, so the
//! client has one loader and one source of truth (architecture §4.5).

use serde::Serialize;

use crate::content::{
    AbilityLook, AmmoDef, ApproachDef, Calibre, ChannelDef, Content, CrewDef, Look, MobilityDef,
    Picks, ReachDef, Salvo, SalvoDef, StructureEffect, StructureKind, StructureShape,
    StructureShapeDef, TargetDef, TrajectoryDef, WeaponBlastDef,
};
use crate::core::clock::Duration;
use crate::core::math::Scalar;
use crate::core::math::Vec2;
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::mission::{CommanderKind, Mission};
use crate::objectives::{ScoreWeights, TierThresholds};
use crate::setup::Briefing;

/// Units, weapons, movement classes and structures in content order: a squad's `unit` in
/// the snapshot is an index into `units`, a shot's `weapon` an index into `weapons`, a
/// structure's `def` an index into `structures`. And the mission's rules.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Catalog {
    pub units: Vec<CatalogUnit>,
    pub weapons: Vec<CatalogWeapon>,
    pub movement_classes: Vec<CatalogClass>,
    pub structures: Vec<CatalogStructure>,
    /// In content order: a strike's `ability` is an index into it.
    pub abilities: Vec<CatalogAbility>,
    /// In content order (`air.json`): an aircraft record's `def` is an index into it.
    pub aircraft: Vec<CatalogAircraft>,
    /// The grid the snapshot's fog bits are on.
    pub sight_grid: SightGridInfo,
    pub mission: CatalogMission,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogStructure {
    pub id: String,
    pub name: String,
    /// Per piece for a fixed shape, per cell of length for a line.
    pub cost: u32,
    /// Its footprint in cells, unturned.
    pub shape: StructureShapeDef,
    pub effect: CatalogStructureEffect,
    /// The kinds of ground it may stand on (`"open"`, `"bridge"`, …).
    pub on: Vec<String>,
    /// The prep card's sentence.
    pub role: String,
    /// What engineers put into each cell of it during the assault, soldier-seconds; none if
    /// it can't be built then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<Scalar>,
    /// How far it sees for its side once it stands, m; none if it doesn't.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sight: Option<Scalar>,
    /// Its air search radar (plan M19), if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub radar: Option<crate::content::RadarDef>,
    /// What kind of base it is (plan M24): squads bought in the assault come from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub base: Option<crate::content::BaseDef>,
}

/// What a structure does, for the prep card.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum CatalogStructureEffect {
    /// Sandbags, a roadblock, a trench: hit points per piece, and how a blast runs along it
    /// (a trench).
    Ground {
        hp: Scalar,
        #[serde(skip_serializing_if = "Option::is_none")]
        channel: Option<ChannelDef>,
    },
    /// A minefield: how many mines, and the movement classes (indices into
    /// `movementClasses`) that set them off.
    Mines {
        charges: u32,
        #[serde(rename = "triggeredBy")]
        triggered_by: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogAbility {
    pub id: String,
    pub name: String,
    /// s.
    pub cooldown: Scalar,
    pub target: TargetDef,
    pub look: AbilityLook,
    /// Seconds from the cast to the first impact (or reveal).
    pub warning: Scalar,
    /// How many impacts it has (a plane's bombs are spread evenly over its line).
    pub impacts: u32,
    /// How long its reveal lasts, s (0: none). The enemy's drone circles this long.
    pub reveal_seconds: Scalar,
    /// How long its carriers circle over the target, s (0: they don't): a drone's or an
    /// AWACS's reveal, a patrol, a loiter at the longest (plan M21).
    pub station_seconds: Scalar,
    /// The buildings it's cast from (plan M15); none: anywhere, as its cooldown allows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assets: Option<CatalogAssets>,
    /// Where its strike comes from.
    pub approach: ApproachDef,
    /// The aircraft that fly it (plan M18), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carrier: Option<CatalogCarrier>,
}

/// The structures an ability is cast from, how far they reach and how often each fires.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogAssets {
    /// Indices into `structures`.
    pub structures: Vec<u16>,
    pub reach: ReachDef,
    pub ammo: AmmoDef,
}

/// A point at the map's edge a side's planes fly in from.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogAirEntry {
    pub name: String,
    /// m.
    pub at: Vec2,
}

/// One side's abilities in the mission.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogSideAbilities {
    /// Indices into `abilities`, in the bar's order (hotkeys 1–9).
    #[serde(rename = "use")]
    pub uses: Vec<u16>,
    /// Where its planes fly in from.
    pub air_entries: Vec<CatalogAirEntry>,
}

/// What the player may do in prep, and the attack that comes.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogMission {
    /// The side the player commands.
    pub player: Side,
    /// The prep budget at the start.
    pub budget: u32,
    /// Indices into the map's sectors: where the player may deploy and build.
    pub deploy: Vec<u16>,
    /// Indices into `units`: the units for sale.
    pub units: Vec<u16>,
    /// Indices into `structures`: the structures for sale.
    pub structures: Vec<u16>,
    /// The most of a structure for sale the player may have at once: `[index into
    /// structures, most]`, for those that have a limit.
    pub limits: Vec<(u16, u32)>,
    /// The most squads of a unit for sale the player may have standing: `[index into units,
    /// most]`, for those that have a limit.
    pub unit_limits: Vec<(u16, u32)>,
    /// The most squads of any unit the player may have standing to buy another in the assault.
    pub max_squads: u32,
    /// How many waves the attack has.
    pub waves: u32,
    /// Seconds between waves at momentum 0.
    pub wave_interval: Scalar,
    /// The name of the doctrine commanding the attack (`Steamroller`); none when the waves
    /// are scripted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doctrine: Option<String>,
    /// What each side may call in during the assault.
    pub abilities: PerSide<CatalogSideAbilities>,
    /// The mission's name and text; none for a debug battle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub briefing: Option<Briefing>,
    /// What wins and loses; none when the battle never ends on its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objective: Option<CatalogObjective>,
}

/// The mission's objective, as the client shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogObjective {
    /// `"holdTheLine"` or `"demolish"`.
    pub kind: String,
    /// s, from the assault's start.
    pub seconds: Scalar,
    /// Indices into the map's sectors: the ones that must not fall.
    pub keep: Vec<u16>,
    /// Indices into the map's destructibles: the bridges to blow (none for `holdTheLine`).
    pub bridges: Vec<u16>,
    pub score: CatalogScore,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogScore {
    pub per: ScoreWeights,
    pub tiers: TierThresholds,
}

/// The size of the sight grid: one fog bit per cell, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SightGridInfo {
    pub width: u32,
    pub height: u32,
    /// m.
    pub cell_size: Scalar,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogWeapon {
    pub id: String,
    pub name: String,
    /// m.
    pub range: Scalar,
    pub look: Look,
    /// Damage of one hit.
    pub damage: Scalar,
    /// Seconds between shots.
    pub interval: Scalar,
    /// The heaviest armor it hurts.
    pub penetration: u8,
    /// What it fires, which sets how much cover helps against it.
    pub calibre: Calibre,
    /// Suppression one shot adds (0–1).
    pub suppression: Scalar,
    /// Which squad it fires at first.
    pub picks: Picks,
    /// Where its shell bursts, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blast: Option<WeaponBlastDef>,
    /// How its rounds fly: straight, or lobbed (a mortar's, with its minimum range and flight).
    pub trajectory: TrajectoryDef,
    /// Seconds its soldier sets it up before it fires (0: it needn't).
    pub set_up: Scalar,
    /// Its salvo (rounds, then seconds to reload), if it fires in salvos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salvo: Option<SalvoDef>,
    /// What it fires at (plan M18): left out for the ground.
    #[serde(skip_serializing_if = "crate::content::TargetsDef::is_ground")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub targets: crate::content::TargetsDef,
    /// How it fires at aircraft, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub air: Option<crate::content::AirFireDef>,
}

/// One kind of aircraft (plan M18).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogAircraft {
    pub id: String,
    pub name: String,
    /// m/s.
    pub speed: Scalar,
    /// m.
    pub altitude: Scalar,
    pub health: Scalar,
    /// How long one shot down falls before it crashes, s (`air.json`'s `fall`).
    pub fall: Scalar,
    /// A plane, a missile spent on its impact (plan M20), or a helicopter (plan M22).
    pub airframe: crate::content::AirframeDef,
}

/// The aircraft an ability flies.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogCarrier {
    /// An index into `aircraft`.
    pub aircraft: u16,
    pub count: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogUnit {
    pub id: String,
    pub name: String,
    pub squad_size: u32,
    /// Body radius, m.
    pub radius: Scalar,
    /// Index into `movementClasses`.
    pub movement: u8,
    pub health: Scalar,
    pub armor: u8,
    /// m.
    pub sight: Scalar,
    /// Index into `weapons`.
    pub weapon: u16,
    /// Whether it can be ordered into a building.
    pub garrison: bool,
    /// Whether it can wire a bridge.
    pub wires: bool,
    /// Whether it can build structures during the assault.
    pub builds: bool,
    /// Whether it moves, or is placed facing a way and stays (with its arc and shield).
    pub mobility: MobilityDef,
    /// Who fires its weapon.
    pub crew: CrewDef,
    pub cost: u32,
    /// Seconds from one squad of it bought in the assault to the next (0: none).
    pub recruit_cooldown: Scalar,
    /// m/s on open ground.
    pub speed: Scalar,
    /// Morale losses are divided by it.
    pub nerve: Scalar,
    /// The prep card's words: what it's for, good against, beaten by.
    pub role: String,
    pub strong: Vec<String>,
    pub weak: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogClass {
    pub id: String,
    pub name: String,
}

impl Catalog {
    pub fn new(
        content: &Content,
        sight_grid: SightGridInfo,
        mission: &Mission,
        map: &Map,
    ) -> Catalog {
        Catalog {
            units: content
                .units()
                .map(|(_, u)| CatalogUnit {
                    id: u.id.clone(),
                    name: u.name.clone(),
                    squad_size: u.squad_size,
                    radius: u.radius,
                    movement: u.movement.0,
                    health: u.health,
                    armor: u.armor,
                    sight: u.sight,
                    weapon: u.weapon.0,
                    garrison: u.garrison,
                    wires: u.wires,
                    builds: u.builds,
                    mobility: u.mobility.def(),
                    crew: u.crew.def(),
                    cost: u.cost,
                    recruit_cooldown: u.recruit_cooldown.seconds(),
                    speed: u.speed,
                    nerve: u.nerve,
                    role: u.role.clone(),
                    strong: u.strong.clone(),
                    weak: u.weak.clone(),
                })
                .collect(),
            weapons: content.weapons().map(|(_, w)| catalog_weapon(w)).collect(),
            aircraft: content
                .aircraft_kinds()
                .map(|(_, k)| CatalogAircraft {
                    id: k.id.clone(),
                    name: k.name.clone(),
                    speed: k.speed,
                    altitude: k.altitude,
                    health: k.health,
                    fall: content.air().fall.seconds(),
                    airframe: k.airframe,
                })
                .collect(),
            movement_classes: content
                .classes()
                .map(|(_, c)| CatalogClass {
                    id: c.id.clone(),
                    name: c.name.clone(),
                })
                .collect(),
            structures: content
                .structures()
                .map(|(_, s)| catalog_structure(s))
                .collect(),
            abilities: content
                .abilities()
                .map(|(_, a)| catalog_ability(a))
                .collect(),
            sight_grid,
            mission: CatalogMission {
                player: mission.player,
                budget: mission.budget,
                deploy: mission.deploy_sectors.iter().map(|s| s.0).collect(),
                units: mission.units.iter().map(|u| u.0).collect(),
                structures: mission.structures.iter().map(|s| s.0).collect(),
                limits: mission
                    .limits
                    .iter()
                    .map(|&(s, most)| (s.0, most))
                    .collect(),
                unit_limits: mission
                    .unit_limits
                    .iter()
                    .map(|&(u, most)| (u.0, most))
                    .collect(),
                max_squads: mission.supplies.max_squads.get(mission.player),
                waves: u32::try_from(mission.waves.len()).unwrap_or(u32::MAX),
                wave_interval: mission.interval.seconds(),
                doctrine: doctrine_names(content, &mission.commander),
                abilities: PerSide {
                    defender: side_abilities(mission, map, Side::Defender),
                    attacker: side_abilities(mission, map, Side::Attacker),
                },
                briefing: mission.briefing.clone(),
                objective: mission.objective.as_ref().map(|o| CatalogObjective {
                    kind: o.kind.name().into(),
                    seconds: o.seconds.seconds(),
                    keep: o.keep.iter().map(|s| s.0).collect(),
                    bridges: o.kind.bridges().iter().map(|b| b.0).collect(),
                    score: CatalogScore {
                        per: o.score.per,
                        tiers: o.score.tiers,
                    },
                }),
            },
        }
    }
}

fn catalog_weapon(w: &crate::content::Weapon) -> CatalogWeapon {
    CatalogWeapon {
        id: w.id.clone(),
        name: w.name.clone(),
        range: w.range,
        look: w.look,
        damage: w.damage,
        interval: w.interval.seconds(),
        penetration: w.penetration,
        calibre: w.calibre,
        suppression: w.suppression,
        picks: w.picks,
        blast: w.blast,
        trajectory: w.trajectory.def(),
        set_up: w.set_up.seconds(),
        salvo: w.salvo.map(Salvo::def),
        targets: match w.targets {
            crate::content::Targets::Ground => crate::content::TargetsDef::Ground,
            crate::content::Targets::Air(_) => crate::content::TargetsDef::Air,
            crate::content::Targets::Both(_) => crate::content::TargetsDef::Both,
        },
        air: w.targets.air().map(|a| crate::content::AirFireDef {
            range: a.range,
            ceiling: a.ceiling,
            tracking: a.tracking,
            accuracy: a.accuracy,
            damage: a.damage,
            cued: a.cued.map(|range| crate::content::CuedDef { range }),
        }),
    }
}

fn catalog_ability(a: &crate::content::Ability) -> CatalogAbility {
    CatalogAbility {
        id: a.id.clone(),
        name: a.name.clone(),
        cooldown: a.cooldown.seconds(),
        target: a.target,
        look: a.look,
        warning: a.warning().seconds(),
        impacts: a.impacts(),
        reveal_seconds: a.reveal().seconds(),
        station_seconds: a
            .carrier
            .and(a.station())
            .map_or(0.0, |s| s.lasts.seconds()),
        assets: a.assets.as_ref().map(|s| CatalogAssets {
            structures: s.structures.iter().map(|k| k.0).collect(),
            reach: s.reach,
            ammo: s.ammo,
        }),
        approach: a.approach,
        carrier: a.carrier.map(|c| CatalogCarrier {
            aircraft: c.aircraft.0,
            count: c.count,
        }),
    }
}

fn catalog_structure(s: &StructureKind) -> CatalogStructure {
    CatalogStructure {
        id: s.id.clone(),
        name: s.name.clone(),
        cost: s.cost,
        shape: match s.shape {
            StructureShape::Fixed { width, height } => StructureShapeDef::Fixed { width, height },
            StructureShape::Line { length } => StructureShapeDef::Line { length },
        },
        effect: match s.effect {
            StructureEffect::Ground { hp, .. } => CatalogStructureEffect::Ground {
                hp,
                channel: s.channel().map(|c| ChannelDef {
                    reach: c.reach,
                    carry: c.carry,
                    turn: c.turn,
                }),
            },
            StructureEffect::Mines(m) => CatalogStructureEffect::Mines {
                charges: m.charges,
                triggered_by: m.triggered_by.iter().map(|c| c.0).collect(),
            },
        },
        on: s.allowed().map(|k| k.name().to_owned()).collect(),
        role: s.role.clone(),
        work: s.work.map(Duration::seconds),
        sight: s.sight,
        radar: s.radar.map(|range| crate::content::RadarDef { range }),
        base: s.base,
    }
}

/// The doctrines the commander plays, for the briefing: one name, a pool's names joined by
/// " / ", phases by ", then " (`None`: the waves are scripted).
fn doctrine_names(content: &Content, commander: &CommanderKind) -> Option<String> {
    let CommanderKind::Commanded(phases) = commander else {
        return None;
    };
    let phase = |p: &crate::mission::DoctrinePhase| {
        p.doctrines
            .iter()
            .map(|&d| content.doctrine(d).name.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    };
    Some(phases.iter().map(phase).collect::<Vec<_>>().join(", then "))
}

fn side_abilities(mission: &Mission, map: &Map, side: Side) -> CatalogSideAbilities {
    let a = mission.abilities.of(side);
    CatalogSideAbilities {
        uses: a.uses.iter().map(|u| u.0).collect(),
        air_entries: a
            .air_entries
            .iter()
            .filter_map(|&i| map.air_entries.get(i))
            .map(|e| CatalogAirEntry {
                name: e.name.clone(),
                at: e.at,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    #[test]
    fn lists_units_and_classes_in_content_order() {
        let grid = SightGridInfo {
            width: 160,
            height: 100,
            cell_size: 4.0,
        };
        let w = crate::testing::TestWorld::shipped()
            .prep(1500, crate::testing::rect(0, 0, 5, 5))
            .build();
        let catalog = Catalog::new(&shipped_content(), grid, &w.mission, &w.map);
        assert_eq!(catalog.units[0].name, "Rifle squad");
        assert_eq!(catalog.units[5].id, "apc");
        assert_eq!(catalog.units[5].movement, 1);
        assert_eq!(catalog.movement_classes[1].name, "Vehicle");
        let json = serde_json::to_value(&catalog).unwrap();
        assert_eq!(json["units"][0]["squadSize"], 10);
        assert_eq!(
            catalog.weapons[usize::from(catalog.units[1].weapon)].id,
            "mg"
        );
        assert_eq!(json["weapons"][4]["look"], "rocket");
        assert_eq!(json["sightGrid"]["cellSize"], 4.0);
        assert_eq!(json["units"][0]["garrison"], true);
        assert_eq!(json["units"][5]["garrison"], false);
        assert_eq!(json["units"][1]["cost"], 120);
        assert_eq!(json["structures"][0]["name"], "Sandbag position");
        assert_eq!(json["structures"][2]["effect"]["kind"], "mines");
        assert_eq!(json["structures"][2]["effect"]["charges"], 8);
        assert_eq!(json["structures"][0]["shape"]["kind"], "line");
        assert_eq!(json["structures"][0]["shape"]["length"]["default"], 4);
        assert_eq!(json["structures"][0]["cost"], 5);
        assert_eq!(
            json["units"][3]["role"],
            "Wire bridges so you can blow them."
        );
        assert_eq!(json["units"][2]["strong"][0], "Armor");
        assert_eq!(catalog.units[0].speed, 1.4);
        assert_eq!(json["weapons"][4]["penetration"], 2);
        assert_eq!(json["weapons"][6]["picks"], "valuable");
        assert_eq!(json["weapons"][7]["blast"]["scatter"], 10.0);
        assert_eq!(json["structures"][4]["effect"]["triggeredBy"][0], 1);
        assert_eq!(json["weapons"][0]["interval"], 2.5);
        assert_eq!(json["structures"][1]["on"][2], "bridge");
        assert_eq!(json["mission"]["budget"], 1500);
        assert_eq!(json["mission"]["player"], "defender");
        assert_eq!(json["mission"]["units"].as_array().unwrap().len(), 19);
        assert_eq!(json["units"][0]["mobility"]["kind"], "mobile");
        assert_eq!(json["units"][9]["mobility"]["arc"], 60.0);
        assert_eq!(json["units"][8]["crew"]["guns"], 1);
        assert_eq!(json["weapons"][0]["trajectory"]["kind"], "direct");
        assert_eq!(json["weapons"][8]["trajectory"]["minRange"], 40.0);
        assert_eq!(json["weapons"][8]["look"], "lob");
        assert_eq!(json["mission"]["waves"], 0);
        assert_eq!(json["mission"]["waveInterval"], 60.0);
        assert_eq!(json["mission"]["doctrine"], serde_json::Value::Null);
        assert_eq!(json["abilities"][0]["name"], "Artillery barrage");
        assert_eq!(json["abilities"][0]["warning"], 8.0);
        assert_eq!(json["abilities"][0]["target"]["kind"], "area");
        assert_eq!(json["abilities"][2]["target"]["length"], 100.0);
        assert_eq!(json["abilities"][1]["look"], "drone");
        assert_eq!(json["abilities"][0]["impacts"], 16);
        assert_eq!(json["abilities"][0]["revealSeconds"], 0.0);
        assert_eq!(json["abilities"][1]["impacts"], 0);
        assert_eq!(json["abilities"][1]["revealSeconds"], 20.0);
        assert_eq!(
            json["mission"]["abilities"]["defender"]["use"],
            serde_json::json!([])
        );
        let w = crate::testing::TestWorld::shipped()
            .abilities(Side::Defender, &["air_strike", "recon_drone"])
            .build();
        let json = serde_json::to_value(Catalog::new(&shipped_content(), grid, &w.mission, &w.map))
            .unwrap();
        let d = &json["mission"]["abilities"]["defender"];
        assert_eq!(d["use"], serde_json::json!([2, 1]));
        let w = crate::testing::TestWorld::shipped()
            .doctrine("steamroller")
            .build();
        let catalog = Catalog::new(&shipped_content(), grid, &w.mission, &w.map);
        assert_eq!(catalog.mission.doctrine.as_deref(), Some("Steamroller"));
    }
}
