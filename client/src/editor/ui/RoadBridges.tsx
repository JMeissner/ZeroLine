import type { DerivedBridge, RoadBridge } from '../../bridge/mapSource';

type Props = {
  /** The road's own names and hp for its bridges, crossing by crossing. */
  given: readonly RoadBridge[];
  /** The bridges the last compile built on the road. */
  built: readonly DerivedBridge[];
  onChange: (bridges: RoadBridge[]) => void;
};

/** The bridges built where the selected road crosses water: rename them or set their hp.
 * Left empty, the compiler names them after the road and gives them the style's hp. */
export function RoadBridges({ given, built, onChange }: Props) {
  if (built.length === 0) return <p className="ed-hint">No bridges: the road crosses no water.</p>;
  const set = (n: number, change: RoadBridge) => {
    const list = Array.from({ length: Math.max(given.length, n) }, (_, i) => given[i] ?? {});
    list[n - 1] = change;
    // Drop what's empty at the end; the compiler fills it in.
    while (list.length > 0 && isEmpty(list[list.length - 1])) list.pop();
    onChange(list);
  };
  return (
    <div className="ed-bridges" aria-label="Bridges">
      <h3>Bridges</h3>
      {built.map((b) => {
        const own = given[b.n - 1] ?? {};
        return (
          <div key={b.n} className="ed-bridge">
            <label className="ed-field">
              <span>Bridge {b.n}</span>
              <input type="text" placeholder={b.name} value={own.name ?? ''} onChange={(e) => set(b.n, withName(own, e.target.value))} />
            </label>
            <label className="ed-field">
              <span>Hp</span>
              <input
                type="number"
                placeholder={String(b.hp)}
                value={own.hp ?? ''}
                step="any"
                onChange={(e) => {
                  const v = Number(e.target.value);
                  set(b.n, withHp(own, e.target.value === '' || !Number.isFinite(v) ? undefined : v));
                }}
              />
            </label>
          </div>
        );
      })}
    </div>
  );
}

function isEmpty(b: RoadBridge | undefined): boolean {
  return !b || ((b.name ?? '') === '' && b.hp === undefined);
}

function withName(b: RoadBridge, name: string): RoadBridge {
  const { hp } = b;
  return { ...(name === '' ? {} : { name }), ...(hp === undefined ? {} : { hp }) };
}

function withHp(b: RoadBridge, hp: number | undefined): RoadBridge {
  const { name } = b;
  return { ...(name === undefined ? {} : { name }), ...(hp === undefined ? {} : { hp }) };
}
