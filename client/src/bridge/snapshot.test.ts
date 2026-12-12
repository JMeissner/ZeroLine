import { describe, expect, it } from 'vitest';
import type { SnapshotLayout } from './protocol';
import { type StructureView, bearingOf, decodeSnapshot, fogVisible, headingOf, mountOf, postOf, Side, seatedOf, sideOf, squadSlotOf, visualOf, zonesShown } from './snapshot';
import { packSnapshot, TEST_LAYOUT } from './testSnapshots';

describe('decodeSnapshot', () => {
  it('reads the header and every agent field', () => {
    const buffer = packSnapshot(7, {
      agents: [
        { prev: [1, 2], pos: [1.5, 2.5], side: Side.Defender, squadSlot: 1 },
        { prev: [-1, 0.25], pos: [-1, 0.25], side: Side.Attacker, squadSlot: 300 },
      ],
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.tick).toBe(7);
    expect(s.agentCount).toBe(2);
    const { stride, prevX, prevY, x, y, style } = s.fields;
    expect([s.floats[prevX], s.floats[prevY], s.floats[x], s.floats[y]]).toEqual([1, 2, 1.5, 2.5]);
    expect(s.floats[stride + prevY]).toBe(0.25);
    expect(sideOf(s.words[stride + style] ?? -1)).toBe(Side.Attacker);
    expect(squadSlotOf(s.words[stride + style] ?? 0)).toBe(300);
  });

  it('reads where an agent faces and where its weapon points', () => {
    const buffer = packSnapshot(1, {
      agents: [
        { prev: [0, 0], pos: [0, 0], side: Side.Attacker, heading: Math.PI / 2, bearing: Math.PI },
        { prev: [0, 0], pos: [0, 0], side: Side.Attacker, heading: -Math.PI / 2 },
      ],
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    const { stride, facing } = s.fields;
    const first = s.words[facing] ?? 0;
    expect(headingOf(first)).toBeCloseTo(Math.PI / 2, 4);
    expect(bearingOf(first)).toBeCloseTo(Math.PI, 4);
    // Packed as a fraction of a turn: -π/2 reads back as 3π/2, and without a target the
    // weapon points ahead.
    const second = s.words[stride + facing] ?? 0;
    expect(headingOf(second)).toBeCloseTo((3 * Math.PI) / 2, 4);
    expect(bearingOf(second)).toBeCloseTo((3 * Math.PI) / 2, 4);
  });

  it('reads squads and destructibles after the agents', () => {
    const buffer = packSnapshot(3, {
      agents: [{ prev: [0, 0], pos: [0, 0], side: Side.Attacker, squadSlot: 1 }],
      squads: [
        {
          ref: { index: 1, version: 1 },
          side: Side.Attacker,
          unit: 5,
          status: 'noRoute',
          centroid: [10, 20],
          target: [30, 40],
          alive: 7,
          suppression: 0.4,
        },
        { ref: { index: 2, version: 3 }, side: Side.Defender, unit: 0, status: 'unknown', centroid: [1, 2] },
      ],
      destroyed: [false, true],
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.squads).toEqual([
      {
        ref: { index: 1, version: 1 },
        side: Side.Attacker,
        unit: 5,
        status: 'noRoute',
        centroid: { x: 10, y: 20 },
        target: { x: 30, y: 40 },
        alive: 7,
        suppression: 102 / 255,
        morale: 1,
        post: { kind: 'none' },
      },
      {
        ref: { index: 2, version: 3 },
        side: Side.Defender,
        unit: 0,
        status: 'unknown',
        centroid: { x: 1, y: 2 },
        target: { x: 1, y: 2 },
        alive: 1,
        suppression: 0,
        morale: 1,
        post: { kind: 'none' },
      },
    ]);
    expect(s.destroyed).toEqual([false, true]);
    expect(s.viewer).toBe('all');
    expect(s.fog).toHaveLength(0);
  });

  it('reads each squad’s post (v11)', () => {
    const squad = { side: Side.Defender, unit: 0, status: 'holding' as const, centroid: [0, 0] as [number, number] };
    const posts = [{ kind: 'zone', index: 7 }, { kind: 'building', building: 300 }, { kind: 'none' }] as const;
    const buffer = packSnapshot(1, {
      squads: posts.map((post, i) => ({ ...squad, ref: { index: i + 1, version: 1 }, post })),
    });
    expect(decodeSnapshot(buffer, TEST_LAYOUT).squads.map((q) => q.post)).toEqual(posts);
    expect(postOf(0)).toEqual({ kind: 'none' });
    expect(postOf(1 | (0xffffff << 8))).toEqual({ kind: 'zone', index: 0xffffff });
  });

  it('reads the visual state, seats, morale and who holds a building (v4)', () => {
    const buffer = packSnapshot(1, {
      agents: [
        { prev: [0, 0], pos: [0, 0], side: Side.Defender, squadSlot: 4, visual: 'pinned', seated: true },
        { prev: [0, 0], pos: [0, 0], side: Side.Attacker, squadSlot: 9, visual: 'routing' },
      ],
      squads: [
        { ref: { index: 4, version: 1 }, side: Side.Defender, unit: 0, status: 'garrisoned', centroid: [0, 0], morale: 0.62 },
        { ref: { index: 9, version: 1 }, side: Side.Attacker, unit: 0, status: 'routed', centroid: [0, 0], morale: 0 },
      ],
      destructibles: [
        { destroyed: false, holder: Side.Defender, seated: 7, wiring: 0 },
        { destroyed: true, holder: undefined, seated: 0, wiring: 0 },
      ],
    });
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    const { stride, style } = s.fields;
    const first = s.words[style] ?? 0;
    const second = s.words[stride + style] ?? 0;
    expect([visualOf(first), seatedOf(first), squadSlotOf(first)]).toEqual(['pinned', true, 4]);
    expect([visualOf(second), seatedOf(second), sideOf(second)]).toEqual(['routing', false, Side.Attacker]);
    expect([mountOf(first), mountOf((1 << 13) | (4 << 16)), mountOf((2 << 13) | (1 << 12))]).toEqual(['none', 'settingUp', 'setUp']);
    expect(s.squads.map((q) => [q.status, Math.round(q.morale * 100)])).toEqual([
      ['garrisoned', 62],
      ['routed', 0],
    ]);
    expect(s.destructibles).toEqual([
      { destroyed: false, holder: Side.Defender, seated: 7, wiring: 0 },
      { destroyed: true, holder: undefined, seated: 0, wiring: 0 },
    ]);
    expect(s.destroyed).toEqual([false, true]);
  });

  it('reads the objective clock, the outcome and the wiring (v9)', () => {
    const wired = { destroyed: false, holder: undefined, seated: 0, wiring: 1 };
    const half = { destroyed: false, holder: undefined, seated: 0, wiring: 64 / 127 };
    let s = decodeSnapshot(packSnapshot(0, { ticksLeft: 1200, destructibles: [wired, half] }), TEST_LAYOUT);
    expect(s.ticksLeft).toBe(1200);
    expect(s.outcome).toBeUndefined();
    expect(s.destructibles.map((d) => Math.round(d.wiring * 127))).toEqual([127, 64]);
    s = decodeSnapshot(
      packSnapshot(0, { phase: 'resolved', outcome: { kind: 'lost', reason: 'sectorLost', sector: 6 } }),
      TEST_LAYOUT,
    );
    expect(s.phase).toBe('resolved');
    expect(s.ticksLeft).toBeUndefined();
    expect(s.outcome).toEqual({ kind: 'lost', reason: 'sectorLost', sector: 6 });
    s = decodeSnapshot(packSnapshot(0, { phase: 'resolved', outcome: { kind: 'won', reason: 'bridgesDown' } }), TEST_LAYOUT);
    expect(s.outcome).toEqual({ kind: 'won', reason: 'bridgesDown' });
  });

  it('reads the viewer and its fog after the structures', () => {
    // A 5 × 7 sight grid; the viewer sees cell (4, 6), number 34: bit 2 of word 1.
    const buffer = packSnapshot(0, { viewer: Side.Attacker, fog: [0b1, 1 << 2], destroyed: [false] });
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    expect(s.viewer).toBe(Side.Attacker);
    expect(Array.from(s.fog)).toEqual([1, 4]);
    expect(s.fog.buffer).toBe(buffer);
    expect(fogVisible(s.fog, 5, 0, 0)).toBe(true);
    expect(fogVisible(s.fog, 5, 4, 6)).toBe(true);
    expect(fogVisible(s.fog, 5, 3, 6)).toBe(false);
  });

  it('shares the buffer instead of copying it', () => {
    const buffer = packSnapshot(0, { agents: [{ prev: [0, 0], pos: [3, 4], side: Side.Defender }] });
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    expect(s.floats.buffer).toBe(buffer);
    expect(s.words.buffer).toBe(buffer);
  });

  it('reads the phase, the budget, zones and structures (v5), and each ability’s use of an asset (v16)', () => {
    const zone = { ref: { index: 1, version: 1 }, area: { x: 185, y: 20, width: 2, height: 14 }, squads: 2 };
    const sandbags: StructureView = {
      ref: { index: 3, version: 1 },
      def: 0,
      side: Side.Defender,
      area: { x: 186, y: 20, width: 1, height: 4 },
      charges: 0,
      shape: { kind: 'line', from: { x: 186, y: 20 }, to: { x: 186, y: 27 }, first: 0, last: 3 },
      built: 4, progress: 0, asset: undefined, uses: [],
    };
    const minefield: StructureView = { ref: { index: 4, version: 5 }, def: 2, side: Side.Defender, area: { x: 183, y: 166, width: 8, height: 8 }, charges: 7, shape: { kind: 'piece' }, built: 64, progress: 0, asset: undefined, uses: [] };
    // An artillery gun reloading with 3 rounds left (v12), and a drone station (unlimited);
    // each with its ability's own record (v16).
    const gun: StructureView = {
      ref: { index: 5, version: 1 }, def: 5, side: Side.Defender, area: { x: 30, y: 60, width: 3, height: 3 }, charges: 0, shape: { kind: 'piece' }, built: 9, progress: 0,
      asset: { readyInTicks: 400, ammo: 3 }, uses: [{ def: 0, readyInTicks: 400, ammo: 3 }],
    };
    const station: StructureView = { ...gun, ref: { index: 6, version: 1 }, def: 6, asset: { readyInTicks: 0, ammo: undefined }, uses: [{ def: 1, readyInTicks: 0, ammo: undefined }] };
    const buffer = packSnapshot(9, {
      viewer: Side.Defender,
      phase: 'prep',
      supplies: { left: 1240 },
      zones: [zone],
      structures: [sandbags, minefield, gun, station],
      destroyed: [false],
      fog: [1],
    });
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    expect(s.phase).toBe('prep');
    expect(s.supplies).toEqual({ left: 1240, earned: 0, spent: 0 });
    expect(s.zones).toEqual([zone]);
    expect(s.structures).toEqual([sandbags, minefield, gun, station]);
    expect(Array.from(s.fog)).toEqual([1]);
    expect(decodeSnapshot(packSnapshot(0, {}), TEST_LAYOUT).phase).toBe('assault');
  });

  it('shows every zone in prep, and the held ones after', () => {
    const area = { x: 1, y: 2, width: 3, height: 4 };
    const empty = { ref: { index: 1, version: 1 }, area, squads: 0 };
    const held = { ref: { index: 2, version: 1 }, area, squads: 2 };
    const zones = [empty, held];
    expect(zonesShown({ phase: 'prep', zones })).toEqual(zones);
    expect(zonesShown({ phase: 'assault', zones })).toEqual([held]);
    expect(zonesShown({ phase: 'resolved', zones })).toEqual([held]);
  });

  it('reads the sectors, the momentum and the waves after the structures (v6)', () => {
    const sectors = [
      { holder: Side.Defender, capture: 0, contested: false, supplied: true, forward: false },
      { holder: Side.Attacker, capture: 128 / 255, contested: true, supplied: false, forward: true },
    ];
    const buffer = packSnapshot(5, {
      viewer: Side.Defender,
      structures: [{ ref: { index: 1, version: 1 }, def: 0, side: Side.Defender, area: { x: 1, y: 2, width: 1, height: 4 }, charges: 0, shape: { kind: 'piece' }, built: 4, progress: 0, asset: undefined }],
      sectors,
      momentum: 0.5,
      waves: { arrived: 2, total: 4, nextInTicks: 960 },
      fog: [3],
    });
    const s = decodeSnapshot(buffer, TEST_LAYOUT);
    expect(s.sectors).toEqual(sectors);
    expect(s.momentum).toBeCloseTo(128 / 255);
    expect(s.waves).toEqual({ arrived: 2, total: 4, nextInTicks: 960 });
    expect(Array.from(s.fog)).toEqual([3]);
    // None coming.
    const done = decodeSnapshot(packSnapshot(0, { waves: { arrived: 4, total: 4, nextInTicks: undefined } }), TEST_LAYOUT);
    expect(done.waves.nextInTicks).toBeUndefined();
  });

  it('reads the intel: quiet, a gathering, a push going in', () => {
    const intel = (world: Parameters<typeof packSnapshot>[1]) => decodeSnapshot(packSnapshot(0, world), TEST_LAYOUT).intel;
    expect(intel({})).toEqual({ kind: 'quiet' });
    const massing = { kind: 'massing', sector: 4, at: { x: 505, y: 196 }, armor: true } as const;
    expect(intel({ intel: massing })).toEqual(massing);
    const attacking = { kind: 'attacking', sector: 3, from: { x: 470, y: 300 }, reserve: 'committed' } as const;
    expect(intel({ intel: attacking })).toEqual(attacking);
    expect(intel({ intel: { ...attacking, reserve: 'held' } })).toEqual({ ...attacking, reserve: 'held' });
  });

  it('rejects a snapshot from a different layout version', () => {
    const layout: SnapshotLayout = { ...TEST_LAYOUT, version: 18 };
    expect(() => decodeSnapshot(packSnapshot(0, {}), layout)).toThrow(/version 17.*version 18/);
  });

  it('rejects a truncated snapshot', () => {
    const buffer = packSnapshot(0, { agents: [{ prev: [0, 0], pos: [0, 0], side: Side.Defender }], destroyed: [false] }).slice(0, 128);
    expect(() => decodeSnapshot(buffer, TEST_LAYOUT)).toThrow(/expected 152/);
  });

  it('reads the aircraft the viewer knows of (v15)', () => {
    const aircraft = [
      { ref: { index: 1, version: 1 }, side: Side.Defender, def: 0, health: 1, at: { x: 10, y: 20 }, heading: 0.5, fallingTicks: undefined },
      { ref: { index: 2, version: 3 }, side: Side.Attacker, def: 1, health: 0, at: { x: -30, y: 40 }, heading: -2, fallingTicks: 0 },
      { ref: { index: 3, version: 1 }, side: Side.Attacker, def: 0, health: 0.4, at: { x: 5, y: 6 }, heading: 3, fallingTicks: 41 },
    ];
    const snapshot = decodeSnapshot(packSnapshot(3, { aircraft, fog: [1], viewer: Side.Defender }), TEST_LAYOUT);
    expect(snapshot.aircraft.map((a) => ({ ...a, health: Math.round(a.health * 255) / 255 }))).toEqual(
      aircraft.map((a) => ({ ...a, health: Math.round(a.health * 255) / 255, heading: Math.fround(a.heading) })),
    );
    expect(snapshot.fog).toEqual(new Uint32Array([1]));
  });

  it('reads every mark of the enemy commander\'s plan (v14)', () => {
    const marks = [
      { kind: 'fixing', sector: 2, at: { x: 10, y: 20 }, armor: false, reserve: 'held' },
      { kind: 'massing', sector: 3, at: { x: 30, y: 40 }, armor: true, reserve: 'held' },
      { kind: 'attacking', sector: 1, at: { x: 5, y: 6 }, armor: false, reserve: 'committed' },
      { kind: 'bypassing', sector: 4, at: { x: 7, y: 8 }, armor: true, reserve: 'held' },
      { kind: 'sieging', sector: 0, at: { x: 9, y: 1 }, armor: false, reserve: 'held' },
    ] as const;
    const snapshot = decodeSnapshot(packSnapshot(3, { marks: [...marks], fog: [1] , viewer: Side.Defender }), TEST_LAYOUT);
    expect(snapshot.marks).toEqual(marks);
    expect(snapshot.fog).toEqual(new Uint32Array([1]));
  });

  it('reads the Supplies, the units to recruit, the abilities, the strikes and the effects (v17)', () => {
    const recruits = [
      { unit: 3, readyInTicks: 120, standing: 2 },
      { unit: 0, readyInTicks: 0, standing: 0 },
    ];
    const buffer = packSnapshot(9, {
      viewer: Side.Defender,
      fog: [0b101],
      supplies: { left: 340, earned: 820, spent: 760 },
      recruits,
      abilities: [
        { def: 2, readyInTicks: 0 },
        { def: 0, readyInTicks: 123, availability: 'reloading', assetsReady: 1, assets: 2, ammo: 7 },
        { def: 1, readyInTicks: 0, availability: 'noAsset' },
      ],
      strikes: [
        { side: Side.Attacker, def: 0, from: { x: 10, y: 20 }, to: { x: 10, y: 20 }, firstInTicks: 150, endInTicks: 270, origin: { x: 600, y: 220 } },
        { side: Side.Defender, def: 2, from: { x: 1, y: 2 }, to: { x: 101, y: 2 }, firstInTicks: 0, endInTicks: 10 },
      ],
      effects: [
        { kind: 'reveal', side: Side.Defender, at: { x: 5, y: 6 }, radius: 60, endInTicks: 400 },
        { kind: 'sweep', side: Side.Defender, at: { x: 50, y: 60 }, radius: 500, endInTicks: 160 },
      ],
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.supplies).toEqual({ left: 340, earned: 820, spent: 760 });
    expect(s.recruits).toEqual(recruits);
    expect(s.abilities).toEqual([
      { def: 2, readyInTicks: 0, availability: 'ready', assetsReady: 0, assets: 0, ammo: undefined },
      { def: 0, readyInTicks: 123, availability: 'reloading', assetsReady: 1, assets: 2, ammo: 7 },
      { def: 1, readyInTicks: 0, availability: 'noAsset', assetsReady: 0, assets: 0, ammo: undefined },
    ]);
    expect(s.strikes[0]).toEqual({ side: Side.Attacker, def: 0, from: { x: 10, y: 20 }, to: { x: 10, y: 20 }, firstInTicks: 150, endInTicks: 270, origin: { x: 600, y: 220 } });
    expect(s.strikes[1]?.to).toEqual({ x: 101, y: 2 });
    expect(s.strikes[1]?.origin).toBeUndefined();
    expect(s.effects).toEqual([
      { kind: 'reveal', side: Side.Defender, at: { x: 5, y: 6 }, radius: 60, endInTicks: 400 },
      { kind: 'sweep', side: Side.Defender, at: { x: 50, y: 60 }, radius: 500, endInTicks: 160 },
    ]);
    // The fog comes last.
    expect([...s.fog]).toEqual([0b101]);
  });

  it('reads the impacts coming, after the effects and before the fog (v11)', () => {
    const incoming = [
      { strike: 1, at: { x: 12.5, y: 40 }, inTicks: 3 },
      { strike: 0, at: { x: 80, y: 2 }, inTicks: 30 },
    ];
    const buffer = packSnapshot(9, {
      viewer: Side.Defender,
      fog: [0b11],
      effects: [{ kind: 'reveal', side: Side.Defender, at: { x: 5, y: 6 }, radius: 60, endInTicks: 400 }],
      incoming,
    });

    const s = decodeSnapshot(buffer, TEST_LAYOUT);

    expect(s.incoming).toEqual(incoming);
    expect(s.effects).toHaveLength(1);
    expect([...s.fog]).toEqual([0b11]);
  });
});
