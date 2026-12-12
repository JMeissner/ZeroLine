import { expect, type Page } from '@playwright/test';

/** Through the menus alone: the title → Missions → the card named `name` → Play → its
 * briefing (the objective in one line) → To prep. */
export async function openMission(page: Page, name: string, objective: RegExp): Promise<void> {
  await expect(page.getByTestId('title')).toBeVisible();
  await page.getByRole('button', { name: /^Missions/ }).click();
  const list = page.getByTestId('missions');
  await expect(list).toBeVisible();
  await expect(list.getByTestId('mission-card')).toHaveCount(6);
  await list.getByRole('button', { name: `Play ${name}`, exact: true }).click();
  await toPrep(page, objective);
}

/** From the briefing (with the sim running behind it) to prep. */
export async function toPrep(page: Page, objective: RegExp): Promise<void> {
  const briefing = page.getByTestId('briefing');
  await expect(briefing).toBeVisible();
  await expect(page.getByTestId('briefing-objective')).toHaveText(objective);
  await page.getByRole('button', { name: /^To prep/ }).click();
  await expect(page.getByTestId('prep-panel')).toBeVisible();
}

/** The sim's tick, from the (hidden) debug badge. */
export async function currentTick(page: Page): Promise<number> {
  return Number(await page.getByTestId('sim-status').getAttribute('data-tick'));
}

/** Back to the title through the UI: Menu, then Quit to title. */
export async function quitToTitle(page: Page): Promise<void> {
  await page.getByRole('button', { name: /^Menu/ }).click();
  await expect(page.getByTestId('pause-menu')).toBeVisible();
  await page.getByRole('button', { name: 'Quit to title' }).click();
  await expect(page.getByTestId('title')).toBeVisible();
}
