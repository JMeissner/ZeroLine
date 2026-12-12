//! Test helpers: `TestMap`, `TestContent` and `TestWorld` builders, grown by each milestone.

mod air;
mod content;
mod map;
mod parallel;

pub use air::{AirTick, board, fly_and_land, run_abilities};
pub use content::{TestContent, shipped_content, shipped_content_def, shipped_territory};
pub use map::{TestMap, two_axis};
pub use parallel::{in_parallel, seeds};

use crate::content::{Content, ContentDef};
use crate::core::clock::{Duration, Tick};
use crate::core::events::EventQueue;
use crate::core::grid::{Cell, Grid};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Agent, PerSide, Side, Squad, SquadOrder};
use crate::map::{CellArea, Map, MapDef};
use crate::mission::{
    CommandPost, CommanderKind, Mission, Phase, SideAbilities, SuppliesRules, Wave, WaveGroup,
};
use crate::movement::flow_fields;
use crate::objectives::{Objective, ObjectiveKind, ScoreRules, ScoreWeights, TierThresholds};
use crate::orders::Command;
use crate::output::TickOutput;
use crate::setup::{MissionSetup, SquadGroup};
use crate::world::World;

pub fn at(x: Scalar, y: Scalar) -> Vec2 {
    vec2(x, y)
}

/// Homes for tests that don't need them to be anywhere in particular.
pub const HOME: PerSide<Vec2> = PerSide {
    defender: Vec2 { x: 1.0, y: 1.0 },
    attacker: Vec2 { x: 3.0, y: 1.0 },
};

/// A territory where the defender holds every sector of `map` (for setups that don't care).
pub fn defender_holds_all(map: &MapDef) -> PerSide<Vec<String>> {
    PerSide {
        defender: map.sectors.iter().map(|s| s.name.clone()).collect(),
        attacker: Vec::new(),
    }
}

/// A cell rectangle: top-left cell and size.
pub fn rect(x: u32, y: u32, width: u32, height: u32) -> CellArea {
    CellArea {
        x,
        y,
        width,
        height,
    }
}

/// The demo scenario (`content/debug/river-crossing.json`).
pub fn river_crossing() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/debug/river-crossing.json"))
        .expect("river-crossing.json parses")
}

/// One attacking squad group that holds.
pub fn group(unit: &str, at: Vec2, count: u32) -> SquadGroup {
    SquadGroup {
        unit: unit.into(),
        side: Side::Attacker,
        at,
        count,
        order: SquadOrder::Hold,
    }
}

/// The shipped River town map (`content/maps/river-town.json`).
pub fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json"))
        .expect("river-town.json parses")
}

/// A test wave's groups: `(unit, count, order)`.
type WaveGroups = Vec<(String, u32, SquadOrder)>;

/// Builds a `World` by hand:
/// `TestWorld::new().squad("soldier", Side::Defender, SquadOrder::Hold, &[at(10.0, 10.0)]).build()`.
///
/// The default content has a foot unit `soldier` and a vehicle `jeep` (2 m/s, 1.5 m radius,
/// no cover search, can't garrison);
/// the default map is open, 25 × 25 cells of 2 m. The homes default to the middle of the
/// map's west edge (defender) and east edge (attacker). Every sector is the defender's
/// unless `territory` gives some to the attacker, so a test without territory sees M5's
/// rally behavior: the defender runs to its sector's rally point (sector A's is at the
/// middle of the west edge, `TestMap`) or home when that's contested, the attacker home.
/// No waves unless `waves` adds some, and nobody commands them unless `doctrine` says who.
/// The world starts in the assault with the defender as
/// the player, unless `prep` says otherwise.
pub struct TestWorld {
    map: TestMap,
    content: ContentDef,
    seed: u64,
    squads: Vec<(String, Side, SquadOrder, Vec<Vec2>)>,
    home: [Option<Vec2>; 2],
    /// Sector keys the attacker holds at the start.
    attacker_sectors: Vec<char>,
    /// The wave interval (s) and the waves: `(unit, count, order)` per group, all from the
    /// map's first entry.
    waves: Option<(Scalar, Vec<WaveGroups>)>,
    /// Budget and deployment area, for a world that starts in prep.
    prep: Option<(u32, CellArea)>,
    /// The doctrine commanding the attacker (by id), if any.
    doctrine: Option<String>,
    /// Per side: ability ids.
    abilities: Vec<(Side, Vec<String>)>,
    /// The objective: its kind, the keys of the sectors to keep, and the seconds.
    objective: Option<(ObjectiveKind, Vec<char>, Scalar)>,
    /// Structures standing from the start: `(structure id, side, top-left cell x, y)`.
    placed: Vec<(String, Side, u32, u32)>,
    /// The top-left cell of the player's command post, if it has one.
    command_post: Option<Cell>,
}

/// The score rules of test objectives: Decision 8's first guesses, tiers at 1,000 steps.
pub const SCORE: ScoreRules = ScoreRules {
    per: ScoreWeights {
        held: 400,
        retaken: 200,
        kept: 10,
        supplies: 1,
        seconds_left: 5,
    },
    tiers: TierThresholds {
        silver: 1000,
        gold: 2000,
        platinum: 3000,
        diamond: 4000,
    },
};

impl TestWorld {
    pub fn new() -> TestWorld {
        let mut content = TestContent::new()
            .unit("soldier", "foot")
            .unit("jeep", "vehicle")
            .build();
        content.units[1].radius = 1.5;
        content.units[1].cover = 0.0;
        content.units[1].garrison = false;
        TestWorld {
            map: TestMap::open(25, 25),
            content,
            seed: 1,
            squads: Vec::new(),
            home: [None; 2],
            attacker_sectors: Vec::new(),
            waves: None,
            prep: None,
            doctrine: None,
            abilities: Vec::new(),
            placed: Vec::new(),
            command_post: None,
            objective: None,
        }
    }

    /// The mission's objective: `kind`, keeping the sectors with these keys, for `seconds`
    /// of the assault, scored by `SCORE`.
    pub fn objective(mut self, kind: ObjectiveKind, keep: &[char], seconds: Scalar) -> TestWorld {
        self.objective = Some((kind, keep.to_vec(), seconds));
        self
    }

    /// The player's command post, its top-left cell at `(x, y)`: 4 × 4 cells.
    pub fn command_post(mut self, x: u32, y: u32) -> TestWorld {
        self.command_post = Some(Cell { x, y });
        self
    }

    /// `side` may use these abilities (by id), flying from every air entry the map has.
    pub fn abilities(mut self, side: Side, ids: &[&str]) -> TestWorld {
        let ids = ids.iter().map(|s| (*s).to_owned()).collect();
        self.abilities.push((side, ids));
        self
    }

    /// A structure of `id` standing for `side` from the start, its top-left cell at
    /// `(x, y)`, unturned: an ability's asset, say.
    pub fn structure(mut self, id: &str, side: Side, x: u32, y: u32) -> TestWorld {
        self.placed.push((id.into(), side, x, y));
        self
    }

    /// Starts in prep, with `budget`, deploying in `area`, everything for sale.
    pub fn prep(mut self, budget: u32, area: CellArea) -> TestWorld {
        self.prep = Some((budget, area));
        self
    }

    /// With the shipped content (`rifle_squad`, `mg_team`, …) instead of the test units.
    pub fn shipped() -> TestWorld {
        TestWorld {
            content: shipped_content_def(),
            ..TestWorld::new()
        }
    }

    pub fn home(mut self, side: Side, at: Vec2) -> TestWorld {
        self.home[side as usize] = Some(at);
        self
    }

    /// The attacker holds the sectors with these keys at the start; the defender the rest.
    pub fn attacker_holds(mut self, keys: &[char]) -> TestWorld {
        self.attacker_sectors = keys.to_vec();
        self
    }

    /// The attacker's waves, every `interval` s, each group `(unit, count, order)` arriving
    /// at the map's first entry (or a forward sector).
    pub fn waves(mut self, interval: Scalar, waves: &[&[(&str, u32, SquadOrder)]]) -> TestWorld {
        let waves = waves
            .iter()
            .map(|w| {
                w.iter()
                    .map(|&(unit, count, order)| (unit.to_owned(), count, order))
                    .collect()
            })
            .collect();
        self.waves = Some((interval, waves));
        self
    }

    /// A doctrine (`"steamroller"`) commands the attacker. Its waves' groups should hold.
    pub fn doctrine(mut self, id: &str) -> TestWorld {
        self.doctrine = Some(id.to_owned());
        self
    }

    pub fn seed(mut self, seed: u64) -> TestWorld {
        self.seed = seed;
        self
    }

    pub fn map(mut self, map: TestMap) -> TestWorld {
        self.map = map;
        self
    }

    /// Changes the content in place (`|c| c.movement.steering.separation_strength = 0.0`).
    pub fn tune(mut self, change: impl FnOnce(&mut ContentDef)) -> TestWorld {
        change(&mut self.content);
        self
    }

    /// One squad of `unit` with an agent at each of `agents` (facing east).
    pub fn squad(
        mut self,
        unit: &str,
        side: Side,
        order: SquadOrder,
        agents: &[Vec2],
    ) -> TestWorld {
        self.squads
            .push((unit.into(), side, order, agents.to_vec()));
        self
    }

    pub fn build(self) -> World {
        let content = Content::load(&self.content).expect("test content is valid");
        let map = Map::load(&self.map.build()).expect("test map is valid");
        let bounds = map.bounds();
        let edge = |x: Scalar| vec2(x, bounds.height / 2.0);
        let home = PerSide {
            defender: self.home[0].unwrap_or_else(|| edge(1.0)),
            attacker: self.home[1].unwrap_or_else(|| edge(bounds.width - 1.0)),
        };
        let mut mission = test_mission(&content, &map, self.prep, home);
        for (id, sector) in map.sectors.iter() {
            let side = if self.attacker_sectors.contains(&sector.key) {
                Side::Attacker
            } else {
                Side::Defender
            };
            mission.starting.of_mut(side).push(id);
        }
        if let Some((interval, waves)) = self.waves {
            mission.interval = Duration::from_seconds(interval);
            mission.waves = waves
                .into_iter()
                .map(|groups| Wave {
                    groups: groups
                        .into_iter()
                        .map(|(unit, count, order)| WaveGroup {
                            unit: content.unit_id(&unit).expect("a test unit"),
                            count,
                            entry: 0,
                            entries: 1,
                            order,
                            front: crate::core::ids::FrontId::MAIN,
                        })
                        .collect(),
                })
                .collect();
        }
        if let Some(id) = &self.doctrine {
            let doctrine = content.doctrine_id(id).expect("a shipped doctrine");
            mission.commander = CommanderKind::doctrine(doctrine);
        }
        for (side, ids) in self.abilities {
            *mission.abilities.of_mut(side) = SideAbilities {
                uses: ids
                    .iter()
                    .map(|id| content.ability_id(id).expect("a test ability"))
                    .collect(),
                // Every air entry the map has.
                air_entries: (0..map.air_entries.len()).collect(),
                paratroopers: None,
            };
        }
        if let Some((kind, keep, seconds)) = self.objective {
            mission.objective = Some(Objective {
                kind,
                keep: map
                    .sectors
                    .iter()
                    .filter(|(_, s)| keep.contains(&s.key))
                    .map(|(id, _)| id)
                    .collect(),
                seconds: Duration::from_seconds(seconds),
                score: SCORE,
            });
        }
        if let Some(at) = self.command_post {
            let (def, kind) = content
                .structures()
                .find(|(_, s)| s.command_post())
                .expect("the shipped content has one");
            mission.command_post = Some(CommandPost {
                def,
                side: mission.player,
                footprint: kind.piece_at(at, false).expect("a fixed shape"),
            });
        }
        let mut w = World::new(content, map, mission, self.seed);
        for (unit, side, order, agents) in self.squads {
            let unit = w.content.unit_id(&unit).expect("a test unit");
            let squad = w.forces.squads.spawn(Squad::new(unit, side, order));
            let health = w.content.unit(unit).health;
            for pos in agents {
                w.forces.agents.spawn(Agent::new(squad, pos, 0.0, health));
            }
        }
        if let Some(Cell { x, y }) = self.command_post {
            place(&mut w, "command_post", Side::Defender, x, y);
        }
        for (id, side, x, y) in self.placed {
            place(&mut w, &id, side, x, y);
        }
        refresh(&mut w);
        w
    }
}

/// A mission for a test world: the defender plays; in prep with the budget and area given
/// (everything for sale), or in the assault.
fn test_mission(
    content: &Content,
    map: &Map,
    prep: Option<(u32, CellArea)>,
    home: PerSide<Vec2>,
) -> Mission {
    let (w, h) = (map.terrain.width(), map.terrain.height());
    let mut deploy = Grid::new(w, h, map.cell_size(), false);
    let (opens, budget) = match prep {
        Some((budget, area)) => {
            for y in area.y..(area.y + area.height).min(h) {
                for x in area.x..(area.x + area.width).min(w) {
                    *deploy.get_mut(Cell { x, y }) = true;
                }
            }
            (Phase::Prep, budget)
        }
        None => (Phase::Assault { since: Tick(0) }, 0),
    };
    Mission {
        player: Side::Defender,
        opens,
        budget,
        deploy_sectors: Vec::new(),
        deploy,
        units: content.units().map(|(id, _)| id).collect(),
        structures: content
            .structures()
            .filter(|(_, s)| !s.command_post())
            .map(|(id, _)| id)
            .collect(),
        limits: Vec::new(),
        unit_limits: Vec::new(),
        command_post: None,
        supplies: SuppliesRules {
            start: PerSide {
                defender: budget,
                attacker: 0,
            },
            bounty: 0.0,
            max_squads: PerSide {
                defender: 100,
                attacker: 100,
            },
        },
        home,
        starting: PerSide {
            defender: Vec::new(),
            attacker: Vec::new(),
        },
        waves: Vec::new(),
        interval: Duration(1200),
        fronts: Vec::new(),
        commander: CommanderKind::Scripted,
        abilities: PerSide {
            defender: SideAbilities::default(),
            attacker: SideAbilities::default(),
        },
        briefing: None,
        objective: None,
    }
}

/// Rebuilds the derived stores after a test changed the world by hand (orders, states,
/// positions): flow fields, the spatial hash, rosters, presence, and the fog.
pub fn refresh(w: &mut World) {
    flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces,
        &w.mission.home,
        &w.zones,
        &EventQueue::default(),
    );
    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    w.territory.recount(&w.forces, &w.map);
    crate::vision::init(
        &mut w.vision,
        &w.map,
        &w.forces.squads,
        &w.forces.agents,
        &w.rosters,
        &w.behavior.stances,
        &w.content,
    );
}

/// This tick's slots and shares, as the pipeline builds them for the behavior systems.
pub fn arrivals(w: &World) -> crate::behavior::Arrivals {
    crate::behavior::Arrivals::new(
        &w.forces.squads,
        &crate::behavior::Bearings {
            home: &w.mission.home,
            zones: &w.zones,
            rosters: &w.rosters,
            content: &w.content,
            map: &w.map,
        },
    )
}

/// Every squad's summary (status, centroid), as the snapshot derives them.
pub fn summaries(
    w: &World,
) -> slotmap::SecondaryMap<crate::core::ids::SquadId, crate::behavior::SquadSummary> {
    crate::behavior::summarize(&crate::behavior::Picture {
        agents: &w.forces.agents,
        squads: &w.forces.squads,
        stances: &w.behavior.stances,
        fields: &w.flow_fields,
        map: &w.map,
        content: &w.content,
        home: &w.mission.home,
        zones: &w.zones,
    })
}

/// Runs one full tick of `w`.
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    crate::pipeline::step(w, commands)
}

/// Where a structure of `def` stands over `area`: a fixed shape on the rectangle, a line along
/// its row or column (one cell thick).
pub fn footprint(
    content: &Content,
    def: crate::core::ids::StructureDefId,
    area: crate::core::grid::CellRect,
) -> crate::map::Footprint {
    match content.structure(def).shape {
        crate::content::StructureShape::Fixed { .. } => crate::map::Footprint::Rect(area),
        crate::content::StructureShape::Line { .. } => crate::map::Footprint::along(area),
    }
}

/// Places a structure of `id` for `side` with its top-left cell at `(x, y)`, unturned,
/// as `map::build` does.
pub fn place(w: &mut World, id: &str, side: Side, x: u32, y: u32) {
    use crate::core::events::Build;
    use crate::core::grid::CellRect;
    let def = w.content.structure_id(id).unwrap();
    let (width, height) = w.content.structure(def).size(false);
    let mut builds = EventQueue::default();
    let area = CellRect {
        min: Cell { x, y },
        max: Cell {
            x: x + width - 1,
            y: y + height - 1,
        },
    };
    builds.push(Build {
        def,
        side,
        footprint: footprint(&w.content, def, area),
        start: crate::core::events::StructureStart::Placed,
    });
    crate::map::build(
        &mut w.map,
        &w.content,
        &builds,
        &EventQueue::default(),
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
}

/// Takes the structure whose middle is `at` off the map.
pub fn clear(w: &mut World, at: Vec2) {
    let found = w
        .map
        .structures()
        .iter()
        .find(|(_, s)| (w.map.footprint_center(&s.footprint) - at).length() < 0.1);
    let structure = found.expect("a structure there").0;
    let mut clears = EventQueue::default();
    clears.push(crate::core::events::Clear { structure });
    crate::map::build(
        &mut w.map,
        &w.content,
        &EventQueue::default(),
        &clears,
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
}

/// What `ai::decide` would read from `w` now.
pub fn commander_reads(w: &World) -> crate::ai::Reads<'_> {
    crate::ai::Reads {
        forces: &w.forces,
        combat: &w.combat,
        rosters: &w.rosters,
        zones: &w.zones,
        vision: &w.vision,
        territory: &w.territory,
        map: &w.map,
        mission: &w.mission,
        content: &w.content,
        abilities: &w.abilities,
        phase: w.phase,
        waves: w.waves,
        clock: w.clock,
    }
}
