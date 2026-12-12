import { describe, expect, it } from 'vitest';
import type { MissionSetup } from '../../bridge/protocol';
import { newMap } from '../doc/newMap';
import type { EditorContext } from '../tools/Tool';
import { addGroup, addWave, arrivals, cycleTerritory, removeWave, setAttack, setCommandPost, setObjectiveKind, setPrep, setSupplies, toggleDemolish, toggleDeploy, toggleKeep } from './edits';
import { MissionTool } from './MissionTool';
import { renamedBy, renameInMission } from './rename';
import { shiftMission } from './shift';

const MISSION: MissionSetup = {
  player: 'defender',
  home: { defender: { x: 10, y: 10 }, attacker: { x: 190, y: 50 } },
  territory: { defender: ['West', 'Middle'], attacker: ['East'] },
  attack: { doctrine: 'steamroller', interval: 90, waves: [{ groups: [{ unit: 'rifle_squad', count: 2, from: 'Gate' }] }] },
  objective: { kind: 'holdTheLine', keep: ['West'], seconds: 300 },
  score: { per: { held: 1, retaken: 1, kept: 1, supplies: 1, secondsLeft: 1 }, tiers: { silver: 1, gold: 2, platinum: 3, diamond: 4 } },
  start: {
    kind: 'prep',
    budget: 1000,
    deploy: ['West', 'Middle'],
    units: ['rifle_squad'],
    structures: [],
    defense: { squads: [{ unit: 'engineers', to: { kind: 'wire', bridge: 'Old bridge' } }], zones: [{ area: { x: 2, y: 3, width: 4, height: 4 } }] },
  },
};

describe('mission edits', () => {
  it('pass a sector to the other side, taking it out of the deployment area and the keep', () => {
    const next = cycleTerritory(MISSION, 'West');
    expect(next.territory).toEqual({ defender: ['Middle'], attacker: ['East', 'West'] });
    expect(next.start.kind === 'prep' && next.start.deploy).toEqual(['Middle']);
    expect(next.objective?.keep).toEqual([]);
    expect(cycleTerritory(next, 'West').territory.defender).toEqual(['Middle', 'West']);
  });

  it('toggle deployment, keep and demolish targets', () => {
    expect(toggleDeploy(MISSION, 'Middle').start).toMatchObject({ deploy: ['West'] });
    expect(toggleKeep(MISSION, 'Middle').objective?.keep).toEqual(['West', 'Middle']);
    expect(toggleDemolish(MISSION, 'Old bridge')).toBe(MISSION);
    const demolish = setObjectiveKind(MISSION, 'demolish');
    expect(toggleDemolish(demolish, 'Old bridge').objective).toMatchObject({ kind: 'demolish', bridges: ['Old bridge'], keep: ['West'] });
    expect(setObjectiveKind(MISSION, 'none')).not.toHaveProperty('objective');
  });

  it('drop the limit of a structure taken off sale', () => {
    const sold = setPrep(MISSION, { structures: ['artillery_gun', 'drone_station'] });
    const limited: MissionSetup = sold.start.kind === 'prep' ? { ...sold, start: { ...sold.start, limits: { artillery_gun: 2, drone_station: 1 } } } : sold;
    expect(setPrep(limited, { structures: ['artillery_gun'] }).start).toMatchObject({ limits: { artillery_gun: 2 } });
    expect(setPrep(limited, { structures: [] }).start).not.toHaveProperty('limits');
    expect(setPrep(limited, { budget: 5 }).start).toMatchObject({ budget: 5, limits: { artillery_gun: 2, drone_station: 1 } });
  });

  it('place the command post, and set what kills pay', () => {
    const placed = setCommandPost(MISSION, { x: 20.2, y: 31.8 });
    expect(placed.commandPost).toEqual({ at: { x: 20, y: 32 } });
    expect(shiftMission(placed, { left: 10, top: -4, cell: 2 }).commandPost).toEqual({ at: { x: 30, y: 28 } });
    expect(setSupplies(MISSION, { bounty: 0.4 }).supplies).toEqual({ bounty: 0.4, maxSquads: { defender: 60, attacker: 120 } });
  });

  it('add and remove waves and groups, and say when each arrives', () => {
    const two = addWave(MISSION, 'Gate', 'rifle_squad');
    expect(two.attack?.waves).toHaveLength(2);
    const more = addGroup(two, 1, { unit: 'mg_team', count: 1, from: 'Gate' });
    expect(more.attack?.waves?.[1]?.groups).toHaveLength(2);
    expect(arrivals(more)).toEqual([0, 90]);
    expect(removeWave(more, 0).attack?.waves).toHaveLength(1);
    expect(setAttack(MISSION, { doctrine: 'none' }).attack).not.toHaveProperty('doctrine');
    expect(setAttack(MISSION, { interval: 60 }).attack).toMatchObject({ doctrine: 'steamroller', interval: 60 });
  });
});

describe('renames reach the missions', () => {
  it('rewrite sectors, entries and bridges wherever the mission names them', () => {
    const sector = renameInMission(MISSION, { kind: 'sector', from: 'West', to: 'West road' });
    expect(sector.territory.defender).toEqual(['West road', 'Middle']);
    expect(sector.objective?.keep).toEqual(['West road']);
    expect(sector.start.kind === 'prep' && sector.start.deploy).toEqual(['West road', 'Middle']);
    const entry = renameInMission(MISSION, { kind: 'entry', from: 'Gate', to: 'East gate' });
    expect(entry.attack?.waves?.[0]?.groups[0]?.from).toBe('East gate');
    const bridge = renameInMission(MISSION, { kind: 'destructible', from: 'Old bridge', to: 'Stone bridge' });
    expect(bridge.start.kind === 'prep' && bridge.start.defense?.squads?.[0]?.to).toEqual({ kind: 'wire', bridge: 'Stone bridge' });
  });

  it('come only from names missions use', () => {
    expect(renamedBy('sectors', { name: 'A' }, { name: 'B' })).toEqual({ kind: 'sector', from: 'A', to: 'B' });
    expect(renamedBy('points', { name: 'A', kind: 'rally' }, { name: 'B', kind: 'rally' })).toBeUndefined();
    expect(renamedBy('roads', { name: 'A' }, { name: 'B' })).toBeUndefined();
  });
});

describe('a resized map moves its missions', () => {
  it('shifts homes in meters and the defense by whole cells', () => {
    const next = shiftMission(MISSION, { left: 20, top: -4, cell: 2 });
    expect(next.home.defender).toEqual({ x: 30, y: 6 });
    expect(next.start.kind === 'prep' && next.start.defense?.zones?.[0]?.area).toEqual({ x: 12, y: 1, width: 4, height: 4 });
    expect(shiftMission(MISSION, { left: 0, top: 0, cell: 2 })).toBe(MISSION);
  });
});

describe('MissionTool', () => {
  const map = newMap('T', 200, 100, 100);
  const context = (doc: MissionSetup): EditorContext => ({
    doc: map,
    selection: [],
    vertex: undefined,
    zoom: 1,
    flatten: (p) => [...p],
    style: { areaKinds: [], lineKinds: [], roadClasses: {}, laneWidth: 2.5, shoulder: 0.5, labelKinds: [], minSide: 4 },
    hidden: [],
    locked: [],
    proposeBridge: () => 'none',
    ranges: [],
    templates: { list: [], selected: undefined, aspects: {} },
    mission: { doc, sectorAt: (p) => (p[0] < 100 ? 'West' : 'East'), bridgeAt: () => undefined },
  });

  it('passes the clicked sector to the other side, and puts a home where it is clicked', () => {
    const territory = new MissionTool({ kind: 'territory' }).down([150, 50], context(MISSION));
    expect(territory[0]).toMatchObject({ kind: 'missionEdit', label: 'East to the defender' });
    const home = new MissionTool({ kind: 'home', side: 'attacker' }).down([120.3, 40], context(MISSION));
    expect(home[0]?.kind === 'missionEdit' && home[0].doc.home.attacker).toEqual({ x: 120.5, y: 40 });
    const keep = new MissionTool({ kind: 'keep' }).down([150, 50], context(MISSION));
    expect(keep).toEqual([{ kind: 'status', text: "East isn't the defender's" }]);
  });
});
