import type { Tier } from '../../bridge/protocol';

/** The five tiers, lowest first. */
export const TIERS: readonly Tier[] = ['bronze', 'silver', 'gold', 'platinum', 'diamond'];

export const TIER_NAMES: Record<Tier, string> = {
  bronze: 'Bronze',
  silver: 'Silver',
  gold: 'Gold',
  platinum: 'Platinum',
  diamond: 'Diamond',
};

export type MedalProps = {
  tier: Tier;
  state: 'earned' | 'empty';
  size?: 'normal' | 'small';
};

/** One medal: a small diamond, in the tier's color when earned, grey when not. */
export function Medal({ tier, state, size = 'normal' }: MedalProps) {
  return (
    <span
      className={size === 'small' ? 'medal medal-small' : 'medal'}
      data-tier={tier}
      data-state={state}
      role="img"
      aria-label={`${TIER_NAMES[tier]}${state === 'earned' ? '' : ' (not earned)'}`}
    />
  );
}

/** The five medals in a row, filled up to `best` (all empty without one). */
export function MedalRow({ best }: { best: Tier | undefined }) {
  const reached = best === undefined ? -1 : TIERS.indexOf(best);
  return (
    <span className="medals">
      {TIERS.map((tier, i) => (
        <Medal key={tier} tier={tier} state={i <= reached ? 'earned' : 'empty'} />
      ))}
    </span>
  );
}
