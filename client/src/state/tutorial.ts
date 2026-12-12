// The UI elements a tutorial card may point at (plan M12, Decision 9): each carries
// `data-tutorial="<anchor>"`. `app/tutorial/script.ts` checks the script's anchors against
// this list, so a renamed element fails the tests instead of a card pointing at nothing.
// Data only.

export const TUTORIAL_ANCHORS = [
  // Prep
  'budget',
  'intel',
  'start',
  // The assault
  'clock',
  'sectors',
  'supplies',
  'abilities',
  'speed',
  'radio',
  'objective',
  'blow',
  'squad',
  // The debrief
  'medal',
  'timeline',
  'next',
] as const;

/** A palette item (`palette.rifle_squad`) or an ability's button (`ability.air_strike`), by
 * content id. */
export type TutorialAnchor = (typeof TUTORIAL_ANCHORS)[number] | `palette.${string}` | `ability.${string}`;

/** The anchor of a palette item. */
export function paletteAnchor(id: string): TutorialAnchor {
  return `palette.${id}`;
}

/** The anchor of an ability's button. */
export function abilityAnchor(id: string): TutorialAnchor {
  return `ability.${id}`;
}
