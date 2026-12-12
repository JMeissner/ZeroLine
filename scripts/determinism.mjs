// Native vs. WASM determinism check: run the same replays (seed + content + map + mission +
// command log) in both, and compare state_hash at tick 0 (which covers the content, the map
// and the mission) and after every tick. Two runs:
// - river-crossing: the log sends a squad into the Town hall, moves one, sends one on an
//   assault and blows two bridges, so commands cross the WASM boundary and flow fields are
//   rebuilt; the two armies fight (fog, aim, hit rolls, deaths, blasts, cover, seats,
//   morale, routs and cascades).
// - river-town: the mission in prep with its shipped defense (deploys, zones, structures,
//   the budget), then the assault under the enemy commander (Steamroller: its own rng, its
//   picture, staging zones, pushes, its artillery; its commands cross no boundary but are
//   applied like the player's), mines going off and sectors changing hands, command points
//   accruing on both sides.
// - river-town with the abilities log: the same defense, then the player's barrage (scatter
//   draws), drone (a reveal in the fog) and air strike in the assault.
// - river-town-bridges: Delay/demolish with its defense log, engineers wiring all three
//   bridges, and blows at fixed ticks (rejected while a bridge isn't wired yet); the battle
//   is decided (won or lost) and the world stops, so the record and the frozen phase are
//   compared too.
// - river-breach: no command log; North crossing falls and waves arrive at its rally point
//   (territory, momentum, forward spawns).
// - river-helicopters: a gunship's fire, a squad lifted and ordered on while it's in the air,
//   one that leaves before its pickup, and paratroopers (cargo, sticks, squads spawned).
// - river-town-air: the commander's air war (what it knows of the AA, the risk of its flights,
//   its strikes, its escort) against a defense with AA teams, a Flak tank and a radar.
// Also reports the WASM step time, which includes passing the tick's events (shots) to JS.
// Run `npm run build:wasm` first.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SEED = 42n;
const CONTENT = 'content';
const MAP = 'content/maps/river-town.json';
const RUNS = [
  {
    mission: 'content/debug/river-crossing.json',
    commands: 'content/debug/river-crossing.commands.json',
    ticks: 2000,
    budget: true,
  },
  {
    mission: 'content/missions/river-town.json',
    commands: 'content/missions/river-town.defense.json',
    ticks: 6000,
    budget: false,
  },
  {
    mission: 'content/missions/river-town.json',
    commands: 'content/missions/river-town.abilities.json',
    ticks: 6000,
    budget: false,
  },
  {
    mission: 'content/missions/river-town-bridges.json',
    commands: 'content/missions/river-town-bridges.blows.json',
    ticks: 6000,
    budget: false,
    // A blow before the bridge is wired, or after the battle is over, is rejected: expected.
    rejections: true,
  },
  {
    mission: 'content/debug/river-breach.json',
    ticks: 3000,
    budget: false,
  },
  {
    mission: 'content/debug/river-helicopters.json',
    commands: 'content/debug/river-helicopters.commands.json',
    ticks: 1800,
    budget: false,
  },
  {
    mission: 'content/debug/river-town-air.json',
    commands: 'content/debug/river-town-air.commands.json',
    ticks: 6000,
    budget: false,
  },
];
const BUDGET_MS = 12; // per tick in WASM at 3,000 agents (architecture §7)

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const wasmDir = join(root, 'client', 'src', 'generated', 'sim-wasm');

function fail(message) {
  console.error(`test:determinism: ${message}`);
  process.exit(1);
}

function hex(hash) {
  return BigInt.asUintN(64, hash).toString(16).padStart(16, '0');
}

function nativeHashes(run) {
  const args = ['run', '--quiet', '-p', 'harness', '--release', '--', 'hash'];
  args.push('--content', CONTENT, '--map', MAP, '--mission', run.mission);
  if (run.commands) args.push('--commands', run.commands);
  args.push('--seed', String(SEED), '--ticks', String(run.ticks));
  const result = spawnSync('cargo', args, {
    cwd: root,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) fail(`could not run cargo: ${result.error.message}`);
  if (result.status !== 0) fail(`harness exited with code ${result.status}`);
  return result.stdout.trim().split(/\r?\n/);
}

const read = (path) => JSON.parse(readFileSync(join(root, path), 'utf8'));

function content() {
  return {
    units: read(`${CONTENT}/units.json`),
    weapons: read(`${CONTENT}/weapons.json`),
    movement: read(`${CONTENT}/movement.json`),
    combat: read(`${CONTENT}/combat.json`),
    behavior: read(`${CONTENT}/behavior.json`),
    structures: read(`${CONTENT}/structures.json`),
    orders: read(`${CONTENT}/orders.json`),
    territory: read(`${CONTENT}/territory.json`),
    doctrines: read(`${CONTENT}/doctrines.json`),
    abilities: read(`${CONTENT}/abilities.json`),
    air: read(`${CONTENT}/air.json`),
  };
}

function wasmRun(wasm, run) {
  const log = run.commands ? read(run.commands) : [];
  const sim = new wasm.SimHandle(content(), read(MAP), read(run.mission), SEED);
  const hashes = [hex(sim.stateHash())];
  const stepMs = [];
  let mostShots = 0;
  const startAgents = sim.status().agentCount;
  for (let tick = 0; tick < run.ticks; tick++) {
    const commands = log.filter((entry) => entry.tick === tick).map((entry) => entry.command);
    const start = performance.now();
    const output = sim.step(commands, { kind: 'all' });
    stepMs.push(performance.now() - start);
    let shots = 0;
    for (const event of output.events) {
      if (event.kind === 'commandRejected' && !run.rejections) fail(`${run.mission}, tick ${tick}: command rejected: ${event.reason}`);
      if (event.kind === 'commanderRejected') fail(`${run.mission}, tick ${tick}: commander's command rejected: ${event.reason}`);
      if (event.kind === 'shot') shots++;
    }
    mostShots = Math.max(mostShots, shots);
    hashes.push(hex(sim.stateHash()));
  }
  const agents = sim.status().agentCount;
  sim.free();
  return { hashes, stepMs, agents, startAgents, mostShots };
}

const wasm = await import(pathToFileURL(join(wasmDir, 'sim_wasm.js')).href);
wasm.initSync({ module: readFileSync(join(wasmDir, 'sim_wasm_bg.wasm')) });

for (const run of RUNS) {
  const native = nativeHashes(run);
  const { hashes, stepMs, agents, startAgents, mostShots } = wasmRun(wasm, run);
  const total = run.ticks + 1;
  if (native.length !== total) fail(`${run.mission}: native run produced ${native.length} hashes, expected ${total}`);
  if (native[0] !== hashes[0]) {
    fail(`${run.mission}: diverged at tick 0 (map or mission loads differently): native ${native[0]}, wasm ${hashes[0]}`);
  }
  const firstDiff = native.findIndex((hash, i) => hash !== hashes[i]);
  if (firstDiff !== -1) {
    fail(`${run.mission}: diverged at tick ${firstDiff}: native ${native[firstDiff]}, wasm ${hashes[firstDiff]}`);
  }

  const mean = stepMs.reduce((a, b) => a + b, 0) / stepMs.length;
  const worst = Math.max(...stepMs);
  const worstTick = stepMs.indexOf(worst);
  const commandTicks = run.commands ? [...new Set(read(run.commands).map((e) => e.tick))] : [];
  const atCommands = commandTicks.map((t) => `tick ${t}: ${stepMs[t]?.toFixed(2)} ms`).join(', ');
  console.log(`test:determinism: ${total}/${total} hashes match (${run.mission} on ${MAP}, ${run.commands ?? 'no commands'}, tick 0–${run.ticks}, seed ${SEED}, ${startAgents} → ${agents} agents, up to ${mostShots} shots a tick)`);
  console.log(`test:determinism: WASM step ${mean.toFixed(2)} ms mean, ${worst.toFixed(2)} ms worst (tick ${worstTick})`);
  if (atCommands) console.log(`test:determinism: WASM steps with commands: ${atCommands}`);
  if (run.budget && mean > BUDGET_MS) {
    console.warn(`test:determinism: warning: mean step time is over the ${BUDGET_MS} ms budget`);
  }
}
