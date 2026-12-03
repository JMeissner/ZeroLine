// The open map's tracing images on disk: the sidecar is read when the map opens and written
// after every change (a drag's end, a field, an image added or removed), and images are
// uploaded, downscaled first when they're larger than the GPU can draw.
import type { Point } from './doc/doc';
import { type Templates, useEditor } from './doc/store';
import { imageName, nextTemplateId, parseTemplates, placed, scaledByTwoPoints, type Template, templatesText } from './doc/templates';
import { deleteTemplateImage, readTemplates, writeTemplateImage, writeTemplates } from './files';

export type TemplateDeps = {
  /** Where a new image goes: the middle of the view (m). */
  viewCentre: () => Point;
  /** The largest texture side the GPU draws. */
  maxTexture: number;
};

export function templateFiles(deps: TemplateDeps) {
  const editor = useEditor;
  const status = (e: unknown) => editor.getState().setStatus(e instanceof Error ? e.message : String(e));
  const mapName = () => {
    const f = editor.getState().file;
    return f.kind === 'open' ? f.name : undefined;
  };
  let saving = Promise.resolve();

  /** Writes the sidecar, one write after another. */
  const save = () => {
    const name = mapName();
    if (!name) return;
    const text = templatesText(editor.getState().templates.list);
    saving = saving.then(() => writeTemplates(name, text)).catch(status);
  };
  const set = (templates: Templates, write: boolean) => {
    editor.getState().setTemplates(templates);
    if (write) save();
  };
  const change = (id: string, change: (t: Template) => Template, label: string) => {
    const s = editor.getState().templates;
    set({ ...s, list: s.list.map((t) => (t.id === id ? change(t) : t)) }, true);
    editor.getState().setStatus(label);
  };

  return {
    set,
    change,
    async load(name: string) {
      try {
        const list = parseTemplates(await readTemplates(name));
        if (mapName() === name) editor.getState().setTemplates({ list, selected: undefined, aspects: {} });
      } catch (e) {
        status(e);
      }
    },
    /** An image's aspect, once it has loaded. */
    loaded(file: string, aspect: number) {
      const s = editor.getState().templates;
      if (s.aspects[file] !== aspect) editor.getState().setTemplates({ ...s, aspects: { ...s.aspects, [file]: aspect } });
    },
    async add(file: File) {
      const name = mapName();
      const doc = editor.getState().history?.present;
      if (!name || !doc) return;
      try {
        const image = await fitted(file, deps.maxTexture);
        const s = editor.getState().templates;
        const ext = image.blob.type === 'image/jpeg' ? 'jpg' : image.blob.type === 'image/webp' ? 'webp' : 'png';
        const fileName = imageName(`${file.name.replace(/\.[^.]*$/, '')}.${ext}`, s.list.map((t) => t.file));
        await writeTemplateImage(name, fileName, image.blob);
        const t = placed(nextTemplateId(s.list), fileName, deps.viewCentre(), doc.size.width, image.aspect);
        const now = editor.getState().templates;
        set({ list: [...now.list, t], selected: t.id, aspects: { ...now.aspects, [fileName]: image.aspect } }, true);
        editor.getState().setTool({ kind: 'template', step: 'arrange' });
        editor.getState().setStatus(image.scaled ? `Added ${fileName} (made smaller to fit the GPU)` : `Added ${fileName}`);
      } catch (e) {
        status(e);
      }
    },
    async remove(id: string) {
      const name = mapName();
      const s = editor.getState().templates;
      const t = s.list.find((x) => x.id === id);
      if (!name || !t) return;
      set({ ...s, list: s.list.filter((x) => x.id !== id), selected: undefined }, true);
      // The image goes too, unless another template shows it.
      if (!s.list.some((x) => x.id !== id && x.file === t.file)) await deleteTemplateImage(name, t.file).catch(status);
      editor.getState().setStatus(`Removed ${t.file}`);
    },
    /** Asks for the true distance between two points marked on a template, and rescales it. */
    askDistance(id: string, a: Point, b: Point) {
      const answer = window.prompt('True distance between the two points (m)?');
      if (answer === null) return;
      const t = editor.getState().templates.list.find((x) => x.id === id);
      if (!t) return;
      const next = scaledByTwoPoints(t, a, b, Number(answer));
      if (typeof next === 'string') return editor.getState().setStatus(next);
      change(id, () => next, `Scaled to ${answer} m between the points`);
    },
  };
}

export type TemplateFiles = ReturnType<typeof templateFiles>;

/** The image as uploaded: as it is, or drawn smaller when a side is over `max` px. */
async function fitted(file: File, max: number): Promise<{ blob: Blob; aspect: number; scaled: boolean }> {
  const bitmap = await createImageBitmap(file);
  const aspect = bitmap.height / bitmap.width;
  const side = Math.max(bitmap.width, bitmap.height);
  if (side <= max && ['image/png', 'image/jpeg', 'image/webp'].includes(file.type)) {
    bitmap.close();
    return { blob: file, aspect, scaled: false };
  }
  const k = Math.min(1, max / side);
  const canvas = new OffscreenCanvas(Math.max(1, Math.round(bitmap.width * k)), Math.max(1, Math.round(bitmap.height * k)));
  canvas.getContext('2d')?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  const type = file.type === 'image/jpeg' ? 'image/jpeg' : 'image/png';
  return { blob: await canvas.convertToBlob({ type, quality: 0.9 }), aspect, scaled: k < 1 };
}
