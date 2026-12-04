// The best medal per mission, stored under `zeroline.best` as `{ [missionId]: tier }`. A
// win writes it when it beats the stored one; a loss writes nothing. And whether the
// tutorial was finished, under `zeroline.tutorial`.
import type { Tier } from '../bridge/protocol';
import type { BestMedals, MissionId, TutorialProgress } from '../state/store';
import { type Persist, readJson } from './persist';

export const BEST_KEY = 'zeroline.best';

const ORDER: readonly Tier[] = ['bronze', 'silver', 'gold', 'platinum', 'diamond'];

function isTier(value: unknown): value is Tier {
  return typeof value === 'string' && (ORDER as readonly string[]).includes(value);
}

export function loadBest(persist: Persist): BestMedals {
  const stored = readJson(persist, BEST_KEY);
  if (typeof stored !== 'object' || stored === null) return {};
  const best: Record<MissionId, Tier> = {};
  for (const [mission, tier] of Object.entries(stored)) if (isTier(tier)) best[mission] = tier;
  return best;
}

/** `best` with `tier` for `mission` if it beats the one there; the same object if not. */
export function withMedal(best: BestMedals, mission: MissionId, tier: Tier): BestMedals {
  const old = best[mission];
  if (old !== undefined && ORDER.indexOf(old) >= ORDER.indexOf(tier)) return best;
  return { ...best, [mission]: tier };
}

/** Records a win's medal: stored and returned when it's better, else nothing changes. */
export function recordMedal(persist: Persist, best: BestMedals, mission: MissionId, tier: Tier): BestMedals {
  const next = withMedal(best, mission, tier);
  if (next !== best) persist.write(BEST_KEY, JSON.stringify(next));
  return next;
}

/** Whether the tutorial was played to its last card, stored as `"done"`. */
export const TUTORIAL_KEY = 'zeroline.tutorial';

export function loadTutorialProgress(persist: Persist): TutorialProgress {
  return persist.read(TUTORIAL_KEY) === 'done' ? 'done' : 'new';
}

/** The tutorial's last card was reached. */
export function recordTutorialDone(persist: Persist): TutorialProgress {
  persist.write(TUTORIAL_KEY, 'done');
  return 'done';
}
