// The editor's small rules: which map opens first, which names a new map may have, when
// unsaved edits are offered back, and that every tool has help.
import { describe, expect, it } from 'vitest';
import type { ToolChoice } from './doc/store';
import { firstMap, nameProblem } from './mapFile';
import { decide, readMirror, writeMirror } from './recovery';
import { makeTool } from './tools/tools';
import { TOOL_HELP } from './ui/helpText';
import { TOOL_KEYS } from './ui/Toolbar';

const FILES = [
  { name: 'old', modified: 1, missions: 0 },
  { name: 'new', modified: 5, missions: 2 },
];

describe('opening', () => {
  it('opens the map asked for if it is there, else the one changed last, else none', () => {
    expect(firstMap(FILES, 'old')).toBe('old');
    expect(firstMap(FILES, 'river-town')).toBe('new');
    expect(firstMap([], null)).toBeUndefined();
  });

  it('refuses a shipped map’s name, a taken one and one that is no file name', () => {
    expect(nameProblem('river-town', FILES)).toBe('that map ships with the game');
    expect(nameProblem('old', FILES)).toBe('a map with this name exists');
    expect(nameProblem('My map', FILES)).toBe('lowercase words joined by -');
    expect(nameProblem('valley', FILES)).toBeUndefined();
  });
});

describe('recovery', () => {
  it('offers the mirror when it differs from the disk, and says when the disk moved on', () => {
    expect(decide(undefined, 'a')).toEqual({ kind: 'none' });
    expect(decide({ text: 'a', base: 'a', at: 1 }, 'a')).toEqual({ kind: 'none' });
    expect(decide({ text: 'b', base: 'a', at: 7 }, 'a')).toEqual({ kind: 'offer', text: 'b', at: 7, diskChanged: false });
    expect(decide({ text: 'b', base: 'a', at: 7 }, 'c')).toMatchObject({ diskChanged: true });
  });

  it('keeps mirrors under their key', () => {
    const store = new Map<string, string>();
    const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
    writeMirror(storage, 'valley', { text: 't', base: 'b', at: 3 });
    expect([...store.keys()]).toEqual(['zeroline.editor.unsaved.valley']);
    expect(readMirror(storage, 'valley')).toEqual({ text: 't', base: 'b', at: 3 });
    writeMirror(storage, 'valley', undefined);
    expect(readMirror(storage, 'valley')).toBeUndefined();
  });
});

describe('help', () => {
  it('has a line for every tool key and every tool, and every tool has a hint', () => {
    for (const choice of Object.values(TOOL_KEYS)) {
      expect(TOOL_HELP[choice.kind], choice.kind).toBeTruthy();
      expect(makeTool(choice).hint, choice.kind).toMatch(/\w/);
    }
    const kinds = Object.keys(TOOL_HELP) as ToolChoice['kind'][];
    const keyed = new Set(Object.values(TOOL_KEYS).map((c) => c.kind));
    expect(kinds.filter((k) => !keyed.has(k))).toEqual([]);
  });
});
