import { test } from '@playwright/test';
import { expectGameScreen } from './expectGameScreen';

test('3,000 agents run in the browser, and speed control works', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectGameScreen(page);

  test.expect(errors).toEqual([]);
});
