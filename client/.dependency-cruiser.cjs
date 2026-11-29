// Enforces the client's dependency rule (docs/architecture.md §2.3):
// render, ui and tools never import each other; app wires everything together.
const LEAF_LAYERS = ['render', 'ui', 'tools'];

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
      comment: 'The view-model store holds data only; it must not reach into render, ui, tools or app.',
      severity: 'error',
      from: { path: '^client/src/state/' },
      to: { path: '^client/src/(render|ui|tools|app)/' },
    },
    {
      name: 'bridge-is-low-level',
      comment: 'bridge/ is below render, ui, tools, state and app.',
      severity: 'error',
      from: { path: '^client/src/bridge/' },
      to: { path: '^client/src/(render|ui|tools|state|app)/' },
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
