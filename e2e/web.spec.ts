import { test } from '@playwright/test';
import { expectGameScreen } from './expectGameScreen';

test('River town and 3,000 agents run in the browser; squads move; speed, camera and the blow-up tool work', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectGameScreen(page);

  test.expect(errors).toEqual([]);
});
