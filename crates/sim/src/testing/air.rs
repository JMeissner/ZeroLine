//! The strikes and the flight on a hand-built world, without the rest of the tick: what the
//! pipeline does between `abilities::run` and `forces::land`, and the queues they fill.

use crate::abilities::{RunOut, Sighting, run};
use crate::air::{FlyOut, FlyReads, fly, load};
use crate::core::clock::Tick;
use crate::core::events::{
    AirHit, Boarded, Cast, Embark, EventQueue, Explosion, Handling, Hit, Landing, Launch,
};
use crate::core::math::Scalar;
use crate::forces::{LandOut, LandReads, embark, land};
use crate::output::PresentationEvent;
use crate::world::World;

/// What the strikes and the flight of one tick pushed.
#[derive(Default)]
pub struct AirTick {
    pub launches: EventQueue<Launch>,
    pub handling: EventQueue<Handling>,
    pub explosions: EventQueue<Explosion>,
    pub embarks: EventQueue<Embark>,
    pub landings: EventQueue<Landing>,
    pub hits: EventQueue<Hit>,
    pub air_hits: EventQueue<AirHit>,
    pub out: EventQueue<PresentationEvent>,
}

/// `abilities::run` at `clock`.
pub fn run_abilities(
    w: &mut World,
    clock: Tick,
    momentum: Scalar,
    casts: &EventQueue<Cast>,
) -> AirTick {
    let mut t = AirTick::default();
    run(
        &mut w.abilities,
        &mut w.effects,
        &w.content,
        w.map.structures(),
        &w.air,
        &Sighting {
            forces: &w.forces,
            vision: &w.vision,
            content: &w.content,
        },
        momentum,
        clock,
        casts,
        &mut w.rng,
        &mut RunOut {
            launches: &mut t.launches,
            handling: &mut t.handling,
            explosions: &mut t.explosions,
            embarks: &mut t.embarks,
            landings: &mut t.landings,
            out: &mut t.out,
        },
    );
    t
}

/// `air::fly` at `clock` after `run_abilities`, then `forces::land`.
pub fn fly_and_land(w: &mut World, clock: Tick, t: &mut AirTick) {
    fly(
        &mut w.air,
        &FlyReads {
            abilities: &w.abilities,
            content: &w.content,
            forces: &w.forces,
            vision: &w.vision,
            map: &w.map,
            clock,
            launches: &t.launches,
            handling: &t.handling,
        },
        &mut FlyOut {
            rng: &mut w.rng,
            explosions: &mut t.explosions,
            hits: &mut t.hits,
            air_hits: &mut t.air_hits,
            landings: &mut t.landings,
            out: &mut t.out,
        },
    );
    land(
        &mut w.forces,
        &t.landings,
        &LandReads {
            content: &w.content,
            map: &w.map,
            mission: &w.mission,
            clock,
        },
        &mut LandOut {
            rng: &mut w.rng,
            out: &mut t.out,
        },
    );
}

/// `forces::embark` and `air::load`, at the end of the tick.
pub fn board(w: &mut World, t: &AirTick) {
    let mut boarded: EventQueue<Boarded> = EventQueue::default();
    embark(&mut w.forces, &w.air, &t.embarks, &mut boarded);
    load(&mut w.air, &boarded);
}
