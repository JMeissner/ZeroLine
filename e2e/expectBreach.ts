import { expect, type Page } from '@playwright/test';

/** At 4x, North crossing falls about 40–50 s into the river-breach battle; generous for
 * slow headless runs. */
const FALLS_WITHIN_MS = 75_000;

/** M7's breach (`?mission=river-breach`): at 4x, waves come over North bridge, North
 * crossing falls (the radio says so, with a blue dot) and the momentum meter rises. */
export async function expectBreach(page: Page): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-state', 'running');
  await expect(page.getByTestId('top-bar')).toContainText('Wave 1/8');
  await expect(page.getByTestId('momentum')).toHaveAttribute('data-momentum', '0');

  const fast = page.getByRole('button', { name: '4×' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');

  await expect
    .poll(async () => Number(await page.getByTestId('momentum').getAttribute('data-momentum')), { timeout: FALLS_WITHIN_MS })
    .toBeGreaterThan(0);
  // The radio's log keeps every line, so the news can't have scrolled away.
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('radio-log').getByTestId('news').filter({ hasText: 'North crossing lost' })).toHaveCount(1);
  await page.keyboard.press('Tab');
}
