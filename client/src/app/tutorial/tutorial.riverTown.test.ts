import { describe, expect, it } from 'vitest';
import abilities from '../../../../content/abilities.json';
import riverTownMap from '../../../../content/maps/river-town.json';
import riverTownTutorial from '../../../../content/missions/river-town-tutorial.json';
import riverTown from '../../../../content/missions/river-town.json';
import structures from '../../../../content/structures.json';
import tutorialJson from '../../../../content/tutorial.json';
import units from '../../../../content/units.json';
import { decodeSectors } from '../../bridge/mapGrid';
import type { Command, MapDef, MissionSetup } from '../../bridge/protocol';
import type { Ground } from './facts';
import { quiet } from './fixture';
import { TutorialRunner } from './run';
import { type OrderMatch, parseTutorial, type Place, type ScriptContext } from './script';

const TPS = 20;

function shipped() {
  const map = riverTownMap as unknown as MapDef;
  const ctx: ScriptContext = {
    content: { units, structures, abilities },
    map,
    missions: { 'river-town-tutorial': riverTownTutorial as unknown as MissionSetup, 'river-town': riverTown as unknown as MissionSetup },
  };
  return { script: parseTutorial(tutorialJson, ctx), ground: { map, sectors: decodeSectors(map) } };
}

describe('the shipped tutorial', () => {
  it('parses against River town, its tutorial mission and the content', () => {
    const { script } = shipped();
    expect(script.mission).toBe('river-town-tutorial');
    expect(script.next).toBe('river-town');
    expect(script.steps.at(-1)?.act.kind).toBe('end');
  });

  it('runs to its last card on a battle where nothing it waits for happens', () => {
    const { script, ground } = shipped();
    const r = new TutorialRunner(script, ground);
    let tick = 0;
    let phase: 'prep' | 'assault' | 'resolved' = 'prep';
    const seen: string[] = [];
    // Each card: Next, or the order it asks for (made to match by the runner's own test);
    // between cards the battle runs a second at a time; it ends after 300 s.
    for (let i = 0; i < 20_000 && r.current().kind !== 'done'; i++) {
      const out = r.observe(quiet(tick, phase));
      const card = out.card;
      if (card && seen.at(-1) !== card.id) seen.push(card.id);
      if (card?.act === 'end') break;
      if (card?.act === 'read') r.next();
      else if (card?.act === 'do') {
        const step = script.steps.find((s) => s.id === card.id);
        const act = step?.act;
        if (act?.kind !== 'do') throw new Error(`${card.id}: not a do step`);
        const command = commandFor(act.order, ground);
        expect(r.sent(command), card.id).toBe(true);
        if (act.order.kind === 'startAssault') phase = 'assault';
      }
      tick += TPS;
      if (phase === 'assault' && tick > 400 * TPS) phase = 'resolved';
    }
    expect(seen.at(-1)).toBe('next');
    expect(seen).not.toContain('fall');
    expect(seen).not.toContain('retake');
    expect(seen).not.toContain('pinned');
    expect(seen).not.toContain('advance');
    expect(seen).toContain('tier');
  });
});

/** A command that matches `order`, aimed at the first cell of the sector it names. */
function commandFor(order: OrderMatch, ground: Ground): Command {
  const cellIn = (place: Place | undefined) => {
    if (place?.kind !== 'sector') return { x: 1, y: 1 };
    const i = ground.sectors.cells.indexOf(place.sector);
    return { x: i % ground.sectors.width, y: Math.floor(i / ground.sectors.width) };
  };
  const at = (place: Place | undefined) => {
    const c = cellIn(place);
    return { x: (c.x + 0.5) * ground.map.cellSize, y: (c.y + 0.5) * ground.map.cellSize };
  };
  const squad = { index: 0, version: 1 };
  switch (order.kind) {
    case 'deploy':
      return {
        player: 0,
        order: {
          kind: 'deploy',
          unit: order.unit,
          to: order.building !== undefined ? { kind: 'building', building: order.building } : { kind: 'newZone', area: { ...cellIn(order.in), width: 1, height: 1 } },
        },
      };
    case 'build': {
      // Sandbags as a drag lays them: a line 4 cells long, along x.
      const from = cellIn(order.in);
      return { player: 0, order: { kind: 'build', structure: order.structure, layout: { kind: 'line', from, to: { x: from.x + 3, y: from.y } } } };
    }
    case 'wire':
      return { player: 0, order: { kind: 'wire', squad, bridge: order.bridge } };
    case 'blow':
      return { player: 0, order: { kind: 'blow', bridge: order.bridge } };
    case 'startAssault':
      return { player: 0, order: { kind: 'startAssault' } };
    case 'useAbility':
      return { player: 0, order: { kind: 'useAbility', ability: order.ability, target: { kind: 'point', at: at(order.in) } } };
    case 'advance':
    case 'assault':
      return { player: 0, order: { kind: order.kind, squad, to: at(order.in) } };
  }
}
