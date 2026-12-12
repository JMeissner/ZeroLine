// A map grown or cropped by `(left, top)` meters at its west and north edges moves
// everything on it: a mission's homes, command post and squads' points move with it
// (meters), and its example defense's zones and structures by whole cells.
import type { Cell, CellArea, Defense, DefenseStructure, MissionSetup, SquadOrder, Vec2 } from '../../bridge/protocol';

export type Shift = { left: number; top: number; cell: number };

const point = (p: Vec2, s: Shift): Vec2 => ({ x: p.x + s.left, y: p.y + s.top });
const cells = (s: Shift) => ({ dx: Math.round(s.left / s.cell), dy: Math.round(s.top / s.cell) });

function order(o: SquadOrder | undefined, s: Shift): SquadOrder | undefined {
  if (o && (o.kind === 'moveTo' || o.kind === 'assault')) return { ...o, to: point(o.to, s) };
  return o;
}

export function shiftMission(m: MissionSetup, s: Shift): MissionSetup {
  if (s.left === 0 && s.top === 0) return m;
  let next: MissionSetup = { ...m, home: { defender: point(m.home.defender, s), attacker: point(m.home.attacker, s) } };
  if (next.commandPost) next = { ...next, commandPost: { at: point(next.commandPost.at, s) } };
  if (next.attack) {
    next = {
      ...next,
      attack: {
        ...next.attack,
        waves: (next.attack.waves ?? []).map((w) => ({
          groups: w.groups.map((g) => {
            const o = order(g.order, s);
            return o ? { ...g, order: o } : g;
          }),
        })),
      },
    };
  }
  const start = next.start;
  if (start.kind === 'assault') {
    next = { ...next, start: { ...start, squads: start.squads.map((q) => ({ ...q, at: point(q.at, s), ...(q.order ? { order: order(q.order, s) ?? q.order } : {}) })) } };
  } else if (start.defense) {
    next = { ...next, start: { ...start, defense: shiftDefense(start.defense, s) } };
  }
  return next;
}

export function shiftDefense(d: Defense, s: Shift): Defense {
  const { dx, dy } = cells(s);
  const area = (a: CellArea): CellArea => ({ ...a, x: a.x + dx, y: a.y + dy });
  return {
    ...d,
    ...(d.zones ? { zones: d.zones.map((z) => ({ area: area(z.area) })) } : {}),
    ...(d.structures ? { structures: d.structures.map((t) => shiftStructure(t, dx, dy)) } : {}),
    ...(d.squads
      ? {
          squads: d.squads.map((q) => (q.to.kind === 'point' || q.to.kind === 'assault' ? { ...q, to: { ...q.to, at: point(q.to.at, s) } } : q)),
        }
      : {}),
  };
}

function shiftStructure(t: DefenseStructure, dx: number, dy: number): DefenseStructure {
  const move = (c: Cell): Cell => ({ x: c.x + dx, y: c.y + dy });
  return 'at' in t ? { ...t, at: move(t.at) } : { ...t, from: move(t.from), to: move(t.to) };
}
