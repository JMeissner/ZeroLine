import { expect, type Page } from '@playwright/test';

/** At 4x, North crossing falls about 40–50 s into the river-breach battle; generous for
 * slow headless runs. */
const FALLS_WITHIN_MS = 75_000;

/** M7's breach (`?mission=river-breach`): at 4x, waves come over North bridge, North
 * crossing falls (the news says so) and the momentum meter rises. */
export async function expectBreach(page: Page): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-state', 'running');
  const bar = page.getByTestId('assault-bar');
  await expect(bar).toContainText('Wave 1/8');
  await expect(page.getByTestId('momentum')).toHaveAttribute('data-momentum', '0');

  const fast = page.getByRole('button', { name: '4x' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');

  await expect(page.getByTestId('news')).toHaveText('North crossing lost', { timeout: FALLS_WITHIN_MS });
  const momentum = Number(await page.getByTestId('momentum').getAttribute('data-momentum'));
  expect(momentum).toBeGreaterThan(0);
}
