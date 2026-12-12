//! A lift's pickup (plan M22): the squad boards if it's still there to board. `forces` takes
//! the soldiers off the map and `air` puts them aboard; this only says whether.

use crate::abilities::{Aimed, Delivery, RunOut, Sighting, Strike};
use crate::content::Ability;
use crate::core::events::{Embark, Handling};
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::Forces;
use crate::output::PresentationEvent;

/// The helicopter of `strike` is ready to go: asks for its squad to board (`Embark`), and
/// says whether it does. A squad that's gone, routed or more than the ability's reach from
/// its pickup isn't there: the helicopter is sent home (`Handling::Recall`) and the side told
/// (`LiftMissed`). One shot down before picks nobody up.
pub(super) fn board(
    strike: &Strike,
    ability: &Ability,
    by: Delivery,
    seen: &Sighting<'_>,
    w: &mut RunOut<'_>,
) -> bool {
    let (Aimed::Lift { squad, from, .. }, Delivery::Carried { by: aircraft, .. }) =
        (strike.target, by)
    else {
        return false;
    };
    if waits(seen.forces, squad, from, ability.reach()) {
        w.embarks.push(Embark { squad, aircraft });
        return true;
    }
    w.handling.push(Handling::Recall { aircraft });
    w.out.push(PresentationEvent::LiftMissed {
        side: strike.side,
        at: from,
    });
    false
}

/// Whether `squad` is within `reach` m of `at` (its soldiers' middle) and not running.
fn waits(forces: &Forces, squad: SquadId, at: Vec2, reach: Scalar) -> bool {
    if forces.squads.get(squad).is_none_or(|s| s.state.routed()) {
        return false;
    }
    let (mut sum, mut n) = (Vec2::ZERO, 0.0);
    for (_, a) in forces.agents.of_squad(squad) {
        sum += a.pos;
        n += 1.0;
    }
    n > 0.0 && (sum / n - at).length() <= reach
}
