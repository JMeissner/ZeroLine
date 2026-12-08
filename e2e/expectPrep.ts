import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';
import { openMission } from './openMission';

type RiverTown = { cellSize: number; width: number; height: number };
const RIVER_TOWN = JSON.parse(readFileSync(new URL('../content/maps/river-town.json', import.meta.url), 'utf8')) as RiverTown;

/** At 1x the attack spawns within a tick of the start. */
const ATTACK_WITHIN_MS = 10_000;

/** The screen point (px) of a world point (m), with the view fitted to the map. */
export async function screenAt(page: Page, at: { x: number; y: number }): Promise<{ x: number; y: number }> {
  const box = await page.locator('#battlefield canvas').boundingBox();
  if (!box) throw new Error('the battlefield canvas has no size');
  const { cellSize } = RIVER_TOWN;
  const size = { width: RIVER_TOWN.width * cellSize, height: RIVER_TOWN.height * cellSize };
  const zoom = Math.min(box.width / size.width, box.height / size.height);
  return {
    x: box.x + box.width / 2 + (at.x - size.width / 2) * zoom,
    y: box.y + box.height / 2 + (at.y - size.height / 2) * zoom,
  };
}

/** A rifle squad's price (`content/units.json`), and *Hold the line*'s budget. */
const RIFLE_SQUAD = 85;
const BUDGET = 2330;

/** The abilities' buildings (plan M15) in West road and Church hill, clear of the build
 * panel: the point clicked (the middle cell of each) and the price
 * (`content/structures.json`). */
const BUILDINGS = [
  { name: /Artillery gun/, at: { x: 113, y: 119 }, cost: 120 },
  { name: /Drone station/, at: { x: 119, y: 263 }, cost: 60 },
  { name: /Air control post/, at: { x: 99, y: 153 }, cost: 150 },
];

async function budget(page: Page): Promise<number> {
  return Number(await page.getByTestId('budget').getAttribute('data-budget'));
}

async function zones(page: Page): Promise<number> {
  return Number(await page.getByTestId('budget').getAttribute('data-zones'));
}

async function agents(page: Page): Promise<number> {
  const text = (await page.getByTestId('sim-status').textContent()) ?? '';
  return Number(/(\d+) agents/.exec(text)?.[1] ?? 0);
}

/** Rifle squad zones at the other crossings (North crossing, Mill bridge, the ford), as the
 * shipped defense draws them, m. */
const LINES = [
  { from: { x: 370, y: 40 }, to: { x: 373, y: 67 } },
  { from: { x: 372, y: 276 }, to: { x: 375, y: 299 } },
  { from: { x: 352, y: 324 }, to: { x: 355, y: 351 } },
];

/** Drags a zone for the picked unit from `from` to `to` (m). */
async function dragZone(page: Page, from: { x: number; y: number }, to: { x: number; y: number }): Promise<void> {
  const a = await screenAt(page, from);
  const b = await screenAt(page, to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2);
  await page.mouse.move(b.x, b.y);
  await page.mouse.up();
}

/** M6's prep, by hand, through the menus: the title, the mission list, *Hold the line*'s
 * briefing, then prep with the budget; a rifle squad dragged into
 * a zone west of Town bridge costs 100 and draws a zone; sandbags in the river are refused
 * with the sim's reason; starting the assault brings the attack's first wave (M7). With
 * `lines`, a rifle squad holds each of the other crossings too (so the enemy sees
 * defenders wherever it pushes); with `buildings`, a click each places the artillery gun,
 * the drone station and the air control post in West road (M15). */
export async function expectPrep(page: Page, { lines = false, buildings = false }: { lines?: boolean; buildings?: boolean } = {}): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-state', 'running');
  await openMission(page, 'Hold the line', /^Hold West road and Church hill for 10:00$/);
  await expect(page.getByTestId('budget')).toContainText('2,330 of 2,330 left');
  expect(await agents(page)).toBe(0);

  // Rifle squad: drag a zone just west of Town bridge (x 396 m, y 196–206 m).
  await page.getByRole('button', { name: /Rifle squad/ }).click();
  const from = await screenAt(page, { x: 366, y: 190 });
  const to = await screenAt(page, { x: 384, y: 197 });
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2);
  await page.mouse.move(to.x, to.y);
  await page.mouse.up();
  await expect.poll(() => budget(page)).toBe(BUDGET - RIFLE_SQUAD);
  await expect.poll(() => zones(page)).toBe(1);
  await expect.poll(() => agents(page)).toBe(10);

  // Sandbags in the river, on the Mill quarter's side.
  await page.getByRole('button', { name: /Sandbag position/ }).click();
  // A drag over cells 196–199: a click lays nothing.
  const river = await screenAt(page, { x: 393, y: 241 });
  const across = await screenAt(page, { x: 399, y: 241 });
  await page.mouse.move(river.x, river.y);
  await page.mouse.down();
  await page.mouse.move(across.x, across.y);
  await page.mouse.up();
  await expect(page.getByTestId('notice')).toHaveText("Sandbag position can't go on water");
  expect(await budget(page)).toBe(BUDGET - RIFLE_SQUAD);

  if (lines) {
    await page.getByRole('button', { name: /Rifle squad/ }).click();
    for (const { from, to } of LINES) await dragZone(page, from, to);
    await expect.poll(() => budget(page)).toBe(BUDGET - RIFLE_SQUAD * (1 + LINES.length));
    await expect.poll(() => zones(page)).toBe(1 + LINES.length);
  }

  if (buildings) {
    let spent = BUDGET - (await budget(page));
    for (const b of BUILDINGS) {
      await page.getByRole('button', { name: b.name }).click();
      const at = await screenAt(page, b.at);
      await page.mouse.move(at.x, at.y);
      await page.mouse.click(at.x, at.y);
      spent += b.cost;
      await expect.poll(() => budget(page)).toBe(BUDGET - spent);
    }
  }

  // The attack comes.
  await page.getByRole('button', { name: /^Start the assault/ }).click();
  await expect(page.getByTestId('assault-clock')).toHaveText(/^\d\d:\d\d left$/);
  await expect(page.getByTestId('top-bar')).toContainText('Wave 1/4');
  await expect(page.getByTestId('prep-panel')).toHaveCount(0);
  await expect.poll(() => agents(page), { timeout: ATTACK_WITHIN_MS }).toBeGreaterThan(100);
}
