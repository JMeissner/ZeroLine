import type { MapDef, MissionSetup, ObjectiveDef, WaveGroupDef } from '../../bridge/protocol';
import { CONTENT } from '../content';
import { addGroup, addWave, arrivals, DEFAULT_SUPPLIES, prepOf, removeGroup, removeWave, setAttack, setGroup, setObjectiveKind, setPrep, setSupplies } from '../mission/edits';
import type { EditorActions } from './actions';

type Props = { doc: MissionSetup; map: MapDef; actions: EditorActions };

const NAME_CHARS = 40;
const TEXT_CHARS = 400;

const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;
const toggled = (list: readonly string[], item: string) => (list.includes(item) ? list.filter((x) => x !== item) : [...list, item]);
const names = (list: readonly string[]) => (list.length === 0 ? 'none' : list.join(', '));

/** The open mission's fields. Sectors, bridges and homes are set by the mission tools on the
 * map; each field carries its path (`data-field`) so a problem can point at it. */
export function MissionForm({ doc, map, actions }: Props) {
  const change = (next: MissionSetup, label: string) => actions.onMissionChange(next, label);
  const prep = prepOf(doc);
  const entries = map.entries.map((e) => e.name);
  const units = CONTENT.units.map((u) => u.id);
  return (
    <section className="ed-panel ed-mission-form" aria-label="Mission">
      <h2>Mission</h2>
      <Briefing doc={doc} change={change} />

      <h3>Sides</h3>
      <p data-field="territory" tabIndex={-1}>
        Defender: {names(doc.territory.defender)}
        <br />
        Attacker: {names(doc.territory.attacker)}
      </p>
      <p className="ed-hint" data-field="home" tabIndex={-1}>
        Homes: defender ({doc.home.defender.x}, {doc.home.defender.y}), attacker ({doc.home.attacker.x}, {doc.home.attacker.y}). Territory, Deploy, Keep, Bridges, the homes and the command post are clicked on the map.
      </p>
      <p data-field="commandPost.at" tabIndex={-1}>
        Command post: {doc.commandPost ? `(${doc.commandPost.at.x}, ${doc.commandPost.at.y})` : 'none'}
      </p>

      <Objective doc={doc} change={change} />

      {prep && (
        <>
          <h3>Prep</h3>
          <Num label="Budget" field="start.budget" value={prep.budget} onChange={(budget) => change(setPrep(doc, { budget }), 'Budget')} />
          <p data-field="start.deploy" tabIndex={-1}>
            Deploy in: {names(prep.deploy)}
          </p>
          <Checks label="Units for sale" field="start.units" options={units} chosen={prep.units} onChange={(u) => change(setPrep(doc, { units: u }), 'Units')} />
          <Checks
            label="Structures for sale"
            field="start.structures"
            options={CONTENT.structures.filter((s) => s.base === undefined).map((s) => s.id)}
            chosen={prep.structures}
            onChange={(s) => change(setPrep(doc, { structures: s }), 'Structures')}
          />
        </>
      )}

      <Supplies doc={doc} change={change} />

      <h3>Attack</h3>
      <label className="ed-field">
        <span>Doctrine</span>
        <select data-field="attack.doctrine" value={doc.attack?.doctrine ?? 'none'} onChange={(e) => change(setAttack(doc, { doctrine: e.target.value }), 'Doctrine')}>
          <option value="none">none (scripted waves)</option>
          {CONTENT.doctrines.map((d) => (
            <option key={d.id}>{d.id}</option>
          ))}
        </select>
      </label>
      <Num label="Seconds between waves" field="attack.interval" value={doc.attack?.interval ?? 60} onChange={(interval) => change(setAttack(doc, { interval }), 'Interval')} />
      <Waves doc={doc} entries={entries} units={units} change={change} />

      <h3>Abilities</h3>
      {(['defender', 'attacker'] as const).map((side) => (
        <SideAbilities key={side} side={side} doc={doc} airEntries={(map.airEntries ?? []).map((e) => e.name)} change={change} />
      ))}
    </section>
  );
}

function Briefing({ doc, change }: { doc: MissionSetup; change: (m: MissionSetup, label: string) => void }) {
  const b = doc.briefing ?? { name: '', text: '' };
  return (
    <>
      <label className="ed-field">
        <span>
          Name <span className="ed-count">{b.name.length}/{NAME_CHARS}</span>
        </span>
        <input type="text" data-field="briefing.name" maxLength={NAME_CHARS * 2} value={b.name} onChange={(e) => change({ ...doc, briefing: { ...b, name: e.target.value } }, 'Name')} />
      </label>
      <label className="ed-field ed-field-tall">
        <span>
          Briefing <span className="ed-count">{b.text.length}/{TEXT_CHARS}</span>
        </span>
        <textarea data-field="briefing.text" rows={4} value={b.text} onChange={(e) => change({ ...doc, briefing: { ...b, text: e.target.value } }, 'Briefing')} />
      </label>
    </>
  );
}

function Objective({ doc, change }: { doc: MissionSetup; change: (m: MissionSetup, label: string) => void }) {
  const o = doc.objective;
  const score = doc.score;
  const setO = (next: ObjectiveDef) => change({ ...doc, objective: next }, 'Objective');
  return (
    <>
      <h3>Objective</h3>
      <label className="ed-field">
        <span>Kind</span>
        <select data-field="objective" value={o?.kind ?? 'none'} onChange={(e) => change(setObjectiveKind(doc, e.target.value as ObjectiveDef['kind'] | 'none'), 'Objective')}>
          <option value="none">none (never ends)</option>
          <option value="holdTheLine">hold the line</option>
          <option value="demolish">demolish</option>
        </select>
      </label>
      {o && (
        <>
          <Num label="Seconds" field="objective.seconds" value={o.seconds} onChange={(seconds) => setO({ ...o, seconds })} />
          <p data-field="objective.keep" tabIndex={-1}>
            Keep: {names(o.keep)}
          </p>
          {o.kind === 'demolish' && (
            <p data-field="objective.bridges" tabIndex={-1}>
              Blow: {names(o.bridges)}
            </p>
          )}
        </>
      )}
      {score && (
        <>
          <h3>Score</h3>
          <div className="ed-grid2">
            {(['held', 'retaken', 'kept', 'supplies', 'secondsLeft'] as const).map((k) => (
              <Num key={k} label={`per ${k}`} field={`score.per.${k}`} value={score.per[k]} onChange={(v) => change({ ...doc, score: { ...score, per: { ...score.per, [k]: v } } }, 'Score')} />
            ))}
            {(['silver', 'gold', 'platinum', 'diamond'] as const).map((k) => (
              <Num key={k} label={k} field="score.tiers" value={score.tiers[k]} onChange={(v) => change({ ...doc, score: { ...score, tiers: { ...score.tiers, [k]: v } } }, 'Tiers')} />
            ))}
          </div>
        </>
      )}
    </>
  );
}

function Supplies({ doc, change }: { doc: MissionSetup; change: (m: MissionSetup, label: string) => void }) {
  const s = { ...DEFAULT_SUPPLIES, ...doc.supplies };
  const set = (fields: Parameters<typeof setSupplies>[1]) => change(setSupplies(doc, fields), 'Supplies');
  return (
    <>
      <h3>Supplies</h3>
      <div className="ed-grid2">
        <Num label="bounty" field="supplies.bounty" value={s.bounty ?? 0} onChange={(bounty) => set({ bounty })} />
        <Num label="attacker start" field="supplies.attacker.start" value={doc.supplies?.attacker?.start ?? 0} onChange={(start) => set({ attacker: { start } })} />
        {(['defender', 'attacker'] as const).map((side) => (
          <Num
            key={side}
            label={`most ${side} squads`}
            field={`supplies.maxSquads.${side}`}
            value={s.maxSquads[side]}
            onChange={(most) => set({ maxSquads: { ...s.maxSquads, [side]: most } })}
          />
        ))}
      </div>
    </>
  );
}

function Waves({ doc, entries, units, change }: { doc: MissionSetup; entries: string[]; units: string[]; change: (m: MissionSetup, label: string) => void }) {
  const waves = doc.attack?.waves ?? [];
  const at = arrivals(doc);
  const first: WaveGroupDef = { unit: units[0] ?? '', count: 1, from: entries[0] ?? '' };
  return (
    <div className="ed-waves" data-field="attack.waves" tabIndex={-1}>
      <div className="ed-timeline" aria-label="Timeline">
        {waves.map((w, i) => (
          <span key={i} title={`Wave ${i + 1} at ${clock(at[i] ?? 0)}`}>
            {clock(at[i] ?? 0)} · {w.groups.reduce((n, g) => n + g.count, 0)} squads
          </span>
        ))}
      </div>
      {waves.map((wave, w) => (
        <fieldset key={w} className="ed-wave">
          <legend>
            Wave {w + 1} <span className="ed-count">at {clock(at[w] ?? 0)}</span>
            <button type="button" className="ed-icon" title="Remove the wave" onClick={() => change(removeWave(doc, w), 'Remove wave')}>
              ×
            </button>
          </legend>
          {wave.groups.map((g, i) => {
            const path = `attack.waves[${w}].groups[${i}]`;
            const set = (next: Partial<WaveGroupDef>) => change(setGroup(doc, w, i, { ...g, ...next }), 'Wave');
            return (
              <div key={i} className="ed-group" aria-label={`Wave ${w + 1} group ${i + 1}`}>
                <select aria-label="Unit" data-field={`${path}.unit`} value={g.unit} onChange={(e) => set({ unit: e.target.value })}>
                  {(units.includes(g.unit) ? units : [g.unit, ...units]).map((u) => (
                    <option key={u}>{u}</option>
                  ))}
                </select>
                <input aria-label="Squads" type="number" min={1} data-field={`${path}.count`} value={g.count} onChange={(e) => set({ count: Math.max(0, Math.round(Number(e.target.value))) })} />
                <select aria-label="Entry" data-field={`${path}.from`} value={g.from} onChange={(e) => set({ from: e.target.value })}>
                  {(entries.includes(g.from) ? entries : [g.from, ...entries]).map((e) => (
                    <option key={e}>{e}</option>
                  ))}
                </select>
                <button type="button" className="ed-icon" title="Remove the group" onClick={() => change(removeGroup(doc, w, i), 'Remove group')}>
                  ×
                </button>
              </div>
            );
          })}
          <button type="button" className="btn btn-quiet" onClick={() => change(addGroup(doc, w, wave.groups.at(-1) ?? first), 'Add group')}>
            Add group
          </button>
        </fieldset>
      ))}
      <button type="button" className="btn btn-secondary" onClick={() => change(addWave(doc, first.from, first.unit), 'Add wave')}>
        Add wave
      </button>
    </div>
  );
}

function SideAbilities({
  side,
  doc,
  airEntries,
  change,
}: {
  side: 'defender' | 'attacker';
  doc: MissionSetup;
  /** The map's air entries, by name. */
  airEntries: string[];
  change: (m: MissionSetup, label: string) => void;
}) {
  const a = doc.abilities?.[side];
  const set = (next: typeof a) => {
    const abilities = { ...doc.abilities };
    if (next) abilities[side] = next;
    else delete abilities[side];
    change({ ...doc, abilities }, `${side} abilities`);
  };
  return (
    <fieldset className="ed-side-abilities">
      <legend>
        <label className="ed-check">
          <input type="checkbox" checked={!!a} onChange={(e) => set(e.target.checked ? { use: [] } : undefined)} /> {side}
        </label>
      </legend>
      {a && (
        <>
          <Checks label="Use" field={`abilities.${side}.use`} options={CONTENT.abilities.map((x) => x.id)} chosen={a.use} onChange={(use) => set({ ...a, use })} />
          {airEntries.length > 0 && (
            <Checks
              label="Air entries"
              field={`abilities.${side}.airEntries`}
              options={airEntries}
              chosen={a.airEntries ?? []}
              onChange={(entries) => set(entries.length > 0 ? { ...a, airEntries: entries } : without(a, 'airEntries'))}
            />
          )}
        </>
      )}
    </fieldset>
  );
}

function Num({ label, field, value, onChange }: { label: string; field: string; value: number; onChange: (v: number) => void }) {
  return (
    <label className="ed-field">
      <span>{label}</span>
      <input
        type="number"
        data-field={field}
        step="any"
        value={value}
        onChange={(e) => {
          const v = Number(e.target.value);
          if (e.target.value !== '' && Number.isFinite(v)) onChange(v);
        }}
      />
    </label>
  );
}

function Checks({ label, field, options, chosen, onChange }: { label: string; field: string; options: readonly string[]; chosen: readonly string[]; onChange: (v: string[]) => void }) {
  return (
    <fieldset className="ed-checks" data-field={field} tabIndex={-1}>
      <legend>{label}</legend>
      {options.map((o) => (
        <label key={o} className="ed-check">
          <input type="checkbox" checked={chosen.includes(o)} onChange={() => onChange(toggled(chosen, o))} /> {o}
        </label>
      ))}
    </fieldset>
  );
}

/** `o` without its optional field `key`. */
function without<T extends object, K extends keyof T>(o: T, key: K): Omit<T, K> {
  const copy = { ...o };
  delete copy[key];
  return copy;
}
