// The objective panel's view, from the catalog and the snapshots.
import type { Catalog, MapDef } from '../bridge/protocol';
import type { Snapshot } from '../bridge/snapshot';
import type { BridgeCharge, ObjectiveView } from '../state/store';
import { objectivePanelText } from './briefingText';

/** The simulation's fixed rate (architecture §2.2). */
const TICKS_PER_SECOND = 20;

const bridgeState = (wiring: number, destroyed: boolean): BridgeCharge['state'] =>
  destroyed ? 'down' : wiring >= 1 ? 'wired' : 'wiring';

/** The objective panel: its line from the catalog, the clock and the wiring from the
 * snapshots. A bridge is listed once it's a target or has work on it. */
export class ObjectiveTracker {
  private readonly text: string;
  /** Bridges listed so far. */
  private readonly listed = new Set<number>();
  private shown: ObjectiveView | undefined;

  constructor(
    catalog: Catalog,
    private readonly map: MapDef,
  ) {
    const objective = catalog.mission.objective;
    this.text = objective ? objectivePanelText(objective, map) : '';
    for (const b of objective?.bridges ?? []) this.listed.add(b);
  }

  /** The new view, or undefined if nothing the panel shows changed. */
  add(snapshot: Snapshot): ObjectiveView | undefined {
    snapshot.destructibles.forEach((d, i) => {
      if (d.wiring > 0) this.listed.add(i);
    });
    const charges = [...this.listed]
      .sort((a, b) => a - b)
      .map((bridge) => {
        const d = snapshot.destructibles[bridge];
        const destroyed = d?.destroyed ?? false;
        const progress = destroyed ? 1 : Math.round((d?.wiring ?? 0) * 100) / 100;
        const def = this.map.destructibles[bridge];
        const { cellSize } = this.map;
        const at = def ? { x: (def.area.x + def.area.width / 2) * cellSize, y: (def.area.y + def.area.height / 2) * cellSize } : { x: 0, y: 0 };
        return {
          bridge,
          name: def?.name ?? `Bridge ${bridge}`,
          progress,
          state: bridgeState(progress, destroyed),
          at,
        };
      });
    const secondsLeft = snapshot.ticksLeft === undefined ? undefined : Math.ceil(snapshot.ticksLeft / TICKS_PER_SECOND);
    const next: ObjectiveView = { text: this.text, secondsLeft, charges };
    if (sameJson(next, this.shown)) return undefined;
    this.shown = next;
    return next;
  }
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
