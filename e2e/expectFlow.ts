import { expect, type Page } from '@playwright/test';
import { screenAt } from './expectPrep';

/** The mission list: both River town missions; choosing one opens its briefing (the
 * objective in one line), and To prep opens prep. */
export async function openMission(page: Page, name: string, objective: RegExp): Promise<void> {
  const list = page.getByTestId('missions');
  await expect(list).toBeVisible();
  await expect(list.getByRole('button')).toHaveCount(2);
  await list.getByRole('button', { name: new RegExp(name) }).click();
  await toPrep(page, objective);
}

/** From the briefing (with the sim running behind it) to prep. */
export async function toPrep(page: Page, objective: RegExp): Promise<void> {
  const briefing = page.getByTestId('briefing');
  await expect(briefing).toBeVisible();
  await expect(page.getByTestId('briefing-objective')).toHaveText(objective);
  await page.getByRole('button', { name: 'To prep' }).click();
  await expect(page.getByTestId('prep-panel')).toBeVisible();
}

/** Drags a zone for the picked unit from `from` to `to` (m). */
export async function dragZone(page: Page, from: { x: number; y: number }, to: { x: number; y: number }): Promise<void> {
  const a = await screenAt(page, from);
  const b = await screenAt(page, to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2);
  await page.mouse.move(b.x, b.y);
  await page.mouse.up();
}

/** A click on the battlefield at a world point (m), with Shift if asked. */
export async function clickAt(page: Page, at: { x: number; y: number }, shift = false): Promise<void> {
  const p = await screenAt(page, at);
  await page.mouse.move(p.x, p.y);
  if (shift) await page.keyboard.down('Shift');
  await page.mouse.click(p.x, p.y);
  if (shift) await page.keyboard.up('Shift');
}

/** A rifle squad's zone in West road, m. */
export const WEST_ROAD = { from: { x: 100, y: 150 }, to: { x: 104, y: 175 } };

async function budget(page: Page): Promise<number> {
  return Number(await page.getByTestId('budget').getAttribute('data-budget'));
}

/** Buys one rifle squad into a zone in West road, starts the assault, and runs at 4x. */
export async function holdWithOneSquad(page: Page): Promise<void> {
  await page.getByRole('button', { name: /Rifle squad/ }).click();
  await dragZone(page, WEST_ROAD.from, WEST_ROAD.to);
  await expect.poll(() => budget(page)).toBe(400);
  await page.getByRole('button', { name: 'Start assault' }).click();
  await expect(page.getByTestId('assault-bar')).toContainText('Assault');
  await page.getByRole('button', { name: '4x' }).click();
}

/** Lose and retry (`river-hold`): a wave takes East fields, the line it had to keep; the
 * field stops, the debrief says what fell and where it started. Retry is back in prep with
 * the rifle squad placed, in under 3 s. */
export async function expectLoseAndRetry(page: Page): Promise<void> {
  await toPrep(page, /Hold East fields for 1:30/);
  await holdWithOneSquad(page);
  const debrief = page.getByTestId('debrief');
  await expect(debrief).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId('debrief-title')).toHaveText(/^Lost: East fields fell at \d:\d\d$/);
  await expect(debrief).toContainText('It started at East fields.');
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-outcome', 'lost');

  const clicked = Date.now();
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByTestId('prep-panel')).toBeVisible();
  await expect.poll(() => budget(page)).toBe(400);
  await expect(page.getByTestId('budget')).toHaveAttribute('data-zones', '1');
  expect(Date.now() - clicked).toBeLessThan(3000);
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-outcome', '');
  await expect(page.getByTestId('radio')).toHaveCount(0);
}

/** A win (`river-hold-quiet`): the wave waits in South woods; the rifle squad, sent to open
 * ground in the assault, advances there; the line holds to 1:00, with a tier. */
export async function expectWin(page: Page): Promise<void> {
  await toPrep(page, /Hold North crossing for 1:00/);
  await holdWithOneSquad(page);
  // Advance: select the squad at its zone, click open ground west of it.
  await page.getByRole('button', { name: '1x' }).click();
  await page.getByRole('button', { name: 'Debug' }).click();
  await clickAt(page, { x: 102, y: 162 });
  await expect(page.getByTestId('selection')).toContainText('Rifle squad');
  await clickAt(page, { x: 60, y: 162 });
  await expect(page.getByTestId('selection')).toContainText('moving');
  await page.getByRole('button', { name: '4x' }).click();
  await expect(page.getByTestId('debrief')).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId('debrief-title')).toHaveText(/^Won: held until 1:00 · (Bronze|Silver|Gold|Platinum|Diamond)$/);
  await expect(page.getByTestId('score-card')).toBeVisible();
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-outcome', 'won');
}

/** Wire and blow (`river-wire`): engineers placed by the setup near North bridge; in the
 * assault, select them and click the bridge: the panel shows the wiring, then `wired`;
 * Blow brings it down and wins. */
export async function expectWireAndBlow(page: Page): Promise<void> {
  await toPrep(page, /Blow North bridge by 5:00/);
  await page.getByRole('button', { name: 'Start assault' }).click();
  await expect(page.getByTestId('objective-panel')).toContainText('Blow North bridge');
  await clickAt(page, { x: 380, y: 52 });
  await clickAt(page, { x: 410, y: 52 });
  await page.getByRole('button', { name: '4x' }).click();
  const charge = page.getByTestId('charge');
  await expect(charge).toContainText(/wiring \d+%/, { timeout: 30_000 });
  await expect(charge).toHaveAttribute('data-state', 'wired', { timeout: 60_000 });
  await expect(page.locator('#battlefield canvas')).toHaveAttribute('data-wired', '1');
  await page.getByRole('button', { name: 'Blow' }).click();
  await expect(page.getByTestId('debrief-title')).toHaveText(/^Won: the bridges were down at \d:\d\d · /, { timeout: 10_000 });
}
