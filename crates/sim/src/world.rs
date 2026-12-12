//! `World`: the stores, and nothing else. No logic lives here; systems are free functions
//! that take only the stores they need (see `pipeline.rs`).

use crate::abilities::{Abilities, Effects};
use crate::ai::Commander;
use crate::air::Air;
use crate::behavior::Behavior;
use crate::combat::Combat;
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{
    AirHit, Boarded, Broke, Build, Cast, Clear, Collapse, Death, Demolish, Deploy, Embark,
    EventQueue, Explosion, Fired, Handling, Hit, Landing, Launch, MapChanged, MineSpent,
    StartAssault, Withdraw, Work,
};
use crate::core::rng::Rng;
use crate::core::spatial::SpatialHash;
use crate::demolition::Charges;
use crate::economy::Economy;
use crate::forces::{Forces, Rosters};
use crate::map::Map;
use crate::mission::{Fronts, Mission, Phase, Waves};
use crate::movement::FlowFields;
use crate::objectives::Verdict;
use crate::orders::Command;
use crate::output::PresentationEvent;
use crate::record::Record;
use crate::territory::Territory;
use crate::vision::Vision;
use crate::zones::Zones;

/// The rng stream for the simulation. Fixed, so the seed alone picks the sequence.
const RNG_STREAM: u64 = 0x5a45_524f; // "ZERO"

#[derive(Clone, Debug)]
pub struct World {
    pub clock: Tick,
    pub rng: Rng,
    pub content: Content,
    pub map: Map,
    /// The mission's rules. Static, from the setup.
    pub mission: Mission,
    /// Written only by `mission::start_assault` and `mission::resolve`.
    pub phase: Phase,
    /// The enemy commander: its doctrine's plan, memory and rng. Written only by
    /// `ai::decide`.
    pub commander: Commander,
    /// The wave clock. Written only by `mission::reinforce`.
    pub waves: Waves,
    /// The attack's listed fronts: closed (holding their groups) or open. Written only by
    /// `mission::reinforce`.
    pub fronts: Fronts,
    /// Who holds each sector, and the momentum. Written only by `territory::update`.
    pub territory: Territory,
    /// The prep budget (spent and refunded only by `orders`) and the command points (earned
    /// only by `economy::accrue`, spent only by `orders`).
    pub economy: Economy,
    /// The zones the players drew. Written only by `orders`.
    pub zones: Zones,
    pub forces: Forces,
    /// Each soldier's stance. Written only by `behavior::update_agents`.
    pub behavior: Behavior,
    /// The fog per side. Written only by `vision`.
    pub vision: Vision,
    /// Aims and candidate targets. Written only by `combat`.
    pub combat: Combat,
    /// Strikes in flight and cooldowns. Written only by `abilities::run`.
    pub abilities: Abilities,
    /// Temporary conditions (reveals). Written only by `abilities::run`.
    pub effects: Effects,
    /// What flies: the strikes' aircraft. Written only by `air`.
    pub air: Air,
    /// Each side's work on each bridge. Written only by `demolition::wire`.
    pub charges: Charges,
    /// Counts and moments of the battle. Written only by `record::note`.
    pub record: Record,
    /// Derived from the agents; rebuilt at the end of every tick.
    pub rosters: Rosters,
    /// Derived from the map and the squads' orders; kept up to date by `flow_fields::update`.
    pub flow_fields: FlowFields,
    /// Derived from the agents; rebuilt at the end of every tick.
    pub spatial: SpatialHash,
    pub events: Events,
}

/// The tick's event queues, cleared by `output::collect`.
#[derive(Clone, Debug, Default)]
pub struct Events {
    pub start_assault: EventQueue<StartAssault>,
    pub deploy: EventQueue<Deploy>,
    pub withdraw: EventQueue<Withdraw>,
    pub build: EventQueue<Build>,
    pub clear: EventQueue<Clear>,
    pub mine_spent: EventQueue<MineSpent>,
    /// Engineers' work on sites this tick (`construction::work`), for `map::build`.
    pub work: EventQueue<Work>,
    pub demolish: EventQueue<Demolish>,
    pub cast: EventQueue<Cast>,
    /// Strikes with a carrier started this tick (`abilities::run`), for `air::fly`.
    pub launches: EventQueue<Launch>,
    /// What lifts ask of their helicopters this tick (`abilities::run`), for `air::fly`.
    pub handling: EventQueue<Handling>,
    /// Lifted squads that board this tick (`abilities::run`), for `forces::embark`.
    pub embarks: EventQueue<Embark>,
    /// Squads taken off the map this tick (`forces::embark`), for `air::load`.
    pub boarded: EventQueue<Boarded>,
    /// Soldiers coming out of the air this tick (`abilities::run`, `air::fly`), for
    /// `forces::land`.
    pub landings: EventQueue<Landing>,
    /// Shots at aircraft this tick (`combat::fire`), for `air::apply_hits`.
    pub air_hits: EventQueue<AirHit>,
    pub map_changed: EventQueue<MapChanged>,
    pub explosions: EventQueue<Explosion>,
    pub collapses: EventQueue<Collapse>,
    pub hits: EventQueue<Hit>,
    /// Who fired from where this tick (`combat::fire`), for `vision::flash`.
    pub fired: EventQueue<Fired>,
    pub deaths: EventQueue<Death>,
    pub broke: EventQueue<Broke>,
    /// A win or loss rule held (`objectives::judge`), for `mission::resolve`.
    pub verdicts: EventQueue<Verdict>,
    /// The enemy commander's commands, for `orders` (as the side it commands).
    pub commander: EventQueue<Command>,
    /// What the client is told.
    pub out: EventQueue<PresentationEvent>,
}

impl World {
    /// Empty forces on `map`, in the mission's opening phase with its budget. Spawning
    /// happens in `Sim::new`. The spatial hash's cells fit the widest separation query (two
    /// of the largest bodies plus the gap), and are never finer than the map's own cells.
    pub fn new(content: Content, map: Map, mission: Mission, seed: u64) -> World {
        let map = map.clear_of_blast(content.combat().demolition.margin);
        let reach = 2.0 * content.max_radius() + content.steering().separation_gap;
        let spatial = SpatialHash::new(map.bounds(), reach.max(map.cell_size()));
        let flow_fields = FlowFields::new(&content, &map);
        let vision = Vision::new(&map, &content);
        let territory = Territory::new(&map, &mission, &content);
        let commander = Commander::new(&mission, &content, &map, seed);
        let abilities = Abilities::new(&content);
        let charges = Charges::new(&map);
        World {
            clock: Tick::default(),
            rng: Rng::new(seed, RNG_STREAM),
            content,
            map,
            phase: mission.opens,
            commander,
            waves: Waves::new(&mission),
            fronts: Fronts::new(&mission),
            territory,
            economy: Economy::new(mission.budget, &mission),
            mission,
            zones: Zones::default(),
            forces: Forces::default(),
            behavior: Behavior::default(),
            vision,
            combat: Combat::default(),
            abilities,
            effects: Effects::default(),
            air: Air::default(),
            charges,
            record: Record::default(),
            rosters: Rosters::default(),
            flow_fields,
            spatial,
            events: Events::default(),
        }
    }
}
