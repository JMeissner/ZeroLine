import { test } from '@playwright/test';
import { expectGameScreen } from './expectGameScreen';

test('the game screen loads in the browser and shows a value from sim.wasm', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectGameScreen(page);

  test.expect(errors).toEqual([]);
});
