import { KEYS } from '../../state/keys';
import { type MissionView, type SelectionView, type ToolState, useViewModel } from '../../state/store';

/** What to do with the selection. */
export function selectedText(s: SelectionView): string {
  switch (s.kind) {
    case 'squad':
      return `${s.name} · click a zone or building, or drag a zone · Delete sells it`;
    case 'zone':
      return `Zone · ${s.squads === 1 ? '1 squad' : `${s.squads} squads`} · Delete erases it`;
    case 'structure':
      return `${s.name} · Delete sells it`;
  }
}

/** What the armed tool does: its item's name and how to place it. */
export function toolHint(tool: ToolState, mission: MissionView): { name: string; how: string } | undefined {
  switch (tool.kind) {
    case 'deploy': {
      const name = mission.units.find((u) => u.index === tool.unit)?.name ?? 'Squad';
      return { name, how: 'drag on the map to draw its zone, or click a zone or building' };
    }
    case 'build': {
      const item = mission.structures.find((s) => s.index === tool.structure);
      const name = item?.name ?? 'Structure';
      if (tool.line) return { name, how: `${Math.round(tool.line.meters)} m · ${tool.line.cost}` };
      const drag = item?.shape === 'line' ? ' · drag for a line' : '';
      return { name, how: `click to place${drag} · ${KEYS.turn} turns it` };
    }
    default:
      return undefined;
  }
}

/** Prep, bottom center, dark: the armed tool's hint, the selection's, or why the last order
 * was refused (in red); `Right-click or Esc cancels` while a tool is armed. */
export function HintBar() {
  const mission = useViewModel((vm) => vm.mission);
  const tool = useViewModel((vm) => vm.tool);
  const notice = useViewModel((vm) => vm.notice);
  const selection = useViewModel((vm) => vm.selection);
  if (mission?.phase !== 'prep') return null;
  const hint = toolHint(tool, mission);
  let line;
  if (notice) line = notice;
  else if (hint) {
    line = (
      <>
        <b>{hint.name}</b> · {hint.how}
      </>
    );
  } else if (selection) line = selectedText(selection);
  else line = `Pick a unit or structure to place it · ${KEYS.startAssault} starts the assault`;
  return (
    <div className="hint-bar" data-hud-panel="Hints">
      <span className={notice ? 'hint-line refused' : 'hint-line'} data-testid="notice">
        {line}
      </span>
      {hint && (
        <span className="hint-cancel">Right-click or {KEYS.cancel} cancels</span>
      )}
    </div>
  );
}
