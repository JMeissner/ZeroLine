// NATO-style unit symbols, drawn after the design canvas: a frame (a rectangle for your
// units, a diamond for the enemy's) and the unit's mark inside.

/** The mark inside the frame, by unit id; infantry's cross for anything else. */
const MARKS: Record<string, string> = {
  rifle_squad: 'M1 1L23 15M23 1L1 15',
  assault_squad: 'M1 1L23 15M23 1L1 15M9 3h6',
  mg_team: 'M1 1L23 15M23 1L1 15M7 12h10',
  at_team: 'M4 14L12 3L20 14',
  engineers: 'M6 11V5h12v6M12 5v6',
  light_armor: 'M6 8a6 4 0 1 0 12 0a6 4 0 1 0 -12 0',
};
const INFANTRY = 'M1 1L23 15M23 1L1 15';

export type UnitSymbolProps = {
  /** The unit's id (`rifle_squad`). */
  unit: string;
  side: 'defender' | 'attacker';
  /** Filled with the side's light tint (the selected squad), or open (the palette). */
  fill?: 'tint' | 'open';
};

export function UnitSymbol({ unit, side, fill = 'open' }: UnitSymbolProps) {
  const mark = MARKS[unit] ?? INFANTRY;
  const tint = fill === 'tint' ? (side === 'defender' ? 'var(--def-bg)' : 'var(--report-bg)') : 'none';
  return (
    <svg className={`unit-symbol side-${side}`} width="24" height="16" viewBox="0 0 24 16" aria-hidden="true">
      {side === 'defender' ? (
        <>
          <rect x="1" y="1" width="22" height="14" fill={tint} stroke="currentColor" strokeWidth="1.5" />
          <path d={mark} fill="none" stroke="currentColor" strokeWidth="1.3" />
        </>
      ) : (
        <>
          <path d="M12 0.8L23 8L12 15.2L1 8Z" fill={tint} stroke="currentColor" strokeWidth="1.5" />
          <g transform="translate(6.6 4.4) scale(0.45)">
            <path d={mark} fill="none" stroke="currentColor" strokeWidth="2.6" />
          </g>
        </>
      )}
    </svg>
  );
}
