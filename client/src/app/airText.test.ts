import { describe, expect, it } from 'vitest';
import type { Catalog, MapDef } from '../bridge/protocol';
import { comesFrom, landedText, liftMissedText, spottedText } from './airText';

const CATALOG = { aircraft: [{ id: 'bomber_jet', name: 'Bomber' }, { id: 'recon_drone', name: 'Recon drone' }] } as unknown as Catalog;
const MIDDLE = { x: 320, y: 200 };

describe('the warning of an aircraft inbound', () => {
  it('says which way it was spotted from the middle of the map, +y south', () => {
    expect(comesFrom({ x: 639, y: 200 }, MIDDLE, 0)).toBe('east');
    expect(comesFrom({ x: 639, y: 360 }, MIDDLE, -Math.PI / 2), 'not its heading').toBe('southeast');
    expect(comesFrom({ x: 1, y: 120 }, MIDDLE, 0)).toBe('west');
    expect(comesFrom({ x: 320, y: 1 }, MIDDLE, 0)).toBe('north');
    expect(comesFrom({ x: 300, y: 399 }, MIDDLE, 0)).toBe('south');
  });

  it('straight over the middle, goes by where it flies from', () => {
    expect(comesFrom(MIDDLE, MIDDLE, 0)).toBe('west');
    expect(comesFrom(MIDDLE, MIDDLE, Math.PI / 2)).toBe('north');
  });

  it('names the aircraft', () => {
    const size = { width: 640, height: 400 };
    expect(spottedText(0, { x: 639, y: 220 }, 0, size, CATALOG)).toBe('Bomber inbound from the east');
    expect(spottedText(1, { x: 330, y: 5 }, 0, size, CATALOG)).toBe('Recon drone inbound from the north');
    expect(spottedText(7, { x: 2, y: 200 }, 0, size, CATALOG)).toBe('Aircraft inbound from the west');
  });
});

describe('the radio on what comes out of the air', () => {
  const map = { cellSize: 2, sectors: [{ name: 'Old town' }] } as unknown as MapDef;
  const sectors = { width: 4, height: 4, cells: Array.from({ length: 16 }, () => 0) };
  const catalog = { units: [{ name: 'Assault squad' }] } as unknown as Catalog;

  it('names the squad that landed and where, and a pickup nobody was at', () => {
    expect(landedText(0, { x: 3, y: 3 }, catalog, map, sectors)).toBe('Assault squad landed at Old town');
    expect(liftMissedText({ x: 3, y: 3 }, map, sectors)).toBe('Nobody to pick up at Old town: the helicopter turns back');
  });
});
