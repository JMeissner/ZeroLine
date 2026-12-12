import { describe, expect, it } from 'vitest';
import type { Phase } from '../bridge/snapshot';
import type { Screen } from '../state/store';
import { type Action, actionFor } from './keys';

const TITLE: Screen = { kind: 'title', overlay: 'none' };
const BATTLE: Screen = { kind: 'battle', mission: 'm', mode: 'mission', overlay: 'none' };
const on = (overlay: 'pause' | 'settings' | 'radioLog'): Screen => ({ ...BATTLE, overlay });

const CASES: [string, Screen, Phase | undefined, string, boolean, Action | undefined][] = [
  ['title Enter', TITLE, undefined, 'Enter', false, { kind: 'continue' }],
  ['title M', TITLE, undefined, 'm', false, { kind: 'missions' }],
  ['title S', TITLE, undefined, 's', false, { kind: 'settings' }],
  ['title Q', TITLE, undefined, 'q', false, { kind: 'quit' }],
  ['title T', TITLE, undefined, 't', false, { kind: 'tutorial' }],
  ['title W (not a pan here, nothing)', TITLE, undefined, 'w', false, undefined],
  ['title settings Esc', { kind: 'title', overlay: 'settings' }, undefined, 'Escape', false, { kind: 'back' }],
  ['missions Esc', { kind: 'missions' }, undefined, 'Escape', false, { kind: 'back' }],
  ['missions Enter', { kind: 'missions' }, undefined, 'Enter', false, { kind: 'play' }],
  ['missions →', { kind: 'missions' }, undefined, 'ArrowRight', false, { kind: 'nextCard', by: 1 }],
  ['missions ←', { kind: 'missions' }, undefined, 'ArrowLeft', false, { kind: 'nextCard', by: -1 }],
  ['missions ↓', { kind: 'missions' }, undefined, 'ArrowDown', false, { kind: 'nextCard', by: 1 }],
  ['missions ↑', { kind: 'missions' }, undefined, 'ArrowUp', false, { kind: 'nextCard', by: -1 }],
  ['briefing Enter', { kind: 'briefing', mission: 'm' }, 'prep', 'Enter', false, { kind: 'toPrep' }],
  ['briefing Esc', { kind: 'briefing', mission: 'm' }, 'prep', 'Escape', false, { kind: 'back' }],
  ['prep 1', BATTLE, 'prep', '1', false, { kind: 'slot', index: 0 }],
  ['prep 7', BATTLE, 'prep', '7', false, { kind: 'slot', index: 6 }],
  ['prep 8', BATTLE, 'prep', '8', false, undefined],
  ['prep R', BATTLE, 'prep', 'r', true, { kind: 'turn' }],
  ['prep Delete', BATTLE, 'prep', 'Delete', false, { kind: 'sell' }],
  ['prep Backspace', BATTLE, 'prep', 'Backspace', false, { kind: 'sell' }],
  ['prep Enter', BATTLE, 'prep', 'Enter', false, { kind: 'startAssault' }],
  ['prep Esc with a tool', BATTLE, 'prep', 'Escape', true, { kind: 'cancel' }],
  ['prep Esc without', BATTLE, 'prep', 'Escape', false, { kind: 'menu' }],
  ['prep WASD pans', BATTLE, 'prep', 'a', false, undefined],
  ['assault 1', BATTLE, 'assault', '1', false, { kind: 'slot', index: 0 }],
  ['assault 3', BATTLE, 'assault', '3', false, { kind: 'slot', index: 2 }],
  ['assault 9', BATTLE, 'assault', '9', false, { kind: 'slot', index: 8 }],
  ['assault 0', BATTLE, 'assault', '0', false, undefined],
  ['assault H', BATTLE, 'assault', 'h', false, { kind: 'hold' }],
  ['assault [', BATTLE, 'assault', '[', false, { kind: 'slower' }],
  ['assault ]', BATTLE, 'assault', ']', false, { kind: 'faster' }],
  ['assault Tab', BATTLE, 'assault', 'Tab', false, { kind: 'radioLog' }],
  ['assault Enter', BATTLE, 'assault', 'Enter', false, undefined],
  ['assault Esc with a tool', BATTLE, 'assault', 'Escape', true, { kind: 'cancel' }],
  ['assault Esc', BATTLE, 'assault', 'Escape', false, { kind: 'menu' }],
  ['battle F3', BATTLE, 'assault', 'F3', false, { kind: 'debug' }],
  ['prep F2', BATTLE, 'prep', 'F2', false, { kind: 'frameMeter' }],
  ['assault F2', BATTLE, 'assault', 'F2', false, { kind: 'frameMeter' }],
  ['radio log Tab', on('radioLog'), 'assault', 'Tab', false, { kind: 'radioLog' }],
  ['radio log Esc', on('radioLog'), 'assault', 'Escape', false, { kind: 'back' }],
  ['pause Esc', on('pause'), 'assault', 'Escape', false, { kind: 'resume' }],
  ['pause R', on('pause'), 'prep', 'r', false, { kind: 'restart' }],
  ['pause 1', on('pause'), 'assault', '1', false, undefined],
  ['battle settings Esc', on('settings'), 'assault', 'Escape', false, { kind: 'back' }],
  ['debrief R', { kind: 'debrief', mission: 'm', mode: 'mission' }, 'resolved', 'r', false, { kind: 'tryAgain' }],
  ['debrief P', { kind: 'debrief', mission: 'm', mode: 'mission' }, 'resolved', 'p', false, { kind: 'changeDefense' }],
  ['debrief M', { kind: 'debrief', mission: 'm', mode: 'mission' }, 'resolved', 'm', false, { kind: 'debriefMissions' }],
  ['tutorial debrief Enter', { kind: 'debrief', mission: 'm', mode: 'tutorial' }, 'resolved', 'Enter', false, { kind: 'playNext' }],
  ['tutorial debrief M', { kind: 'debrief', mission: 'm', mode: 'tutorial' }, 'resolved', 'm', false, { kind: 'debriefMissions' }],
  ['tutorial debrief R (no Try again)', { kind: 'debrief', mission: 'm', mode: 'tutorial' }, 'resolved', 'r', false, undefined],
  ['loading', { kind: 'loading' }, undefined, 'Enter', false, undefined],
];

describe('the key map', () => {
  it.each(CASES)('%s', (_, screen, phase, key, armed, action) => {
    expect(actionFor(screen, phase, key, armed)).toEqual(action);
  });
});
