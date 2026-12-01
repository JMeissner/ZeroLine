import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { Kbd } from './Kbd';

export type ButtonVariant = 'primary' | 'secondary' | 'quiet';

export type ButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'type'> & {
  variant?: ButtonVariant;
  /** The key that does the same, shown after the label (`Enter`, `R`). */
  keyHint?: string | undefined;
  children: ReactNode;
};

/** A button in one of three weights: primary (dark), secondary (white) or quiet. */
export function Button({ variant = 'secondary', keyHint, children, className, ...rest }: ButtonProps) {
  const classes = ['btn', `btn-${variant}`, className].filter(Boolean).join(' ');
  return (
    <button type="button" className={classes} {...rest}>
      {children}
      {keyHint !== undefined && <Kbd>{keyHint}</Kbd>}
    </button>
  );
}
