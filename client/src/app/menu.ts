// The menu's hand-written copy (`content/menu.json`, plan M11.1, Decisions 2 and 4): the
// title's tagline and backdrop, and which missions the list shows, in order, with the copy
// the setup doesn't have. Checked against the missions the client bundles.
import type { MissionId } from '../state/store';

export type MenuMission = { id: MissionId; question: string; length: string; enemy: string };

export type Menu = {
  title: { tagline: string; backdrop: { src: string; focus: string; caption: string | undefined } };
  missions: MenuMission[];
};

function text(value: unknown, where: string): string {
  if (typeof value !== 'string' || value.trim() === '') throw new Error(`menu.json: ${where} must be text`);
  return value;
}

function record(value: unknown, where: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new Error(`menu.json: ${where} must be an object`);
  return value as Record<string, unknown>;
}

/** The menu, or an error naming the first problem. Every listed mission must be one of
 * `known`. */
export function parseMenu(json: unknown, known: readonly MissionId[]): Menu {
  const root = record(json, 'the file');
  const title = record(root.title, 'title');
  const backdrop = record(title.backdrop, 'title.backdrop');
  const missions = root.missions;
  if (!Array.isArray(missions)) throw new Error('menu.json: missions must be a list');
  return {
    title: {
      tagline: text(title.tagline, 'title.tagline'),
      backdrop: {
        src: text(backdrop.src, 'title.backdrop.src'),
        focus: backdrop.focus === undefined ? '50% 50%' : text(backdrop.focus, 'title.backdrop.focus'),
        caption: backdrop.caption === undefined ? undefined : text(backdrop.caption, 'title.backdrop.caption'),
      },
    },
    missions: missions.map((m: unknown, i) => {
      const entry = record(m, `missions[${i}]`);
      const id = text(entry.id, `missions[${i}].id`);
      if (!known.includes(id)) throw new Error(`menu.json: missions[${i}].id "${id}" is not a mission the client has`);
      return {
        id,
        question: text(entry.question, `missions[${i}].question`),
        length: text(entry.length, `missions[${i}].length`),
        enemy: text(entry.enemy, `missions[${i}].enemy`),
      };
    }),
  };
}
