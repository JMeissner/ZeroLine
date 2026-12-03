// The map's labels are set in Noto Sans, bundled (`content/fonts`), so the game, the editor
// and `harness map preview` show the same text.
import notoSans from '../../../../content/fonts/NotoSans-Regular.ttf?url';

export const MAP_FONT = 'Noto Sans';

let loading: Promise<void> | undefined;

/** Loads the font once. Wait for it before painting a drawing: Pixi sets text when it's
 * made, so text made earlier stays in the fallback font. Never fails: without the font the
 * labels are set in the system's sans-serif. */
export function loadMapFont(): Promise<void> {
  loading ??= (async () => {
    try {
      const face = new FontFace(MAP_FONT, `url(${notoSans})`);
      document.fonts.add(face);
      await face.load();
    } catch (error) {
      console.warn(`${MAP_FONT} didn't load; map labels use sans-serif`, error);
    }
  })();
  return loading;
}
