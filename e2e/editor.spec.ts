import { existsSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { EDITOR_MAPS } from './editorMaps';

// The map editor against the preview server, whose map files live in EDITOR_MAPS
// (playwright.config.ts), not maps-src/.
const NAME = `smoke-${Date.now()}`;
const FILE = join(EDITOR_MAPS, `${NAME}.map.json`);

test.afterAll(() => rmSync(FILE, { force: true }));

test('The map editor: a new map, a road drawn, saved, and there again after a reload', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/editor.html');
  // With no maps yet the editor asks for a new one; with some, it opens one.
  const dialog = page.getByRole('form', { name: 'New map' });
  await expect(dialog.or(page.locator('.ed-status', { hasText: 'Opened' }))).toBeVisible();
  if (!(await dialog.isVisible())) await page.getByRole('button', { name: 'New', exact: true }).click();
  await dialog.getByLabel('File name').fill(NAME);
  await dialog.getByLabel('Width (m)').fill('200');
  await dialog.getByLabel('Height (m)').fill('120');
  await dialog.getByRole('button', { name: 'Create' }).click();
  await expect(page.locator('.ed-status')).toContainText(`Opened ${NAME}`);
  await expect(page.locator('.ed-problems h2')).toContainText('No problems');

  // A road across the map: three clicks and Enter.
  const canvas = page.locator('#editor-canvas canvas');
  const box = await canvas.boundingBox();
  if (!box) throw new Error('no canvas');
  await page.keyboard.press('r');
  for (const [x, y] of [
    [0.3, 0.45],
    [0.5, 0.55],
    [0.7, 0.5],
  ] as const) {
    await page.mouse.click(box.x + box.width * x, box.y + box.height * y);
  }
  await page.keyboard.press('Enter');
  const inspector = page.getByRole('region', { name: 'Inspector' });
  await expect(inspector).toContainText('roads');
  await expect(page.getByRole('button', { name: 'Save' })).toBeEnabled();
  await page.keyboard.press('Control+s');
  await expect(page.locator('.ed-status')).toContainText(`Saved ${NAME}`);

  const saved = JSON.parse(readFileSync(FILE, 'utf8')) as { roads: { id: string; points: number[][] }[] };
  expect(saved.roads).toHaveLength(1);
  expect(saved.roads[0]?.points).toHaveLength(3);

  await page.reload();
  await expect(page.locator('.ed-status')).toContainText(`Opened ${NAME}`);
  await expect(page.getByRole('region', { name: 'Layers' }).getByRole('button', { name: /Roads/ })).toContainText('1');
  expect(existsSync(FILE)).toBe(true);
  expect(errors).toEqual([]);
});
