// Enforces the client's dependency rule (docs/architecture.md §2.3):
// render, ui, tools and audio never import each other; app wires everything together.
const LEAF_LAYERS = ['render', 'ui', 'tools', 'audio'];

const leafRules = LEAF_LAYERS.map((from) => ({
  name: `no-${from}-to-other-layers`,
  comment: `${from}/ must not import ${LEAF_LAYERS.filter((l) => l !== from).join(' or ')}/; wire them in app/.`,
  severity: 'error',
  from: { path: `^client/src/${from}/` },
  to: { path: `^client/src/(${LEAF_LAYERS.filter((l) => l !== from).join('|')})/` },
}));

/** @type {import('dependency-cruiser').IConfiguration} */
module.exports = {
  forbidden: [
    ...leafRules,
    {
      name: 'generated-only-via-bridge',
      comment: 'Only bridge/ (and the sim host in worker/) may import the generated sim-wasm bindings.',
      severity: 'error',
      from: { path: '^client/src/', pathNot: '^client/src/(bridge|worker|generated)/' },
      to: { path: '^client/src/generated/' },
    },
    {
      name: 'nothing-imports-app',
      comment: 'app/ is the composition root; only main.tsx imports it.',
      severity: 'error',
      from: { path: '^client/src/', pathNot: ['^client/src/main\\.tsx$', '^client/src/app/'] },
      to: { path: '^client/src/app/' },
    },
    {
      name: 'state-stays-passive',
      comment: 'The view-model store holds data only; it must not reach into render, ui, tools, audio or app.',
      severity: 'error',
      from: { path: '^client/src/state/' },
      to: { path: '^client/src/(render|ui|tools|audio|app)/' },
    },
    {
      name: 'bridge-is-low-level',
      comment: 'bridge/ is below render, ui, tools, audio, state and app.',
      severity: 'error',
      from: { path: '^client/src/bridge/' },
      to: { path: '^client/src/(render|ui|tools|audio|state|app)/' },
    },
    {
      name: 'content-is-low-level',
      comment: 'content/ (tables the UI and the battlefield share) imports nothing but bridge/.',
      severity: 'error',
      from: { path: '^client/src/content/' },
      to: { path: '^client/src/', pathNot: '^client/src/(content|bridge)/' },
    },
    {
      name: 'nothing-imports-editor',
      comment: 'The map editor (editor.html) is an author tool: the game never imports it.',
      severity: 'error',
      from: { path: '^client/src/', pathNot: '^client/src/editor/' },
      to: { path: '^client/src/editor/' },
    },
    {
      name: 'editor-uses-shared-parts-only',
      comment: 'The editor may use bridge/, the camera, render/ground and ui/kit (and the styles); nothing else of the game.',
      severity: 'error',
      from: { path: '^client/src/editor/' },
      to: {
        path: '^client/src/(app|state|tools|worker|render|ui|audio)/',
        pathNot: ['^client/src/render/(camera|cameraInput)\\.ts$', '^client/src/render/ground/', '^client/src/ui/(kit|styles)/'],
      },
    },
    ...['ui', 'tools', 'canvas'].map((from) => ({
      name: `no-editor-${from}-to-other-editor-layers`,
      comment: `editor/${from}/ must not import the other editor layers; editor/start.ts wires them.`,
      severity: 'error',
      from: { path: `^client/src/editor/${from}/` },
      to: { path: `^client/src/editor/(${['ui', 'tools', 'canvas'].filter((l) => l !== from).join('|')})/` },
    })),
    {
      name: 'editor-doc-stays-passive',
      comment: 'editor/doc holds the document, its pure edits and the store: it must not reach into the editor layers.',
      severity: 'error',
      from: { path: '^client/src/editor/doc/' },
      to: { path: '^client/src/editor/(ui|tools|canvas)/|^client/src/editor/[^/]+$' },
    },
    {
      name: 'no-circular',
      severity: 'error',
      from: {},
      to: { circular: true },
    },
  ],
  options: {
    doNotFollow: { path: 'node_modules' },
    tsPreCompilationDeps: true,
    tsConfig: { fileName: 'client/tsconfig.json' },
    exclude: { path: '\\.test\\.tsx?$' },
  },
};
