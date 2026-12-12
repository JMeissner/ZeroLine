import type { PaletteItem } from '../../state/store';
import { paletteAnchor } from '../../state/tutorial';
import { countdownText } from '../format';
import { Kbd } from '../kit/Kbd';
import { UnitSymbol } from '../kit/UnitSymbol';

/** A structure's swatch, after the design canvas; a plain block for an id without one. */
function Swatch({ id }: { id: string }) {
  return <span className={`swatch swatch-${id}`} aria-hidden="true" />;
}

/** Whether an item can be picked: it can; it can't (`barred`); or it can, but isn't for sale
 * right now (the assault): it's dimmed, with its cooldown's countdown while that runs. */
export type Offer =
  | { kind: 'ready' }
  | { kind: 'barred'; why: string | undefined }
  | { kind: 'later'; why: string | undefined; readySeconds: number; cooldown: number };

export type PaletteRowProps = {
  item: PaletteItem;
  kind: 'unit' | 'structure';
  offer: Offer;
  active: boolean;
  /** Its key (prep; in the assault the digits are the abilities'). */
  keyHint?: string;
  onPick: () => void;
};

/** One unit or structure for sale, in prep's Build panel and the assault's Recruit panel:
 * its symbol, its name with its soldiers and its limit, its price and its key. */
export function PaletteRow({ item, kind, offer, active, keyHint, onPick }: PaletteRowProps) {
  const { limit } = item;
  const cooling = offer.kind === 'later' && offer.readySeconds > 0 ? offer : undefined;
  return (
    <button
      type="button"
      className={offer.kind === 'later' ? 'palette-item later' : 'palette-item'}
      aria-pressed={active}
      disabled={offer.kind === 'barred'}
      title={offer.kind === 'ready' ? undefined : offer.why}
      onClick={onPick}
      data-unit={kind === 'unit' ? item.id : undefined}
      data-tutorial={paletteAnchor(item.id)}
    >
      {kind === 'unit' ? <UnitSymbol unit={item.id} side="defender" /> : <Swatch id={item.id} />}
      <span className="palette-name">
        <b>{item.name}</b>
        {kind === 'unit' && <span className="muted"> {item.soldiers}</span>}
        {limit && (
          <span className="muted tabular" data-testid={`limit-${item.id}`}>
            {' '}
            {limit.have}/{limit.most}
          </span>
        )}
      </span>
      <span className="palette-cost tabular">
        {cooling && <span className="palette-wait">{countdownText(cooling.readySeconds)}</span>}
        {item.price}
      </span>
      {keyHint !== undefined && (
        <span className="palette-key">
          <Kbd>{keyHint}</Kbd>
        </span>
      )}
      {cooling && cooling.cooldown > 0 && (
        <span className="ability-charge" aria-hidden="true">
          <span style={{ width: `${Math.round((1 - Math.min(1, cooling.readySeconds / cooling.cooldown)) * 100)}%` }} />
        </span>
      )}
    </button>
  );
}
