import type { ReactNode } from 'react';

/** A key hint (`Esc`, `1`). Hidden everywhere by CSS when key hints are off
 * (`#ui[data-key-hints='hide']`): no component checks the setting itself. */
export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="kbd">{children}</kbd>;
}
