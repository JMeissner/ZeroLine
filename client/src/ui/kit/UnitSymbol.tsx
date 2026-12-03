// NATO-style unit symbols, drawn from the shared table (`content/unitSymbols.ts`): a frame
// (a rectangle for your units, a diamond for the enemy's) and the unit's mark inside.
import { ENEMY_MARK, FRAME, markOf, type Movement, SYMBOL_BOX } from '../../content/unitSymbols';

export type UnitSymbolProps = {
  /** The unit's id (`rifle_squad`). */
  unit: string;
  side: 'defender' | 'attacker';
  /** Filled with the side's light tint (the selected squad), or open (the palette). */
  fill?: 'tint' | 'open';
  /** For a unit the table lacks: the cross on foot, the oval for a vehicle. */
  movement?: Movement;
};

export function UnitSymbol({ unit, side, fill = 'open', movement = 'foot' }: UnitSymbolProps) {
  const mark = markOf(unit, movement);
  const tint = fill === 'tint' ? (side === 'defender' ? 'var(--def-bg)' : 'var(--report-bg)') : 'none';
  const { width, height } = SYMBOL_BOX;
  return (
    <svg className={`unit-symbol side-${side}`} width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
      {side === 'defender' ? (
        <>
          <path d={FRAME.own} fill={tint} stroke="currentColor" strokeWidth="1.5" />
          <path d={mark} fill="none" stroke="currentColor" strokeWidth="1.3" />
        </>
      ) : (
        <>
          <path d={FRAME.enemy} fill={tint} stroke="currentColor" strokeWidth="1.5" />
          <g transform={`translate(${ENEMY_MARK.x} ${ENEMY_MARK.y}) scale(${ENEMY_MARK.scale})`}>
            <path d={mark} fill="none" stroke="currentColor" strokeWidth="2.6" />
          </g>
        </>
      )}
    </svg>
  );
}
