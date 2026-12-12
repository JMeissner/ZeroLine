import { describe, expect, it } from 'vitest';
import menu from '../../../content/menu.json';
import { parseMenu } from './menu';

describe('menu.json', () => {
  it('lists River town’s two missions, and Hochdorf’s and Linthal’s two each, with their copy, and the backdrop', () => {
    const ids = ['river-town', 'river-town-bridges', 'hochdorf/hold', 'linthal/hold', 'linthal/air', 'hochdorf/air'];
    const parsed = parseMenu(menu, ids);
    expect(parsed.missions.map((m) => m.id)).toEqual(ids);
    expect(parsed.missions[0]?.question).toBe('Where do you hold the river?');
    expect(parsed.title.backdrop.src).toBe('backdrops/title.webp');
  });

  it('names an unknown mission and a missing field', () => {
    expect(() => parseMenu(menu, ['river-town'])).toThrow('missions[1].id "river-town-bridges" is not a mission');
    const broken = { ...menu, missions: [{ id: 'river-town', question: 'Q?', length: '' }] };
    expect(() => parseMenu(broken, ['river-town'])).toThrow('missions[0].length must be text');
  });
});
