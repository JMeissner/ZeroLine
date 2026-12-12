// Line icons from the design canvas, 24 × 24, stroked in the current color.

const PATHS = {
  radio: 'M8 7V2M6 7h12a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zM8 11h8M8 15h2M14 15h2M8 18h2M14 18h2',
  barrage: 'M12 3v4M12 17v4M3 12h4M17 12h4M12 12m-6 0a6 6 0 1 0 12 0a6 6 0 1 0 -12 0',
  drone:
    'M8 8l8 8M16 8l-8 8M6 6m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M18 6m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M6 18m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M18 18m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0',
  airStrike: 'M12 2.5l1.6 7 7.4 3.5v2l-7.4-1.8-.8 5 2.7 1.8v1.6l-3.5-.9-3.5.9v-1.6l2.7-1.8-.8-5-7.4 1.8v-2l7.4-3.5z',
  rockets: 'M3 15l8-8M6 18l8-8M9 21l8-8M11 7l2-1-1 2M14 10l2-1-1 2M17 13l2-1-1 2M19 5m-2 0a2 2 0 1 0 4 0a2 2 0 1 0 -4 0',
  bomb: 'M9 7h6v7a3 3 0 0 1-6 0zM9 7l-1.5-4h9L15 7M12 20v1.5',
  guidedBomb: 'M9.5 7h5v6a2.5 2.5 0 0 1-5 0zM9.5 7l-1-3h7l-1 3M3 8V3h5M21 8V3h-5M3 16v5h5M21 16v5h-5',
  missile: 'M5 19L18 6l3-3M18 6l-1 4M18 6l-4 1M11 13l-4-1M11 13l1 4M5 19l-2-1M5 19l1 2',
  // A plane seen from above with the rotodome's disc over it.
  awacs: 'M12 2.5v19M4 12.5l8-2.5 8 2.5M8.5 20l3.5-1.5 3.5 1.5M12 14m-3.5 0a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0',
  // A radar scope: a ring, its beam and a blip.
  sweep: 'M12 12m-9 0a9 9 0 1 0 18 0a9 9 0 1 0 -18 0M12 12L18.5 5.8M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0M16 15.5h.01',
  // A small X-wing circling over a crosshair.
  loiter: 'M12 4.5a7.5 7.5 0 0 1 7.5 7.5M12 19.5A7.5 7.5 0 0 1 4.5 12M9 9l6 6M15 9l-6 6M12 2v2.5M12 19.5V22M2 12h2.5M19.5 12H22',
  // Two fighters, one behind the other.
  fighters: 'M8 3l1.2 4.5 4 2v1.5l-4-1-.6 3 1.6 1.2v1.2L8 14.8l-2.2.6v-1.2l1.6-1.2-.6-3-4 1V9.5l4-2zM16 9l1.2 4.5 4 2V17l-4-1-.6 3 1.6 1.2v1.2L16 20.8l-2.2.6v-1.2l1.6-1.2-.6-3-4 1v-1.5l4-2z',
  // A helicopter from above: its body and tail, the rotor's two blades over it.
  gunship: 'M12 5.5c1.8 0 2.8 1.8 2.8 4.2S13.6 14 12 14s-2.8-1.9-2.8-4.3S10.2 5.5 12 5.5zM12 14v7M9.8 21h4.4M4.5 4.5l15 10.5M19.5 4.5L4.5 15',
  // Two rotors on one body, and the way it goes.
  airlift: 'M7 6.5m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0M17 6.5m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0M5.5 6.5h13M4 17h15M15.5 13.5L19 17l-3.5 3.5',
  // A parachute and its man.
  paratroopers: 'M3 11a9 8 0 0 1 18 0zM3 11l8 7M21 11l-8 7M9 11l2.2 7M15 11l-2.2 7M12 20m-1.8 0a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0',
  generic: 'M12 12m-8 0a8 8 0 1 0 16 0a8 8 0 1 0 -16 0M12 8v8M8 12h8',
  // A crate, its lid and the two boards across its side.
  supplies: 'M4 8l8-4 8 4v9l-8 4-8-4zM4 8l8 4 8-4M12 12v9M8 6l8 4',
  // A chevron to the left: folds a panel to the window's edge.
  fold: 'M15 5l-7 7 7 7',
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
    case 'rocket_strike':
      return 'rockets';
    case 'dumb_bomb':
      return 'bomb';
    case 'guided_bomb':
      return 'guidedBomb';
    case 'cruise_missile':
      return 'missile';
    case 'awacs':
      return 'awacs';
    case 'armor_radar_sweep':
      return 'sweep';
    case 'loitering_munition':
      return 'loiter';
    case 'fighter_cover':
      return 'fighters';
    case 'gunship':
      return 'gunship';
    case 'airlift':
      return 'airlift';
    case 'paratroopers':
      return 'paratroopers';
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
