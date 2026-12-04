import { describe, expect, it } from 'vitest';
import { context, script } from './fixture';
import { parseTutorial } from './script';

/** The fixture's script with `change` applied to a copy. */
function broken(change: (s: ReturnType<typeof script> & { steps: Record<string, Record<string, unknown>[]> }) => void): unknown {
  const s = structuredClone(script()) as ReturnType<typeof script> & { steps: Record<string, Record<string, unknown>[]> };
  change(s);
  return s;
}

describe('parseTutorial', () => {
  it('reads a script, with names resolved to indices', () => {
    const parsed = parseTutorial(script(), context());
    expect(parsed.mission).toBe('lesson');
    expect(parsed.seed).toBe(7n);
    expect(parsed.steps.map((s) => `${s.stage}:${s.id}`)).toEqual([
      'prep:hello',
      'prep:rifle',
      'prep:go',
      'assault:wait',
      'assault:lost',
      'assault:barrage',
      'assault:rest',
      'debrief:medal',
      'debrief:end',
    ]);
    const rifle = parsed.steps[1];
    expect(rifle?.act).toEqual({ kind: 'do', order: { kind: 'deploy', unit: 0, in: { kind: 'sector', sector: 0 }, building: undefined }, hint: 'Drag a zone in A.', others: 'drop' });
    expect(rifle?.show).toEqual([{ kind: 'ui', anchor: 'palette.rifle_squad' }, { kind: 'sectors', sectors: [0] }]);
    expect(parsed.steps[3]?.then).toEqual({ until: { kind: 'sectorTaken', by: 'attacker', sector: undefined }, max: 10, watch: 2, pace: 'fast' });
  });

  it.each<[string, (s: Parameters<Parameters<typeof broken>[0]>[0]) => void, string]>([
    ['an unknown mission', (s) => (s.mission = 'nowhere'), 'mission: "nowhere" is not a mission the client has'],
    ['an unknown next mission', (s) => (s.next = 'later'), 'next: "later" is not a mission the client has'],
    ['an unknown unit', (s) => ((s.steps.prep?.[1]?.act as Record<string, Record<string, unknown>>).order!.unit = 'tank'), 'step "rifle".act.order.unit: no unit "tank"'],
    ['a unit not for sale', (s) => ((s.steps.prep?.[1]?.act as Record<string, Record<string, unknown>>).order!.unit = 'mg_team'), `step "rifle".act.order.unit: "mg_team" isn't for sale`],
    ['an unknown sector', (s) => ((s.steps.prep?.[1]?.act as Record<string, Record<string, unknown>>).order!.in = 'Sector C'), 'step "rifle".act.order.in: no sector "Sector C"'],
    ['an unknown anchor', (s) => (s.steps.debrief![0]!.show = [{ kind: 'ui', anchor: 'trophy' }]), 'step "medal".show[0].anchor: no UI anchor "trophy"'],
    ['a palette anchor not for sale', (s) => (s.steps.prep![1]!.show = [{ kind: 'ui', anchor: 'palette.mg_team' }]), `"mg_team" isn't for sale`],
    ['an unknown bridge', (s) => (s.steps.debrief![0]!.show = [{ kind: 'bridge', bridge: 'Barn' }]), 'step "medal".show[0].bridge: no bridge "Barn"'],
    ['an ability the player hasn’t', (s) => ((s.steps.assault?.[2]?.act as Record<string, Record<string, unknown>>).order!.ability = 'air_strike'), `the player hasn't "air_strike"`],
    ['a wait without a max', (s) => (s.steps.assault![0]!.then = { until: { kind: 'resolved' } }), 'step "wait".then.max: every wait needs a max'],
    ['impacts after a read', (s) => (s.steps.assault![0]!.then = { until: { kind: 'impacts' }, max: 5 }), 'step "wait".then.until: impacts needs a useAbility step'],
    ['a step id used twice', (s) => (s.steps.assault![0]!.id = 'hello'), 'step "hello": the id is used twice'],
    ['an end before the last step', (s) => (s.steps.prep![0]!.act = 'end'), 'step "hello".act: only the last step ends'],
    ['too long a text', (s) => (s.steps.prep![0]!.text = 'x'.repeat(241)), 'step "hello".text: is 241 characters'],
    ['casts the points don’t cover', (s) => s.steps.assault!.push({ id: 'again', text: 'Again.', act: { kind: 'do', order: { kind: 'useAbility', ability: 'artillery_barrage' }, hint: 'h' } }), 'starts with 3 command points; the steps\' casts cost 6'],
  ])('names %s', (_, change, message) => {
    expect(() => parseTutorial(broken(change), context())).toThrow(message);
  });
});
