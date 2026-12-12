// @vitest-environment jsdom
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Button } from './Button';
import { abilityIcon } from './Icon';
import { Kbd } from './Kbd';
import { Medal, MedalRow } from './Medal';
import { Meter } from './Meter';

describe('the kit', () => {
  it('gives every shipped ability an icon of its own', () => {
    const ids = ['artillery_barrage', 'recon_drone', 'air_strike', 'rocket_strike', 'dumb_bomb', 'guided_bomb', 'cruise_missile', 'awacs', 'armor_radar_sweep', 'loitering_munition', 'fighter_cover', 'gunship', 'airlift', 'paratroopers'];
    const icons = ids.map(abilityIcon);
    expect(icons).not.toContain('generic');
    expect(new Set(icons).size).toBe(ids.length);
  });

  it('renders a button key through Kbd', () => {
    render(<Button keyHint="Enter">Start the assault</Button>);
    const button = screen.getByRole('button', { name: /Start the assault/ });
    expect(button.querySelector('kbd')).toHaveTextContent('Enter');
  });

  it('sets a meter’s aria-valuenow from its value', () => {
    render(<Meter label="Momentum" value={0.456} tone="att" />);
    expect(screen.getByRole('meter', { name: 'Momentum' })).toHaveAttribute('aria-valuenow', '46');
  });

  it('shows a medal earned or not', () => {
    render(
      <>
        <Medal tier="gold" state="earned" />
        <Medal tier="diamond" state="empty" />
      </>,
    );
    expect(screen.getByRole('img', { name: 'Gold' })).toHaveAttribute('data-state', 'earned');
    expect(screen.getByRole('img', { name: 'Diamond (not earned)' })).toHaveAttribute('data-state', 'empty');
  });

  it('fills a medal row up to the best', () => {
    const { container } = render(<MedalRow best="silver" />);
    const states = Array.from(container.querySelectorAll('.medal')).map((m) => m.getAttribute('data-state'));
    expect(states).toEqual(['earned', 'earned', 'empty', 'empty', 'empty']);
  });

  it('hides every key hint when key hints are off', () => {
    const style = document.createElement('style');
    style.textContent = "#ui[data-key-hints='hide'] .kbd { display: none; }";
    document.head.appendChild(style);
    const ui = document.createElement('div');
    ui.id = 'ui';
    document.body.appendChild(ui);
    render(<Kbd>Esc</Kbd>, { container: ui });
    const kbd = ui.querySelector('kbd');
    expect(kbd).toBeVisible();
    ui.dataset.keyHints = 'hide';
    expect(kbd).not.toBeVisible();
    ui.remove();
    style.remove();
  });
});
