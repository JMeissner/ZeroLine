import { describe, expect, it } from 'vitest';
import { project } from './project';

describe('project', () => {
  const camera = { x: 100, y: 50, width: 200, height: 100 };
  const screen = { width: 1000, height: 500 };

  it('places a point of the view on the screen', () => {
    expect(project({ x: 200, y: 100 }, camera, screen)).toEqual({ x: 500, y: 250 });
    expect(project({ x: 100, y: 50 }, camera, screen)).toEqual({ x: 0, y: 0 });
  });

  it('has nothing for a point off the screen', () => {
    expect(project({ x: 99, y: 100 }, camera, screen)).toBeUndefined();
    expect(project({ x: 200, y: 151 }, camera, screen)).toBeUndefined();
  });
});
