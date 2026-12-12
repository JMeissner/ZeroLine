import type { ReactNode } from 'react';
import type { MapPoint } from '../../bridge/mapSource';
import type { MissionToolChoice, Mode, ToolChoice } from '../doc/store';
import type { Range, StyleInfo } from '../doc/style';
import type { EditorActions } from './actions';

type Props = { mode: Mode; tool: ToolChoice; missionTool: MissionToolChoice; style: StyleInfo; ranges: readonly Range[]; actions: EditorActions };

/** The tools, each with its kind where it has one. The letter is its key. In Missions mode,
 * the mission tools instead. */
export function Toolbar({ mode, tool, missionTool, style, ranges, actions }: Props) {
  if (mode === 'missions') return <MissionToolbar tool={missionTool} actions={actions} />;
  const button = (choice: ToolChoice, label: string, key: string, children?: ReactNode) => (
    <div className="ed-tool" key={label}>
      <button type="button" className="ed-tool-button" aria-pressed={tool.kind === choice.kind} title={`${label} (${key})`} onClick={() => actions.onTool(choice)}>
        <span>{label}</span>
        <kbd>{key}</kbd>
      </button>
      {tool.kind === choice.kind && children}
    </div>
  );
  const kinds = (values: readonly string[], value: string, pick: (v: string) => ToolChoice) => (
    <select aria-label="Kind" value={value} onChange={(e) => actions.onTool(pick(e.target.value))}>
      {values.map((v) => (
        <option key={v}>{v}</option>
      ))}
    </select>
  );
  const roadClasses = Object.keys(style.roadClasses);
  return (
    <nav className="ed-toolbar" aria-label="Tools">
      {button({ kind: 'select' }, 'Select', 'V')}
      {button({ kind: 'road', roadClass: 'secondary' }, 'Road', 'R', tool.kind === 'road' && kinds(roadClasses, tool.roadClass, (roadClass) => ({ kind: 'road', roadClass })))}
      {button({ kind: 'area', areaKind: 'forest' }, 'Area', 'F', tool.kind === 'area' && kinds(style.areaKinds, tool.areaKind, (areaKind) => ({ kind: 'area', areaKind })))}
      {button({ kind: 'hill' }, 'Hill', 'H')}
      {button({ kind: 'line', lineKind: 'river' }, 'Line', 'L', tool.kind === 'line' && kinds(style.lineKinds, tool.lineKind, (lineKind) => ({ kind: 'line', lineKind })))}
      {button({ kind: 'building' }, 'Building', 'B')}
      {button({ kind: 'bridge' }, 'Bridge', 'G')}
      {button(
        { kind: 'point', pointKind: 'entry' },
        'Point',
        'P',
        tool.kind === 'point' &&
          kinds(['entry', 'rally', 'staging', 'airEntry'], tool.pointKind, (pointKind) => ({ kind: 'point', pointKind: pointKind as MapPoint['kind'] })),
      )}
      {button({ kind: 'split' }, 'Split sector', 'K')}
      {button({ kind: 'approach' }, 'Approach', 'E')}
      {button({ kind: 'label' }, 'Label', 'T')}
      {button({ kind: 'measure' }, 'Measure', 'M')}
      {button({ kind: 'template', step: 'arrange' }, 'Template', 'I')}
      {button(
        { kind: 'sight', range: DEFAULT_SIGHT },
        'Sight',
        'O',
        tool.kind === 'sight' && (
          <select aria-label="Range" value={tool.range} onChange={(e) => actions.onTool({ kind: 'sight', range: Number(e.target.value) })}>
            {ranges.map((r) => (
              <option key={r.range} value={r.range}>
                {r.range} m · {r.name}
              </option>
            ))}
          </select>
        ),
      )}
    </nav>
  );
}

/** What a click on the map changes in the open mission. */
function MissionToolbar({ tool, actions }: { tool: MissionToolChoice; actions: EditorActions }) {
  const same = (a: MissionToolChoice, b: MissionToolChoice) => a.kind === b.kind && (a.kind !== 'home' || (b.kind === 'home' && a.side === b.side));
  const button = (choice: MissionToolChoice, label: string, title: string) => (
    <div className="ed-tool" key={label}>
      <button type="button" className="ed-tool-button" aria-pressed={same(tool, choice)} title={title} onClick={() => actions.onMissionTool(choice)}>
        <span>{label}</span>
      </button>
    </div>
  );
  return (
    <nav className="ed-toolbar" aria-label="Mission tools">
      {button({ kind: 'territory' }, 'Territory', 'Click a sector to pass it to the other side')}
      {button({ kind: 'deploy' }, 'Deploy', 'Click a defender’s sector to let the player deploy there')}
      {button({ kind: 'keep' }, 'Keep', 'Click a defender’s sector the objective keeps')}
      {button({ kind: 'demolish' }, 'Bridges', 'Click a bridge to make it a demolish target')}
      {button({ kind: 'home', side: 'defender' }, 'Defender home', 'Click or drag where the defender’s shaken squads go')}
      {button({ kind: 'commandPost' }, 'Command post', 'Click or drag where the player’s command post stands')}
      {button({ kind: 'home', side: 'attacker' }, 'Attacker home', 'Click or drag where the attacker’s shaken squads go')}
    </nav>
  );
}

/** A rifle squad's sight. */
export const DEFAULT_SIGHT = 140;

/** The tool each letter picks (W, A, S and D pan, as in the game). */
export const TOOL_KEYS: Record<string, ToolChoice> = {
  v: { kind: 'select' },
  r: { kind: 'road', roadClass: 'secondary' },
  f: { kind: 'area', areaKind: 'forest' },
  h: { kind: 'hill' },
  l: { kind: 'line', lineKind: 'river' },
  b: { kind: 'building' },
  g: { kind: 'bridge' },
  p: { kind: 'point', pointKind: 'entry' },
  k: { kind: 'split' },
  e: { kind: 'approach' },
  t: { kind: 'label' },
  m: { kind: 'measure' },
  i: { kind: 'template', step: 'arrange' },
  o: { kind: 'sight', range: DEFAULT_SIGHT },
};
