// Small text helpers the HUD, the menus and the app's text modules share.
import type { WavesInfo } from '../state/store';

/** `02:31`: minutes and seconds, two digits each. */
export function clockText(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
}

/** `0:48`: a short countdown. */
export function countdownText(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** `2/4 · next 0:48`, `4/4`, or nothing for a battle without waves. */
export function wavesText(waves: WavesInfo): string | undefined {
  if (waves.total === 0) return undefined;
  const next = waves.nextSeconds === undefined ? '' : ` · next ${countdownText(waves.nextSeconds)}`;
  return `${waves.arrived}/${waves.total}${next}`;
}

/** `2,000`. */
export function count(n: number): string {
  return n.toLocaleString('en-US');
}

/** `Rifle squad`, `MG team`: the first letter upper case. */
export function capitalized(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
