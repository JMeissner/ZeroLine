// Resize… (Inspector › Map): the map grows or is cropped at its edges by map-wasm's
// `resizeSource` (the same code as `harness map resize`), as one undo step; the tracing
// images and this map's missions move with it and are saved at once.
import type { Edges, MapSource, MapWasm } from '../bridge/mapSource';
import { type Doc, toDoc } from './doc/doc';
import { currentDoc, useEditor } from './doc/store';
import { moved } from './doc/templates';
import type { MissionFiles } from './mission/missionFiles';
import { shiftMission } from './mission/shift';
import type { TemplateFiles } from './templateFiles';

export function resizer(deps: { wasm: MapWasm; missions: MissionFiles; templates: TemplateFiles; apply: (doc: Doc) => void; sized: (doc: Doc) => void }) {
  const editor = useEditor;
  return async (edges: Edges) => {
    const doc = currentDoc(editor.getState());
    if (!doc) return;
    const r = deps.wasm.resizeSource(doc as MapSource, edges);
    if (r.kind === 'refused') return editor.getState().setStatus(r.why);
    const next = toDoc(r.source);
    deps.apply(next);
    deps.sized(next);
    editor.getState().setDialog('none');
    const t = editor.getState().templates;
    if (t.list.length > 0) deps.templates.set({ ...t, list: t.list.map((x) => moved(x, [edges.left, edges.top])) }, true);
    await deps.missions.rewriteAll((m) => shiftMission(m, { left: edges.left, top: edges.top, cell: doc.cellSize }));
    const lost = [...r.report.removed.map((x) => `removed ${x}`), ...r.report.clipped.map((x) => `cut ${x}`)];
    editor.getState().setStatus(`Now ${next.size.width} × ${next.size.height} m${lost.length > 0 ? `: ${lost.join('; ')}` : ''}`);
  };
}
