// The radio chatter: one short line per report of the enemy commander's.
import type { MapDef, Report } from '../bridge/protocol';

/** `Enemy probing Old town`, `Enemy armor massing opposite Old town`, `Enemy attacking Old
 * town`, `Enemy reserves moving up to Old town`, `Enemy regrouping`. */
export function intelText(report: Report, map: MapDef): string {
  const name = (sector: number) => map.sectors[sector]?.name ?? `Sector ${sector}`;
  switch (report.kind) {
    case 'probing':
      return `Enemy probing ${name(report.sector)}`;
    case 'massing':
      return `Enemy ${report.armor ? 'armor ' : ''}massing opposite ${name(report.sector)}`;
    case 'attacking':
      return `Enemy attacking ${name(report.sector)}`;
    case 'reserveCommitted':
      return `Enemy reserves moving up to ${name(report.sector)}`;
    case 'regrouping':
      return 'Enemy regrouping';
  }
}
