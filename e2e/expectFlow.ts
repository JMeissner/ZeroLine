import { expect, type Page } from '@playwright/test';
import { screenAt } from './expectPrep';
import { toPrep } from './openMission';

/** Drags from `from` to `to` (m): a zone for the picked unit, a line for a structure. */
export async function dragZone(page: Page, from: { x: number; y: number }, to: { x: number; y: number }): Promise<void> {
  const a = await screenAt(page, from);
  const b = await screenAt(page, to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2);
  await page.mouse.move(b.x, b.y);
  await page.mouse.up();
}

/** A right click on the battlefield at a world point (m): the selected squads' order. */
export async function rightClickAt(page: Page, at: { x: number; y: number }): Promise<void> {
  const p = await screenAt(page, at);
  await page.mouse.move(p.x, p.y);
  await page.mouse.click(p.x, p.y, { button: 'right' });
}

/** A click on the battlefield at a world point (m), with Shift if asked. */
export async function clickAt(page: Page, at: { x: number; y: number }, shift = false): Promise<void> {
  const p = await screenAt(page, at);
  await page.mouse.move(p.x, p.y);
  if (shift) await page.keyboard.down('Shift');
  await page.mouse.click(p.x, p.y);
  if (shift) await page.keyboard.up('Shift');
}

/** A rifle squad's zone in North crossing, m: on open ground west of the farmhouse, right
 * of the build panel and the unit card that opens beside it (both grow with the palette),
 * at 1920 × 1080 and in Electron's 1600 × 900. Every mission these tests play deploys there. */
export const NORTH_CROSSING = { from: { x: 248, y: 80 }, to: { x: 252, y: 104 } };
/** One just west of Town bridge, clear of the panels at 1280 × 720 too, m. */
export const TOWN_BRIDGE = { from: { x: 366, y: 190 }, to: { x: 384, y: 197 } };

/** A rifle squad's price (`content/units.json`). */
const RIFLE_SQUAD = 85;

async function budget(page: Page): Promise<number> {
  return Number(await page.getByTestId('budget').getAttribute('data-budget'));
}

/** Starts the assault and runs at 4x. */
export async function startAt4x(page: Page): Promise<void> {
  await page.getByRole('button', { name: /^Start the assault/ }).click();
  await expect(page.getByTestId('assault-clock')).toBeVisible();
  await page.getByRole('button', { name: '4×' }).click();
}

/** Buys one rifle squad into a zone in North crossing (an assault with nobody to fight it
 * is lost at once). */
export async function placeOneSquad(page: Page, zone = NORTH_CROSSING): Promise<void> {
  const before = await budget(page);
  await page.getByRole('button', { name: /Rifle squad/ }).click();
  await dragZone(page, zone.from, zone.to);
  await expect.poll(() => budget(page)).toBe(before - RIFLE_SQUAD);
  await page.keyboard.press('Escape');
}

/** Buys one rifle squad into a zone in North crossing, starts the assault, and runs at 4x. */
export async function holdWithOneSquad(page: Page): Promise<void> {
  await placeOneSquad(page);
  await startAt4x(page);
}

/** Lose and retry (`river-hold`): a wave takes East fields, the line it had to keep; the
 * field stops, the debrief says what fell and where it started. Change the defense is back
 * in prep with the rifle squad placed, in under 3 s; Try again, after the next loss, is the
 * assault at once with the same defense. */
export async function expectLoseAndRetry(page: Page): Promise<void> {
  await toPrep(page, /Hold East fields for 1:30/);
  await holdWithOneSquad(page);
  const debrief = page.getByTestId('debrief');
  await expect(debrief).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId('debrief-title')).toHaveText(/^East fields fell at \d:\d\d$/);
  await expect(debrief).toContainText('It started at East fields.');
  await expect(debrief).toContainText('No medal this time');
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-outcome', 'lost');

  const clicked = Date.now();
  await page.getByRole('button', { name: /^Change the defense/ }).click();
  await expect(page.getByTestId('prep-panel')).toBeVisible();
  await expect.poll(() => budget(page)).toBe(500 - RIFLE_SQUAD);
  await expect(page.getByTestId('budget')).toHaveAttribute('data-zones', '1');
  expect(Date.now() - clicked).toBeLessThan(3000);
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-outcome', '');
  await expect(page.getByTestId('radio')).toHaveCount(0);

  await startAt4x(page);
  await expect(debrief).toBeVisible({ timeout: 60_000 });
  await page.getByRole('button', { name: /^Try again/ }).click();
  await expect(page.getByTestId('assault-clock')).toBeVisible({ timeout: 3000 });
  await expect(page.getByTestId('prep-panel')).toHaveCount(0);
  await expect(page.getByTestId('top-bar')).toHaveAttribute('data-zones', '1');
}

/** A win (`river-hold-quiet`): the wave waits in South woods; its zone is still drawn in
 * the assault; zoomed out, the rifle squad is a map symbol, and clicking it selects the
 * squad; sent to open ground, it advances there and takes its zone along; the line holds
 * to 1:00, with a tier. */
export async function expectWin(page: Page): Promise<void> {
  await toPrep(page, /Hold North crossing for 1:00/);
  await holdWithOneSquad(page);
  const canvas = page.locator('#battlefield canvas');
  await expect(canvas).toHaveAttribute('data-zones', '1');
  // The whole map is in view (about 2.7 px/m): squads show as map symbols.
  await expect.poll(async () => Number(await canvas.getAttribute('data-symbols'))).toBeGreaterThan(0);
  // Advance: select the squad by its symbol at its zone, right-click open ground west of it.
  await page.getByRole('button', { name: '1×' }).click();
  await clickAt(page, { x: 250, y: 92 });
  const panel = page.getByTestId('squad-panel');
  await expect(panel).toContainText('Rifle squad 1');
  await rightClickAt(page, { x: 220, y: 92 });
  await expect(panel.getByTestId('squad-status')).toHaveText('Moving');
  await expect(canvas).toHaveAttribute('data-zones', '1');
  await page.getByRole('button', { name: '4×' }).click();
  await expect(page.getByTestId('debrief')).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId('debrief-title')).toHaveText('Held until 1:00');
  await expect(page.getByTestId('medal')).toHaveText(/^(Bronze|Silver|Gold|Platinum|Diamond)$/);
  await expect(page.getByTestId('score-card')).toBeVisible();
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-outcome', 'won');
}

/** Wire and blow (`river-wire`): engineers placed by the setup near North bridge; in the
 * assault, select them and right-click the bridge: the panel shows the wiring, then `wired`;
 * Blow brings it down and wins. */
export async function expectWireAndBlow(page: Page): Promise<void> {
  await toPrep(page, /Blow North bridge by 5:00/);
  await page.getByRole('button', { name: /^Start the assault/ }).click();
  await expect(page.getByTestId('objective-panel')).toContainText('Blow North bridge');
  await clickAt(page, { x: 380, y: 52 });
  await rightClickAt(page, { x: 410, y: 52 });
  await page.getByRole('button', { name: '4×' }).click();
  const charge = page.getByTestId('charge');
  await expect(charge).toContainText(/wiring \d+%/, { timeout: 30_000 });
  await expect(charge).toHaveAttribute('data-state', 'wired', { timeout: 60_000 });
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-wired', '1');
  await page.getByRole('button', { name: 'Blow North bridge' }).click();
  await expect(page.getByTestId('debrief-title')).toHaveText(/^The bridges were down at \d:\d\d$/, { timeout: 10_000 });
}
