import type { HTMLAttributes, ReactNode } from 'react';

export type PanelProps = HTMLAttributes<HTMLElement> & {
  /** The panel's name for assistive tech (`Objective`, `Radio`). */
  label: string;
  children: ReactNode;
};

/** A white panel over the map, with a border and a shadow. HUD panels carry
 * `data-hud-panel` (the e2e layout check finds them by it). */
export function Panel({ label, children, className, ...rest }: PanelProps) {
  return (
    <section aria-label={label} className={['panel', className].filter(Boolean).join(' ')} data-hud-panel={label} {...rest}>
      {children}
    </section>
  );
}
