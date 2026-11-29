import { expect, type Page } from '@playwright/test';

/** The M0 game screen: a battlefield canvas and a status computed by sim.wasm in the worker. */
export async function expectGameScreen(page: Page): Promise<void> {
  await expect(page.getByTestId('sim-status')).toHaveText(/sim\.wasm · tick 100 · 0x[0-9a-f]{16}/);
  await expect(page.locator('#battlefield canvas')).toBeVisible();
}
