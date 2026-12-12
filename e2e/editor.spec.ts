import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import { fit, worldToScreen } from '../client/src/render/camera';
import { EDITOR_MAPS, EDITOR_MISSIONS, fixtureMap, removeMap } from './editorMaps';

// The map editor against the preview server, whose files live in EDITOR_MAPS
// (playwright.config.ts), not maps-src/ and content/. Builds are off there: a save is
// reported built at once. Each test makes its own maps and removes them.
const RUN = Date.now().toString(36);
const made: string[] = [];
const named = (what: string) => {
  const name = `${what}-${RUN}`;
  made.push(name);
  return name;
};

test.afterAll(() => {
  for (const name of [...made, 'river-town']) removeMap(name);
});

/** Practice field's size (maps-src/practice-field.map.json). */
const SIZE = { width: 480, height: 320 };

/** The screen point (px) of a map point (m), with the view fitted to the map. */
async function screenAt(page: Page, p: [number, number], size = SIZE): Promise<{ x: number; y: number }> {
  const box = await page.locator('#editor-canvas canvas').boundingBox();
  if (!box) throw new Error('no canvas');
  const margin = Math.max(size.width, size.height) * 0.08;
  const room = { width: size.width + 2 * margin, height: size.height + 2 * margin };
  const s = worldToScreen(fit(box, room), { x: p[0] + margin, y: p[1] + margin }, box);
  return { x: box.x + s.x, y: box.y + s.y };
}

async function clickAt(page: Page, p: [number, number]): Promise<void> {
  const s = await screenAt(page, p);
  await page.mouse.click(s.x, s.y);
}

async function dragOver(page: Page, from: [number, number], to: [number, number]): Promise<void> {
  const a = await screenAt(page, from);
  const b = await screenAt(page, to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2, { steps: 4 });
  await page.mouse.move(b.x, b.y, { steps: 4 });
  await page.mouse.up();
}

const status = (page: Page) => page.locator('.ed-status');
const layers = (page: Page) => page.getByRole('region', { name: 'Layers' });

/** Opens the editor on `name` and waits for its first compile. */
async function open(page: Page, name: string): Promise<void> {
  await page.goto(`/editor.html?map=${name}`);
  await expect(status(page)).toContainText(`Opened ${name}`);
  await expect(page.locator('.ed-problems h2')).not.toContainText('Checking');
}

/** Errors the page throws, checked at the end of each test. */
function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  return errors;
}

test('Protection: River town is never listed, opened or written', async ({ page, request }) => {
  const errors = watchErrors(page);
  fixtureMap('river-town', 'river-town');
  const mine = named('mine');
  fixtureMap(mine);
  await page.goto('/editor.html?map=river-town');
  await expect(status(page)).toContainText('Opened');
  await expect(status(page)).not.toContainText('river-town');
  await page.getByRole('button', { name: /^mine-/ }).click();
  const dialog = page.getByRole('form', { name: 'Open map' });
  await expect(dialog.getByRole('listitem', { name: mine })).toBeVisible();
  await expect(dialog.getByRole('listitem', { name: 'river-town' })).toHaveCount(0);
  expect((await request.get('/__maps/file/river-town')).status()).toBe(403);
  expect((await request.put('/__maps/file/river-town', { data: '{}' })).status()).toBe(403);
  expect(errors).toEqual([]);
});

test('Open: another map opens from the Open dialog, and a new map is made', async ({ page }) => {
  const errors = watchErrors(page);
  const [a, b, fresh] = [named('alpha'), named('beta'), named('fresh')];
  fixtureMap(a);
  fixtureMap(b);
  await open(page, a);
  await page.getByRole('button', { name: a }).click();
  await page.getByRole('form', { name: 'Open map' }).getByRole('listitem', { name: b }).getByRole('button', { name: 'Open' }).click();
  await expect(status(page)).toContainText(`Opened ${b}`);

  await page.getByRole('button', { name: 'New', exact: true }).click();
  const dialog = page.getByRole('form', { name: 'New map' });
  await dialog.getByLabel('File name').fill('river-town');
  await expect(dialog).toContainText('ships with the game');
  await dialog.getByLabel('File name').fill(fresh);
  await dialog.getByRole('button', { name: 'Create' }).click();
  await expect(status(page)).toContainText(`Opened ${fresh}`);
  await expect(page.locator('.ed-problems h2')).toContainText('0 errors');
  expect(errors).toEqual([]);
});

test('Changed on disk: a clean document reloads; with edits a banner offers Reload and Keep mine', async ({ page }) => {
  const errors = watchErrors(page);
  const name = named('disk');
  const file = fixtureMap(name);
  await open(page, name);
  const text = readFileSync(file, 'utf8');
  writeFileSync(file, text.replace(`"name": "${name}"`, '"name": "Changed once"'));
  await expect(status(page)).toContainText('Reloaded from disk');
  await expect(page.getByRole('region', { name: 'Inspector' }).getByLabel('Name')).toHaveValue('Changed once');

  // An edit, then the file changes again: the banner.
  await page.getByRole('region', { name: 'Inspector' }).getByLabel('Name').fill('Mine now');
  writeFileSync(file, text.replace(`"name": "${name}"`, '"name": "Changed twice"'));
  const banner = page.getByRole('alert').filter({ hasText: 'Changed on disk' });
  await expect(banner).toBeVisible();
  await banner.getByRole('button', { name: 'Keep mine' }).click();
  await expect(banner).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Inspector' }).getByLabel('Name')).toHaveValue('Mine now');
  writeFileSync(file, text.replace(`"name": "${name}"`, '"name": "Changed thrice"'));
  await banner.getByRole('button', { name: 'Reload' }).click();
  await expect(page.getByRole('region', { name: 'Inspector' }).getByLabel('Name')).toHaveValue('Changed thrice');
  expect(errors).toEqual([]);
});

/** A 64 × 32 px PNG, drawn by the browser. */
async function png(page: Page): Promise<Buffer> {
  const data = await page.evaluate(() => {
    const c = document.createElement('canvas');
    c.width = 64;
    c.height = 32;
    const g = c.getContext('2d');
    if (g) {
      g.fillStyle = '#c04';
      g.fillRect(0, 0, 64, 32);
    }
    return c.toDataURL('image/png').split(',')[1] ?? '';
  });
  return Buffer.from(data, 'base64');
}

test('Templates: an image added, moved, faded, kept over a reload, removed', async ({ page }) => {
  const errors = watchErrors(page);
  const name = named('trace');
  fixtureMap(name);
  await open(page, name);
  await layers(page).getByLabel('Image to trace').setInputFiles({ name: 'Photo.png', mimeType: 'image/png', buffer: await png(page) });
  await expect(status(page)).toContainText('Added photo.png');
  const templates = layers(page).getByRole('button', { name: /Templates/ });
  await expect(templates).toContainText('1');
  await dragOver(page, [240, 160], [260, 170]);
  await expect(status(page)).toContainText('Moved template');
  await page.getByRole('region', { name: 'Inspector' }).getByLabel('Opacity').fill('0.3');
  const sidecar = join(EDITOR_MAPS, 'templates', name, 'templates.json');
  await expect.poll(() => (existsSync(sidecar) ? (JSON.parse(readFileSync(sidecar, 'utf8')) as { templates: { opacity: number; at: number[] }[] }).templates[0]?.opacity : 0)).toBe(0.3);

  await page.reload();
  await expect(status(page)).toContainText(`Opened ${name}`);
  await expect(templates).toContainText('1');
  await layers(page).getByTitle('Remove the image').click();
  await expect(templates).toContainText('0');
  await expect.poll(() => existsSync(join(EDITOR_MAPS, 'templates', name, 'photo.png'))).toBe(false);
  expect(errors).toEqual([]);
});

test('File management: Save as with missions, then rename, then delete', async ({ page }) => {
  const errors = watchErrors(page);
  const [name, copy, renamed] = [named('files'), named('files-copy'), named('files-moved')];
  fixtureMap(name);
  await open(page, name);
  await page.keyboard.press('Control+Shift+S');
  const saveAs = page.getByRole('form', { name: 'Save as' });
  await saveAs.getByLabel('Name').fill(copy);
  await saveAs.getByRole('button', { name: 'Save as' }).click();
  await expect(status(page)).toContainText(`Saved as ${copy}`);
  await expect(page.getByRole('button', { name: copy })).toBeVisible();
  expect(JSON.parse(readFileSync(join(EDITOR_MAPS, `${copy}.map.json`), 'utf8')).name).toMatch(/^Files copy/);

  await page.getByRole('button', { name: copy }).click();
  const dialog = page.getByRole('form', { name: 'Open map' });
  await dialog.getByRole('listitem', { name: copy }).getByRole('button', { name: 'Rename' }).click();
  await dialog.getByLabel(`Rename ${copy} to`).fill(renamed);
  await dialog.getByRole('group').getByRole('button', { name: 'Rename' }).click();
  await expect(status(page)).toContainText(`Renamed ${copy} to ${renamed}`);
  expect(existsSync(join(EDITOR_MAPS, `${copy}.map.json`))).toBe(false);

  // The dialog stays open for the next file operation.
  await dialog.getByRole('listitem', { name: renamed }).getByRole('button', { name: 'Delete' }).click();
  await dialog.getByRole('alertdialog').getByRole('button', { name: 'Delete' }).click();
  await expect(status(page)).toContainText(`Deleted ${renamed}`);
  expect(existsSync(join(EDITOR_MAPS, `${renamed}.map.json`))).toBe(false);
  expect(errors).toEqual([]);
});

test('Resize: the map grows 100 m west and still has no errors', async ({ page }) => {
  const errors = watchErrors(page);
  const name = named('grow');
  fixtureMap(name);
  await open(page, name);
  await page.getByRole('region', { name: 'Inspector' }).getByRole('button', { name: 'Resize…' }).click();
  const dialog = page.getByRole('form', { name: 'Resize' });
  await dialog.getByLabel('West (m)').fill('100');
  await expect(dialog).toContainText('480 × 320 m → 580 × 320 m');
  await dialog.getByRole('button', { name: 'Resize' }).click();
  await expect(status(page)).toContainText('Now 580 × 320 m');
  await expect(page.locator('.ed-problems h2')).toContainText(/No problems|0 errors/);
  await page.keyboard.press('Control+s');
  await expect(status(page)).toContainText(`Saved ${name}`);
  const saved = JSON.parse(readFileSync(join(EDITOR_MAPS, `${name}.map.json`), 'utf8')) as { size: { width: number }; buildings: { rect: number[] }[] };
  expect(saved.size.width).toBe(580);
  expect(saved.buildings[0]?.rect[0]).toBe(160);
  expect(errors).toEqual([]);
});

test('Recovery: edits left unsaved in a closed tab are offered back and restored', async ({ page }) => {
  const errors = watchErrors(page);
  page.on('dialog', (d) => void d.accept());
  const name = named('crash');
  fixtureMap(name);
  await open(page, name);
  await page.getByRole('region', { name: 'Inspector' }).getByLabel('Name').fill('Not saved');
  // The mirror is written once the edits settle (1 s).
  await page.waitForTimeout(1500);
  await page.reload();
  const banner = page.getByRole('alert', { name: 'Unsaved edits' });
  await expect(banner).toBeVisible();
  await banner.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByRole('region', { name: 'Inspector' }).getByLabel('Name')).toHaveValue('Not saved');
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
  expect(errors).toEqual([]);
});

test('Selection: a box picks the farm buildings; copy and paste them elsewhere', async ({ page }) => {
  const errors = watchErrors(page);
  const name = named('select');
  fixtureMap(name);
  await open(page, name);
  // The Farmhouse (60, 140) and the Barn (100, 170) lie wholly inside this box.
  await dragOver(page, [50, 135], [125, 190]);
  await expect(status(page)).toContainText('picked');
  await expect(page.getByRole('region', { name: 'Inspector' })).toContainText('picked');
  await page.keyboard.press('Control+c');
  await expect(status(page)).toContainText('Copied');
  const there = await screenAt(page, [360, 250]);
  await page.mouse.move(there.x, there.y);
  await page.keyboard.press('Control+v');
  await expect(status(page)).toContainText('Pasted');
  await expect(layers(page).getByRole('button', { name: /Buildings/ })).toContainText('6');
  expect(errors).toEqual([]);
});

test('Missions: a new mission, a sector given to the attacker, a wave added, no errors, saved; Test play opens it', async ({ page }) => {
  const errors = watchErrors(page);
  page.on('dialog', (d) => void d.accept('hold'));
  const name = named('mission');
  fixtureMap(name);
  await open(page, name);
  await page.getByRole('group', { name: 'Mode' }).getByRole('button', { name: 'Missions' }).click();
  await page.getByRole('button', { name: 'New mission' }).click();
  await expect(status(page)).toContainText('Opened mission hold');
  const form = page.getByRole('region', { name: 'Mission', exact: true });
  await expect(form).toContainText('Attacker: East bank');

  // Territory: Riverside (x 160 to 250) passes to the attacker.
  await clickAt(page, [205, 60]);
  await expect(status(page)).toContainText('Riverside to the attacker');
  await expect(form).toContainText('Attacker: East bank, Riverside');
  await form.getByRole('button', { name: 'Add wave' }).click();
  await expect(form.getByText(/^Wave 4/)).toBeVisible();
  await expect(page.getByRole('region', { name: 'Mission problems' }).locator('h2')).toContainText(/No problems|0 errors/);
  await page.getByRole('button', { name: 'Save mission' }).click();
  await expect(status(page)).toContainText('Saved mission hold');
  const saved = JSON.parse(readFileSync(join(EDITOR_MISSIONS, name, 'hold.json'), 'utf8')) as { territory: { attacker: string[] }; attack: { waves: unknown[] } };
  expect(saved.territory.attacker).toEqual(['East bank', 'Riverside']);
  expect(saved.attack.waves).toHaveLength(4);

  const [game] = await Promise.all([page.waitForEvent('popup'), page.getByRole('button', { name: 'Test play mission' }).click()]);
  expect(game.url()).toContain(`?map=${name}&mission=${encodeURIComponent(`${name}/hold`)}`);
  await game.close();
  expect(errors).toEqual([]);
});

test('Test play: saves the map and opens the game on it', async ({ page }) => {
  const errors = watchErrors(page);
  const name = named('play');
  fixtureMap(name);
  await open(page, name);
  const [game] = await Promise.all([page.waitForEvent('popup'), page.getByRole('button', { name: 'Test play', exact: true }).click()]);
  expect(game.url()).toContain(`?map=${name}`);
  await game.close();
  expect(errors).toEqual([]);
});
