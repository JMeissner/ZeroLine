// The key for each action, as the hints show it (plan M11.1, Decision 14). `app/keys.ts`
// reads keys against this table, so a hint can't disagree with the key that works. Data
// only.

export const KEYS = {
  // Title
  continue: 'Enter',
  tutorial: 'T',
  missions: 'M',
  settings: 'S',
  quit: 'Q',
  // Missions, briefing, settings, radio log
  back: 'Esc',
  play: 'Enter',
  toPrep: 'Enter',
  // Battle
  menu: 'Esc',
  cancel: 'Esc',
  startAssault: 'Enter',
  turn: 'R',
  sell: 'Delete',
  hold: 'H',
  recruit: 'R',
  slower: '[',
  faster: ']',
  radioLog: 'Tab',
  frameMeter: 'F2',
  debug: 'F3',
  // Pause
  resume: 'Esc',
  restart: 'R',
  // Debrief
  tryAgain: 'R',
  changeDefense: 'P',
  debriefMissions: 'M',
  /** After the tutorial: the mission it leads to. */
  playNext: 'Enter',
} as const;

export type KeyAction = keyof typeof KEYS;

/** The key of a palette item (units first, then structures) or an ability: its position + 1. */
export function slotKey(index: number): string {
  return String(index + 1);
}
