// The game's content, for checking missions in the editor as the game would start them.
// Casts, as in the game (app/start.ts): the simulation checks everything it gets.
import abilities from '../../../content/abilities.json';
import air from '../../../content/air.json';
import behavior from '../../../content/behavior.json';
import combat from '../../../content/combat.json';
import doctrines from '../../../content/doctrines.json';
import starterJson from '../../../content/missions/starter.json';
import movement from '../../../content/movement.json';
import orders from '../../../content/orders.json';
import structures from '../../../content/structures.json';
import territory from '../../../content/territory.json';
import units from '../../../content/units.json';
import weapons from '../../../content/weapons.json';
import type { ContentDef } from '../bridge/protocol';
import type { StarterTemplate } from '../bridge/starter';

export const CONTENT = { units, weapons, movement, combat, behavior, structures, orders, territory, doctrines, abilities, air } as ContentDef;
export const STARTER = starterJson as StarterTemplate;
