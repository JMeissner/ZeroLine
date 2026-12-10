//! Muzzle flashes: a soldier who fires shows his sight cell to the enemy for the combat
//! rules' `muzzleFlash`. Each side's flashes are entities with a lifetime (a sight cell and
//! when its flash ends), set into its `next` fog at each swap like a reveal.

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{EventQueue, Fired};
use crate::vision::Vision;

/// Notes each shot's muzzle flash for the shooter's enemy: it sees his sight cell from the
/// next swap until `muzzleFlash` after the shot (a later shot from the cell extends it).
pub fn flash(vision: &mut Vision, fired: &EventQueue<Fired>, content: &Content, clock: Tick) {
    let ends_at = clock + content.combat().muzzle_flash;
    let width = vision.sight.width();
    for shot in fired {
        let c = vision.sight.cell_of(shot.at);
        vision.flashes[shot.side.other() as usize].insert(c.y * width + c.x, ends_at);
    }
}

/// Sets every flash's cell in its side's `next`, and forgets the flashes that are over.
#[allow(clippy::cast_possible_wrap)] // sight grids are at most 512 cells a side
pub(super) fn show(vision: &mut Vision, clock: Tick) {
    let Vision {
        sight,
        fog,
        flashes,
        ..
    } = vision;
    let width = sight.width();
    for (fog, flashes) in fog.iter_mut().zip(flashes) {
        flashes.retain(|_, ends_at| clock < *ends_at);
        for &i in flashes.keys() {
            fog.next.set((i % width) as i32, (i / width) as i32);
        }
    }
}
