// Line icons from the design canvas, 24 × 24, stroked in the current color.

const PATHS = {
  radio: 'M8 7V2M6 7h12a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zM8 11h8M8 15h2M14 15h2M8 18h2M14 18h2',
  barrage: 'M12 3v4M12 17v4M3 12h4M17 12h4M12 12m-6 0a6 6 0 1 0 12 0a6 6 0 1 0 -12 0',
  drone:
    'M8 8l8 8M16 8l-8 8M6 6m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M18 6m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M6 18m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M18 18m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0',
  airStrike: 'M12 2.5l1.6 7 7.4 3.5v2l-7.4-1.8-.8 5 2.7 1.8v1.6l-3.5-.9-3.5.9v-1.6l2.7-1.8-.8-5-7.4 1.8v-2l7.4-3.5z',
  generic: 'M12 12m-8 0a8 8 0 1 0 16 0a8 8 0 1 0 -16 0M12 8v8M8 12h8',
  clock: 'M12 13m-8 0a8 8 0 1 0 16 0a8 8 0 1 0 -16 0M12 9v4l2.5 1.5M9.5 2.5h5',
} as const;

export type IconName = keyof typeof PATHS;

/** The icon of an ability, by its id; a generic one for an id without its own. */
export function abilityIcon(id: string): IconName {
  switch (id) {
    case 'artillery_barrage':
      return 'barrage';
    case 'recon_drone':
      return 'drone';
    case 'air_strike':
      return 'airStrike';
    default:
      return 'generic';
  }
}

export function Icon({ name, size = 22 }: { name: IconName; size?: number }) {
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={PATHS[name]} />
    </svg>
  );
}
