import { describe, expect, it } from 'vitest';
import { testMap } from '../bridge/testMaps';
import { Side } from '../bridge/snapshot';
import { newsText, readerSide } from './territoryText';

const MAP = testMap(['...', '...'], ['AAB', 'AAB']);
/** A is the defender's at the start, B the attacker's. */
const STARTING = [Side.Defender, Side.Attacker];

describe('newsText', () => {
  it('tells a sector changing hands as each side reads it', () => {
    const lostA = { kind: 'sectorTaken', sector: 0, by: 'attacker' } as const;
    const retakenA = { kind: 'sectorTaken', sector: 0, by: 'defender' } as const;
    const takenB = { kind: 'sectorTaken', sector: 1, by: 'defender' } as const;
    expect(newsText(lostA, MAP, Side.Defender, STARTING)).toBe('Sector A lost');
    expect(newsText(lostA, MAP, Side.Attacker, STARTING)).toBe('Sector A taken');
    expect(newsText(retakenA, MAP, Side.Defender, STARTING)).toBe('Sector A retaken');
    expect(newsText(retakenA, MAP, Side.Attacker, STARTING)).toBe('Sector A lost');
    expect(newsText(takenB, MAP, Side.Defender, STARTING)).toBe('Sector B taken');
    expect(newsText(takenB, MAP, Side.Attacker, STARTING)).toBe('Sector B lost');
    // The debug view reads as the player, the defender.
    expect(newsText(lostA, MAP, 'all', STARTING)).toBe('Sector A lost');
  });

  it('counts waves from 1, and says nothing of other events', () => {
    expect(newsText({ kind: 'waveArrived', wave: 2 }, MAP, Side.Defender, STARTING)).toBe('Wave 3 arrived');
    expect(newsText({ kind: 'assaultStarted' }, MAP, Side.Defender, STARTING)).toBeUndefined();
  });

  it('reads the debug view as the defender', () => {
    expect(readerSide('all')).toBe(Side.Defender);
    expect(readerSide(Side.Attacker)).toBe(Side.Attacker);
  });
});
