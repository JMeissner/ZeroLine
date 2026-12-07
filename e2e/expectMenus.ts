import { expect, type Page } from '@playwright/test';
import { holdWithOneSquad, placeOneSquad } from './expectFlow';
import { currentTick, openMission, quitToTitle, toPrep } from './openMission';

/** How long to watch the tick stand still. */
const STILL_MS = 1200;

/** The pause menu (plan M11.1, Decisions 3 and 6), in River town's prep: Esc opens it and
 * the tick stands still; Resume runs it again. Quit to title keeps the battle: Continue
 * shows it at the same tick, still paused. */
export async function expectPause(page: Page): Promise<void> {
  await openMission(page, 'Hold the line', /^Hold West road and Church hill for 10:00$/);
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-clock', 'running');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('pause-menu')).toBeVisible();
  await expect(badge).toHaveAttribute('data-clock', 'paused');
  const paused = await currentTick(page);
  await page.waitForTimeout(STILL_MS);
  expect(await currentTick(page)).toBe(paused);

  await page.getByRole('button', { name: /^Resume/ }).click();
  await expect(page.getByTestId('pause-menu')).toHaveCount(0);
  await expect.poll(() => currentTick(page)).toBeGreaterThan(paused);

  await quitToTitle(page);
  const kept = await currentTick(page);
  await page.waitForTimeout(STILL_MS);
  expect(await currentTick(page)).toBe(kept);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('pause-menu')).toBeVisible();
  await expect(page.getByTestId('prep-panel')).toBeVisible();
  expect(await currentTick(page)).toBe(kept);
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('pause-menu')).toHaveCount(0);
  await expect.poll(() => currentTick(page)).toBeGreaterThan(kept);
}

/** Settings from the title: hiding the key hints hides every key chip, and a reload keeps
 * it. Shown again at the end. */
export async function expectSettings(page: Page): Promise<void> {
  await expect(page.getByTestId('title')).toBeVisible();
  const hint = page.getByRole('button', { name: /^Missions/ }).locator('kbd');
  await expect(hint).toBeVisible();
  await page.getByRole('button', { name: /^Settings/ }).click();
  // Settings has more than one Hide (the frame meter too): the key hints' own.
  const keyHints = page.getByRole('group', { name: 'Key hints' });
  await keyHints.getByRole('button', { name: 'Hide' }).click();
  await expect(hint).toBeHidden();
  await page.reload();
  await expect(page.getByTestId('title')).toBeVisible();
  await expect(page.locator('#ui')).toHaveAttribute('data-key-hints', 'hide');
  await expect(page.getByRole('button', { name: /^Missions/ }).locator('kbd')).toBeHidden();
  await page.keyboard.press('s');
  await keyHints.getByRole('button', { name: 'Show' }).click();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('settings')).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Missions/ }).locator('kbd')).toBeVisible();
}

/** No dead ends: from every screen, the title through the UI alone. */
export async function expectNoDeadEnds(page: Page): Promise<void> {
  const title = page.getByTestId('title');
  await expect(title).toBeVisible();
  // Settings → Back.
  await page.getByRole('button', { name: /^Settings/ }).click();
  await page.getByRole('button', { name: /^Back/ }).click();
  await expect(title).toBeVisible();
  // Missions → Back.
  await page.getByRole('button', { name: /^Missions/ }).click();
  await page.getByRole('button', { name: /Back/ }).click();
  await expect(title).toBeVisible();
  // Briefing → Missions → Back.
  await page.getByRole('button', { name: /^Missions/ }).click();
  await page.getByRole('button', { name: 'Play Hold the line' }).click();
  await expect(page.getByTestId('briefing')).toBeVisible();
  await page.getByRole('button', { name: /^Missions/ }).click();
  await page.getByRole('button', { name: /Back/ }).click();
  await expect(title).toBeVisible();
  // Prep → Menu → Settings → Back → Quit to title.
  await openMission(page, 'Delay and demolish', /^Blow North bridge, Town bridge and Mill bridge by 10:00/);
  await page.getByRole('button', { name: /^Menu/ }).click();
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByRole('button', { name: /^Back/ }).click();
  await expect(page.getByTestId('pause-menu')).toBeVisible();
  await page.getByRole('button', { name: 'Quit to title' }).click();
  await expect(title).toBeVisible();
  // The assault → Menu → Quit to missions → Back.
  await page.getByRole('button', { name: /^Continue/ }).click();
  await page.getByRole('button', { name: /^Resume/ }).click();
  await placeOneSquad(page);
  await page.getByRole('button', { name: /^Start the assault/ }).click();
  await expect(page.getByTestId('assault-clock')).toBeVisible();
  await page.getByRole('button', { name: /^Menu/ }).click();
  await page.getByRole('button', { name: 'Quit to missions' }).click();
  await page.getByRole('button', { name: /Back/ }).click();
  await expect(title).toBeVisible();
  await expect(page.getByRole('button', { name: /^Continue/ })).toHaveCount(0);
}

/** The debrief → Missions → Back (`river-hold` loses fast). */
export async function expectDebriefToTitle(page: Page): Promise<void> {
  await toPrep(page, /Hold East fields for 1:30/);
  await holdWithOneSquad(page);
  await expect(page.getByTestId('debrief')).toBeVisible({ timeout: 60_000 });
  await page.getByRole('button', { name: /^Missions/ }).click();
  await page.getByRole('button', { name: /Back/ }).click();
  await expect(page.getByTestId('title')).toBeVisible();
}
