import type { ReactNode } from 'react';
import { Logo } from './Logo';

/** The top bar's left end: chevrons for the game (blue, with the logo), the screen or step
 * it's on, and optionally where (the map and mission). */
export function Crumbs({ step, where }: { step: string; where?: ReactNode }) {
  return (
    <nav className="crumbs" aria-label="Mission steps">
      <span className="crumb crumb-brand">
        <Logo height={15} />
        <span className="brand">ZeroLine</span>
      </span>
      <span className="crumb crumb-step" aria-current="step">
        {step}
      </span>
      {where !== undefined && <span className="crumb crumb-where">{where}</span>}
    </nav>
  );
}
