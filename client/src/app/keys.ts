// One key map (plan M11.1, Decision 14): which action a key press is, by screen, phase and
// whether a tool is armed. Pure; `start.ts` has the one listener that carries it out. WASD
// and the arrows pan the camera, so the palette is on the digits. The keys are the labels
// in `state/keys.ts`, the same ones the hints show.
import type { Phase } from '../bridge/snapshot';
import { KEYS, type KeyAction } from '../state/keys';
import type { Screen } from '../state/store';

export type Action =
  | { kind: KeyAction }
  /** Units, then structures (prep), or the abilities (the assault), by position. */
  | { kind: 'slot'; index: number }
  /** ← → on the mission list. */
  | { kind: 'nextCard'; by: 1 | -1 };

/** How many palette slots prep has keys for, and abilities the assault has (a mission gives a
 * side at most 9: the sim's `MAX_ABILITIES`). */
const PREP_SLOTS = 7;
const ABILITY_SLOTS = 9;

/** `KeyboardEvent.key` as the table writes it: `Esc`, `Delete`, letters upper case. */
export function keyLabel(key: string): string {
  switch (key) {
    case 'Escape':
      return 'Esc';
    case 'Backspace':
      return 'Delete';
    default:
      return key.length === 1 ? key.toUpperCase() : key;
  }
}

/** The first of `actions` whose key is `label`. */
function match(label: string, actions: readonly KeyAction[]): Action | undefined {
  const found = actions.find((a) => KEYS[a] === label);
  return found && { kind: found };
}

/** A digit's slot (`1` → 0), if it's within `count`. */
function slot(label: string, count: number): Action | undefined {
  const n = /^[1-9]$/.test(label) ? Number(label) : 0;
  return n >= 1 && n <= count ? { kind: 'slot', index: n - 1 } : undefined;
}

/**
 * The action of `key` (`KeyboardEvent.key`) on `screen`. In a battle, `phase` picks prep's
 * or the assault's keys, and Esc puts an armed tool (or the selection) away before it opens
 * the menu. Undefined: the key does nothing here (the camera may still use it).
 */
export function actionFor(screen: Screen, phase: Phase | undefined, key: string, toolArmed: boolean): Action | undefined {
  const label = keyLabel(key);
  switch (screen.kind) {
    case 'loading':
      return undefined;
    case 'title':
      return screen.overlay === 'settings' ? match(label, ['back']) : match(label, ['continue', 'tutorial', 'missions', 'settings', 'quit']);
    case 'missions':
      if (key === 'ArrowLeft' || key === 'ArrowUp') return { kind: 'nextCard', by: -1 };
      if (key === 'ArrowRight' || key === 'ArrowDown') return { kind: 'nextCard', by: 1 };
      return match(label, ['back', 'play']);
    case 'briefing':
      return match(label, ['toPrep', 'back']);
    case 'debrief':
      return screen.mode === 'tutorial' ? match(label, ['playNext', 'debriefMissions']) : match(label, ['tryAgain', 'changeDefense', 'debriefMissions']);
    case 'battle':
      switch (screen.overlay) {
        case 'pause':
          return match(label, ['resume', 'restart']);
        case 'settings':
          return match(label, ['back']);
        case 'radioLog':
          return match(label, ['radioLog', 'back', 'frameMeter', 'debug']);
        case 'none':
          if (label === KEYS.cancel && toolArmed) return { kind: 'cancel' };
          if (phase === 'prep') return slot(label, PREP_SLOTS) ?? match(label, ['turn', 'sell', 'startAssault', 'menu', 'frameMeter', 'debug']);
          if (phase === 'assault') {
            return slot(label, ABILITY_SLOTS) ?? match(label, ['hold', 'recruit', 'slower', 'faster', 'radioLog', 'menu', 'frameMeter', 'debug']);
          }
          return match(label, ['menu', 'frameMeter', 'debug']);
      }
  }
}
