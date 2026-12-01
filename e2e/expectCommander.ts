import { expect, type Page } from '@playwright/test';

/** At 4x the first gathering is reported within a few seconds of the first wave; the push
 * goes in at most 120 s of game time (30 s at 4x) after it. Generous for slow headless
 * runs. */
const MASSING_WITHIN_MS = 60_000;
const ATTACK_WITHIN_MS = 90_000;

/** M8's commander, once the assault has started on River town: at 4x the radio says the
 * enemy is massing opposite a west-bank sector and the map's intel arrow shows it; later
 * the push goes in on that same sector. */
export async function expectCommander(page: Page): Promise<void> {
  const fast = page.getByRole('button', { name: '4×' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');

  const radio = page.getByTestId('radio');
  const massing = radio.getByRole('listitem').filter({ hasText: /Enemy (armor )?massing opposite (North crossing|Old town|Mill quarter)$/ });
  await expect(massing.first()).toBeVisible({ timeout: MASSING_WITHIN_MS });
  const text = (await massing.first().textContent()) ?? '';
  const sector = /opposite (.+)$/.exec(text)?.[1] ?? '';
  await expect(radio).toHaveAttribute('data-intel', /^massing:\d+$/);
  const target = ((await radio.getAttribute('data-intel')) ?? '').split(':')[1];

  const attacking = radio.getByRole('listitem').filter({ hasText: new RegExp(`Enemy attacking ${sector}$`) });
  await expect(attacking.first()).toBeVisible({ timeout: ATTACK_WITHIN_MS });
  await expect(radio).toHaveAttribute('data-intel', `attacking:${target}`);
}
