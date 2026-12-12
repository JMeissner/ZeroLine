// Missions mode: the open map's missions (content/missions/<map>/<id>.json) listed, opened,
// made from the starter, duplicated, deleted and saved; the open one checked after every edit
// and compile (map-wasm's checkMission, as `harness mission check`), and every one of them
// against the latest compile for the map's Problems panel. Map edits reach the missions: a
// renamed sector, entry or bridge is renamed in each.
import { decodeSectors } from '../../bridge/mapGrid';
import type { MapWasm } from '../../bridge/mapSource';
import type { MissionSetup } from '../../bridge/protocol';
import { CONTENT, STARTER } from '../content';
import type { Point } from '../doc/doc';
import { titleOf } from '../doc/newMap';
import { builtMap, currentMission, isMissionDirty, useEditor } from '../doc/store';
import { deleteMission, listMissions, readMission, writeMission } from '../files';
import { decide, readMirror, settle, writeMirror } from '../recovery';
import type { MissionContext } from '../tools/Tool';
import type { MissionActions } from '../ui/actions';
import { prepOf } from './edits';
import { type Renamed, renameInMission } from './rename';

/** What the overlay shows of the open mission. */
export type MissionPicture = {
  defender: readonly string[];
  attacker: readonly string[];
  deploy: readonly string[];
  keep: readonly string[];
  /** Every bridge, drawn by hand or built over a crossing; `target` when it's to be blown. */
  bridges: readonly { name: string; rect: readonly [number, number, number, number]; target: boolean }[];
  homes: { defender: Point; attacker: Point };
  /** The command post's middle, if the mission has one. */
  commandPost: Point | undefined;
};

/** A mission file's text: as `harness mission` writes it. */
export function missionText(m: MissionSetup): string {
  return `${JSON.stringify(m, null, 2)}\n`;
}

const MISSION_ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const later = settle(1000);

export function missionFiles(wasm: MapWasm) {
  const editor = useEditor;
  const status = (e: unknown) => editor.getState().setStatus(e instanceof Error ? e.message : String(e));
  const mapName = () => {
    const f = editor.getState().file;
    return f.kind === 'open' ? f.name : undefined;
  };
  /** The missions of the open map as last read, by id. */
  let docs = new Map<string, MissionSetup>();

  const parse = (text: string): MissionSetup | string => {
    try {
      return JSON.parse(text) as MissionSetup;
    } catch (e) {
      return `not JSON: ${e instanceof Error ? e.message : String(e)}`;
    }
  };

  const check = () => {
    const s = editor.getState();
    const doc = currentMission(s);
    const built = builtMap(s);
    if (!doc || !built) return s.setMissionProblems([]);
    try {
      s.setMissionProblems(wasm.checkMission(CONTENT, built.map, doc));
    } catch (e) {
      s.setMissionProblems([{ severity: 'error', field: '', message: e instanceof Error ? e.message : String(e) }]);
    }
  };

  const checkAll = () => {
    const s = editor.getState();
    const built = builtMap(s);
    if (!built) return;
    const all: Record<string, ReturnType<MapWasm['checkMission']>> = {};
    for (const [id, doc] of docs) {
      const open = s.mission.kind === 'open' && s.mission.id === id ? currentMission(s) : undefined;
      try {
        all[id] = wasm.checkMission(CONTENT, built.map, open ?? doc);
      } catch (e) {
        all[id] = [{ severity: 'error', field: '', message: e instanceof Error ? e.message : String(e) }];
      }
    }
    s.setMapMissionProblems(all);
  };

  const list = async (map: string) => {
    try {
      const entries = await listMissions(map);
      const next = new Map<string, MissionSetup>();
      await Promise.all(
        entries.map(async (e) => {
          const doc = parse(await readMission(map, e.id));
          if (typeof doc !== 'string') next.set(e.id, doc);
        }),
      );
      if (mapName() !== map) return;
      docs = next;
      editor.getState().setMissions(entries);
      checkAll();
    } catch (e) {
      status(e);
    }
  };

  const open = async (id: string, ask = true) => {
    const map = mapName();
    if (!map) return;
    if (ask && isMissionDirty(editor.getState()) && !window.confirm('Drop the unsaved edits to the mission?')) return;
    try {
      const text = await readMission(map, id);
      const doc = parse(text);
      if (typeof doc === 'string') throw new Error(`${id}: ${doc}`);
      editor.getState().openMission(id, text, doc);
      editor.getState().setStatus(`Opened mission ${id}`);
      check();
      const offer = decide(readMirror(localStorage, `${map}/${id}`), text);
      if (offer.kind === 'offer') editor.getState().setRecovery({ kind: 'offered', what: 'mission', at: offer.at, text: offer.text, diskChanged: offer.diskChanged });
    } catch (e) {
      status(e);
    }
  };

  const save = async (): Promise<boolean> => {
    const s = editor.getState();
    const map = mapName();
    const doc = currentMission(s);
    if (!map || s.mission.kind !== 'open' || !doc) return false;
    const text = missionText(doc);
    try {
      await writeMission(map, s.mission.id, text);
      editor.getState().savedMission(text, doc);
      docs.set(s.mission.id, doc);
      writeMirror(localStorage, `${map}/${s.mission.id}`, undefined);
      editor.getState().setStatus(`Saved mission ${s.mission.id}`);
      return true;
    } catch (e) {
      status(e);
      return false;
    }
  };

  /** Asks for a mission id that's free. */
  const askId = (question: string, suggestion: string): string | undefined => {
    const id = window.prompt(question, suggestion)?.trim();
    if (!id) return undefined;
    if (!MISSION_ID.test(id)) return void editor.getState().setStatus('A mission id is lowercase words joined by -');
    if (editor.getState().missions.some((m) => m.id === id)) return void editor.getState().setStatus(`${id} exists`);
    return id;
  };

  const mirror = () =>
    later(() => {
      const s = editor.getState();
      const map = mapName();
      const doc = currentMission(s);
      if (!map || s.mission.kind !== 'open' || !doc) return;
      writeMirror(localStorage, `${map}/${s.mission.id}`, isMissionDirty(s) ? { text: missionText(doc), base: s.mission.saved, at: Date.now() } : undefined);
    });

  return {
    list,
    save,
    dirty: () => isMissionDirty(editor.getState()),

    /** The mission or the compile changed: check again, and mirror the edits. */
    changed(compiled: boolean) {
      check();
      if (compiled) checkAll();
      mirror();
    },

    async diskChanged(map: string, id: string) {
      if (map !== mapName()) return;
      await list(map);
      const s = editor.getState();
      if (s.mission.kind !== 'open' || s.mission.id !== id) return;
      const file = s.mission;
      const text = await readMission(map, id).catch(() => undefined);
      if (text === undefined || text === file.saved) return;
      if (isMissionDirty(editor.getState())) return editor.getState().setMissionDisk({ kind: 'changed', text });
      const doc = parse(text);
      if (typeof doc === 'string') return;
      editor.getState().editMission(doc);
      editor.getState().savedMission(text, doc);
    },

    /** A sector, entry or bridge was renamed on the map: every mission follows. */
    async renamed(r: Renamed) {
      const map = mapName();
      if (!map) return;
      const s = editor.getState();
      for (const [id, doc] of docs) {
        const isOpen = s.mission.kind === 'open' && s.mission.id === id;
        const next = renameInMission(isOpen ? (currentMission(s) ?? doc) : doc, r);
        if (next === doc && !isOpen) continue;
        if (isOpen) {
          editor.getState().editMission(next);
          await save();
        } else if (JSON.stringify(next) !== JSON.stringify(doc)) {
          await writeMission(map, id, missionText(next)).catch(status);
          docs.set(id, next);
        }
      }
    },

    /** Every mission of the map, with edits made to it. */
    async rewriteAll(change: (m: MissionSetup) => MissionSetup) {
      const map = mapName();
      if (!map) return;
      const s = editor.getState();
      for (const [id, doc] of docs) {
        const isOpen = s.mission.kind === 'open' && s.mission.id === id;
        if (isOpen) {
          const current = currentMission(editor.getState());
          if (current) editor.getState().editMission(change(current));
          await save();
        } else {
          const next = change(doc);
          await writeMission(map, id, missionText(next)).catch(status);
          docs.set(id, next);
        }
      }
    },

    context(): MissionContext | undefined {
      const s = editor.getState();
      const doc = currentMission(s);
      const built = builtMap(s);
      if (s.mode !== 'missions' || !doc || !built) return undefined;
      const map = built.map;
      const grid = decodeSectors(map);
      return {
        doc,
        sectorAt: (p) => {
          const x = Math.floor(p[0] / map.cellSize);
          const y = Math.floor(p[1] / map.cellSize);
          if (x < 0 || y < 0 || x >= map.width || y >= map.height) return undefined;
          const i = grid.cells[y * map.width + x];
          return i === undefined ? undefined : map.sectors[i]?.name;
        },
        bridgeAt: (p) => bridges().find((b) => p[0] >= b.rect[0] && p[1] >= b.rect[1] && p[0] <= b.rect[0] + b.rect[2] && p[1] <= b.rect[1] + b.rect[3])?.name,
      };
    },

    picture(): MissionPicture | undefined {
      const doc = currentMission(editor.getState());
      if (!doc) return undefined;
      const targets = doc.objective?.kind === 'demolish' ? doc.objective.bridges : [];
      return {
        defender: doc.territory.defender,
        attacker: doc.territory.attacker,
        deploy: prepOf(doc)?.deploy ?? [],
        keep: doc.objective?.keep ?? [],
        bridges: bridges().map((b) => ({ ...b, target: targets.includes(b.name) })),
        homes: { defender: [doc.home.defender.x, doc.home.defender.y], attacker: [doc.home.attacker.x, doc.home.attacker.y] },
        commandPost: doc.commandPost && [doc.commandPost.at.x, doc.commandPost.at.y],
      };
    },

    actions(deps: { testPlay: (url: string) => void }): MissionActions {
      return {
        onMode: (mode) => {
          const s = editor.getState();
          s.setMode(mode);
          const map = mapName();
          if (mode === 'missions' && map) {
            void list(map).then(() => {
              const first = editor.getState().missions[0];
              if (editor.getState().mission.kind === 'none' && first) void open(first.id, false);
            });
          }
        },
        onMissionTool: (tool) => editor.getState().setMissionTool(tool),
        onOpenMission: (id) => void open(id),
        onNewMission: async () => {
          const map = mapName();
          const built = builtMap(editor.getState());
          if (!map) return;
          if (!built || built.problems.some((p) => p.severity === 'error')) return editor.getState().setStatus('Fix the map’s errors first');
          const id = askId('The new mission’s id (lowercase words joined by -)', 'hold');
          if (!id) return;
          try {
            const setup = wasm.starterMission(built.map, STARTER);
            const named: MissionSetup = { ...setup, briefing: { name: titleOf(id), text: setup.briefing?.text ?? '' } };
            await writeMission(map, id, missionText(named), true);
            await list(map);
            await open(id, false);
          } catch (e) {
            status(e);
          }
        },
        onDuplicateMission: async (from) => {
          const map = mapName();
          if (!map) return;
          const id = askId('The copy’s id', `${from}-2`);
          if (!id) return;
          try {
            await writeMission(map, id, await readMission(map, from), true);
            await list(map);
            await open(id);
          } catch (e) {
            status(e);
          }
        },
        onDeleteMission: async (id) => {
          const map = mapName();
          if (!map || !window.confirm(`Delete the mission ${id}?`)) return;
          try {
            await deleteMission(map, id);
            writeMirror(localStorage, `${map}/${id}`, undefined);
            const s = editor.getState();
            if (s.mission.kind === 'open' && s.mission.id === id) s.closeMission();
            await list(map);
          } catch (e) {
            status(e);
          }
        },
        onSaveMission: () => void save(),
        onMissionChange: (doc, label) => {
          editor.getState().editMission(doc);
          editor.getState().setStatus(label);
        },
        onReloadMission: () => {
          const s = editor.getState();
          if (s.mission.kind !== 'open' || s.mission.disk.kind !== 'changed') return;
          const text = s.mission.disk.text;
          const doc = parse(text);
          if (typeof doc === 'string') return s.setStatus(`The file on disk is ${doc}`);
          s.editMission(doc);
          s.savedMission(text, doc);
        },
        onKeepMineMission: () => editor.getState().setMissionDisk({ kind: 'same' }),
        onRestoreMission: () => {
          const s = editor.getState();
          const r = s.recovery;
          if (r.kind !== 'offered' || r.what !== 'mission') return;
          const doc = parse(r.text);
          s.setRecovery({ kind: 'none' });
          if (typeof doc !== 'string') s.editMission(doc);
        },
        onDiscardMission: () => {
          const s = editor.getState();
          const map = mapName();
          if (map && s.mission.kind === 'open') writeMirror(localStorage, `${map}/${s.mission.id}`, undefined);
          s.setRecovery({ kind: 'none' });
        },
        onTestPlayMission: async () => {
          const s = editor.getState();
          const map = mapName();
          if (!map || s.mission.kind !== 'open') return;
          if (isMissionDirty(s) && !(await save())) return;
          deps.testPlay(`./?map=${encodeURIComponent(map)}&mission=${encodeURIComponent(`${map}/${s.mission.id}`)}`);
        },
      };
    },
  };

  /** Every bridge of the built map: drawn by hand, then built over crossings. */
  function bridges(): { name: string; rect: [number, number, number, number] }[] {
    const s = editor.getState();
    const doc = s.history?.present;
    const built = builtMap(s);
    const hand = (doc?.bridges ?? []).map((b) => ({ name: b.name, rect: b.rect as [number, number, number, number] }));
    const derived = (built?.bridges ?? []).map((b) => ({ name: b.name, rect: b.rect as [number, number, number, number] }));
    return [...hand, ...derived];
  }
}

export type MissionFiles = ReturnType<typeof missionFiles>;
