import type { ReactNode } from 'react';
import type { ToolChoice } from '../doc/store';
import type { StyleInfo } from '../doc/style';
import type { EditorActions } from './actions';

type Props = { tool: ToolChoice; style: StyleInfo; actions: EditorActions };

/** The tools, each with its kind where it has one. The letter is its key. */
export function Toolbar({ tool, style, actions }: Props) {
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
          kinds(['entry', 'rally', 'staging'], tool.pointKind, (pointKind) => ({ kind: 'point', pointKind: pointKind as 'entry' | 'rally' | 'staging' })),
      )}
      {button({ kind: 'split' }, 'Split sector', 'K')}
      {button({ kind: 'approach' }, 'Approach', 'E')}
      {button({ kind: 'label' }, 'Label', 'T')}
      {button({ kind: 'measure' }, 'Measure', 'M')}
    </nav>
  );
}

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
};
