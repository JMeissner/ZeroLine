import { landedText, liftMissedText, spottedText } from './airText';
import { decodeSectors } from '../bridge/mapGrid';
import type { Catalog, Defense, MapDef, MissionResult, PresentationEvent, SquadRef, TickEvents } from '../bridge/protocol';
import type { SimClient, SimEvent, Unsubscribe } from '../bridge/SimClient';
import { type IntelView, NO_SUPPLIES, Side, type Snapshot, type SuppliesView, type Viewer } from '../bridge/snapshot';
import {
  type AbilityItem,
  NO_BATTLE,
  NO_SQUADS,
  type PaletteItem,
  type RadioLine,
  type RecruitItem,
  type SectorState,
  type SimView,
  type ViewModel,
} from '../state/store';
import {
  abilityItems,
  BattleTally,
  countSquads,
  MissionTracker,
  sectorStates,
  sideIndex,
} from './battleViews';
import { briefingView } from './briefingText';
import { debriefView } from './debriefText';
import { intelText } from './intelText';
import { MomentumHistory } from './momentumHistory';
import { ObjectiveTracker } from './objectiveTracker';
import { recruitItems } from './recruitViews';
import { strikeText } from './strikeText';
import { newsText } from './territoryText';

/** How many events the panel lists. */
export const EVENT_LOG_LENGTH = 8;
/** How long a refused order's reason stays up, ms. */
export const NOTICE_MS = 4000;

/** Where the map, snapshots and events go to be drawn (the renderer, or a fake in tests). */
export type Battlefield = {
  showMap(map: MapDef, catalog: Catalog): void;
  setSnapshot(snapshot: Snapshot, tickMs: number): void;
  /** The events of the steps behind a snapshot at `tick` (tracers, blasts, deaths). */
  addEvents(events: readonly TickEvents[], tick: number, tickMs: number): void;
};

/** The store setters this wiring uses. */
export type SimSink = Pick<
  ViewModel,
  | 'setSim'
  | 'setSquads'
  | 'setBattle'
  | 'setEvents'
  | 'setMission'
  | 'setSectors'
  | 'setNotice'
  | 'setIntel'
  | 'setRadio'
  | 'setSupplies'
  | 'setRecruits'
  | 'setRecruitPanel'
  | 'setAbilities'
  | 'setBriefing'
  | 'setObjective'
  | 'setDebrief'
>;

/** What the flow and the tutorial hear from the battle (`app/flow.ts`, `app/tutorial/`). */
export type BattleHooks = {
  /** The sim built a battle (the first, or a restart); its snapshots follow. */
  onReady?: () => void;
  /** The defense standing when the assault started. */
  onDefense?: (defense: Defense) => void;
  /** The battle was decided (once, after the debrief view is in the store). */
  onResolved?: (result: MissionResult) => void;
};

/** Called with every snapshot and the events of the steps behind it, once the catalog is
 * known (the tools and the tutorial use it). */
export type SnapshotListener = (snapshot: Snapshot, catalog: Catalog, events: readonly TickEvents[]) => void;

/** What one battle keeps besides the store; a new battle starts it fresh. */
class BattleRecord {
  log: string[] = [];
  tally = new BattleTally();
  /** The unit of every squad seen so far, by ref, to name the destroyed ones. */
  units = new Map<string, number>();
  mission = new MissionTracker();
  objective: ObjectiveTracker | undefined;
  /** Each sector's holder in the first snapshot: the mission's starting ground. */
  starting: Side[] | undefined;
  radio: RadioLine[] = [];
  intel: IntelView | undefined;
  supplies: SuppliesView = NO_SUPPLIES;
  /** The mission's units as the palette has them: what can be recruited. */
  forSale: PaletteItem[] = [];
  recruits: RecruitItem[] = [];
  abilities: AbilityItem[] = [];
  sectors: SectorState[] = [];
  momentum = new MomentumHistory();
  /** The player's squads seen, and the ones that broke or were destroyed. */
  bought = new Set<string>();
  lost = new Set<string>();
}

/**
 * Feeds simulation events into the battlefield and the view-model store. The map is drawn
 * on `ready`, once the sim has accepted it, so a rejected map is never drawn. The phase and
 * the budget come from the snapshots (the sim is the only source of truth); a refused
 * order's reason is shown for `NOTICE_MS`. The radio carries every line of the battle,
 * newest first: the enemy commander's reports and strikes (`Enemy artillery on Old town`),
 * and news of the front (a sector changing hands, a wave arriving, a bridge wired). Its plan
 * goes to the intel; a command of its the sim rejected is a bug in its doctrine, logged in
 * dev. The worker's clock (running or paused) comes with every message.
 */
export function connectSim(
  client: SimClient,
  map: MapDef,
  view: SimSink,
  battlefield: Battlefield,
  onSnapshot?: SnapshotListener,
  hooks: BattleHooks = {},
): Unsubscribe {
  const mapName = map.name;
  const sectors = decodeSectors(map);
  let catalog: Catalog | undefined;
  let record = new BattleRecord();
  let sim: SimView = { kind: 'loading' };
  const setSim = (next: SimView) => {
    sim = next;
    view.setSim(next);
  };
  let notices = 0;
  const notice = (reason: string) => {
    const mine = ++notices;
    view.setNotice(reason);
    setTimeout(() => {
      if (notices === mine) view.setNotice(undefined);
    }, NOTICE_MS);
  };
  let lines = 0;
  /** A new battle (the first, or a restart): nothing of the last one stays. */
  const fresh = (next: Catalog) => {
    record = new BattleRecord();
    record.mission.setCatalog(next, map.cellSize);
    record.objective = next.mission.objective && new ObjectiveTracker(next, map);
    view.setEvents([]);
    view.setBattle(NO_BATTLE);
    view.setSquads(NO_SQUADS);
    view.setRadio([]);
    view.setSectors([]);
    view.setNotice(undefined);
    view.setSupplies(NO_SUPPLIES);
    view.setRecruits([]);
    view.setRecruitPanel('hidden');
    view.setAbilities([]);
    view.setObjective(undefined);
    view.setBriefing(briefingView(next, map));
  };
  const onSnapshotEvent = (event: Extract<SimEvent, { kind: 'snapshot' }>) => {
    const { snapshot } = event;
    const r = record;
    const all = event.events.flatMap((t) => t.events);
    const player = catalog?.mission.player ?? 'defender';
    const playerSide = player === 'attacker' ? Side.Attacker : Side.Defender;
    battlefield.setSnapshot(snapshot, event.tickMs);
    battlefield.addEvents(event.events, snapshot.tick, event.tickMs);
    setSim({ kind: 'running', mapName, tick: snapshot.tick, agentCount: event.agents, clock: event.clock, stepMs: event.stepMs });
    view.setSquads(countSquads(snapshot.squads));
    const battle = r.tally.add(snapshot, event.events);
    view.setBattle(battle);
    const next = r.mission.add(snapshot, event.events);
    if (next) {
      r.forSale = next.units;
      view.setMission(next);
    }
    if (snapshot.phase === 'assault') r.momentum.add(r.mission.secondsAt(snapshot.tick), snapshot.momentum);
    const refused = all.filter((e) => e.kind === 'commandRejected').at(-1);
    if (refused?.kind === 'commandRejected') notice(refused.reason);
    for (const squad of snapshot.squads) {
      r.units.set(refKey(squad.ref), squad.unit);
      if (squad.side === playerSide) r.bought.add(refKey(squad.ref));
    }
    const name = (squad: SquadRef) => {
      const unit = r.units.get(refKey(squad));
      return (unit !== undefined && catalog?.units[unit]?.name) || 'Squad';
    };
    r.starting ??= snapshot.sectors.map((s) => s.holder);
    const ground = r.starting;
    const logged = all.flatMap((e) => eventText(e, map, name, snapshot.viewer) ?? newsText(e, map, snapshot.viewer, ground) ?? []);
    if (logged.length > 0) {
      r.log = [...r.log, ...logged].slice(-EVENT_LOG_LENGTH);
      view.setEvents(r.log);
    }
    if (JSON.stringify(r.intel) !== JSON.stringify(snapshot.intel)) {
      r.intel = snapshot.intel;
      view.setIntel(snapshot.intel);
    }
    const strip = sectorStates(snapshot, map);
    if (JSON.stringify(strip) !== JSON.stringify(r.sectors)) {
      r.sectors = strip;
      view.setSectors(strip);
    }
    if (catalog) {
      if (JSON.stringify(snapshot.supplies) !== JSON.stringify(r.supplies)) {
        r.supplies = snapshot.supplies;
        view.setSupplies(snapshot.supplies);
      }
      const recruits = snapshot.phase === 'assault' ? recruitItems(r.forSale, snapshot, catalog) : [];
      if (JSON.stringify(recruits) !== JSON.stringify(r.recruits)) {
        r.recruits = recruits;
        view.setRecruits(recruits);
      }
      const items = abilityItems(snapshot, catalog);
      if (JSON.stringify(items) !== JSON.stringify(r.abilities)) {
        r.abilities = items;
        view.setAbilities(items);
      }
    }
    const heard: RadioLine[] = [];
    for (const { tick, events } of event.events) {
      const at = r.mission.secondsAt(tick);
      for (const e of events) {
        const news = newsText(e, map, snapshot.viewer, ground);
        if (news) heard.push({ id: ++lines, at, text: news, kind: 'news' });
        else if (e.kind === 'strikeCalled' && e.side !== player && catalog) {
          heard.push({ id: ++lines, at, text: strikeText(e.ability, e.at, catalog, map, sectors), kind: 'enemy' });
        } else if (e.kind === 'aircraftSpotted' && e.by === player && catalog) {
          heard.push({ id: ++lines, at, text: spottedText(e.aircraft, e.at, e.heading, { width: map.width * map.cellSize, height: map.height * map.cellSize }, catalog), kind: 'enemy' });
        } else if (e.kind === 'squadLanded' && e.side === player && catalog) {
          heard.push({ id: ++lines, at, text: landedText(e.unit, e.at, catalog, map, sectors), kind: 'news' });
        } else if (e.kind === 'liftMissed' && e.side === player) {
          heard.push({ id: ++lines, at, text: liftMissedText(e.at, map, sectors), kind: 'news' });
        } else if (e.kind === 'intel') {
          heard.push({ id: ++lines, at, text: intelText(e.report, map, tick), kind: 'enemy' });
        } else if (e.kind === 'wired' && e.side === player) {
          const bridge = map.destructibles[e.bridge]?.name ?? `Bridge ${e.bridge}`;
          heard.push({ id: ++lines, at, text: `${bridge} wired`, kind: 'news' });
        } else if ((e.kind === 'squadBroke' || e.kind === 'squadDestroyed') && e.side === player) {
          r.lost.add(refKey(e.squad));
        } else if (e.kind === 'commanderRejected' && import.meta.env.DEV) {
          console.warn(`The enemy commander's command was rejected: ${e.reason}`, e.command);
        }
      }
    }
    if (heard.length > 0) {
      r.radio = [...heard.reverse(), ...r.radio];
      view.setRadio(r.radio);
    }
    const panel = r.objective?.add(snapshot);
    if (panel) view.setObjective(panel);
    if (catalog) onSnapshot?.(snapshot, catalog, event.events);
    for (const e of all) {
      if (e.kind === 'defense') hooks.onDefense?.(e.defense);
      if (e.kind === 'missionResolved') {
        const facts = {
          momentum: r.momentum.values(),
          bought: r.bought.size,
          lost: r.lost.size,
          enemyDead: battle.killed[1 - sideIndex(player)] ?? 0,
        };
        view.setDebrief(debriefView(e.result, map, catalog, facts));
        hooks.onResolved?.(e.result);
      }
    }
  };
  return client.onMessage((event: SimEvent) => {
    switch (event.kind) {
      case 'ready':
        catalog = event.catalog;
        fresh(event.catalog);
        battlefield.showMap(map, event.catalog);
        hooks.onReady?.();
        setSim({ kind: 'running', mapName, tick: event.status.tick, agentCount: event.status.agentCount, clock: event.clock, stepMs: 0 });
        break;
      case 'snapshot':
        onSnapshotEvent(event);
        break;
      case 'clock':
        if (sim.kind === 'running') setSim({ ...sim, clock: event.clock });
        break;
      case 'error':
        setSim({ kind: 'failed', message: event.message });
        break;
    }
  });
}

function refKey(ref: SquadRef): string {
  return `${ref.index}:${ref.version}`;
}

/** One line for the panel's event log, or none for the frequent combat events. Squads
 * breaking, rallying and taking buildings are logged for the viewer's own side only (the
 * enemy's routing shows on the map). */
export function eventText(
  event: PresentationEvent,
  map: MapDef,
  squadName: (squad: SquadRef) => string,
  viewer: Viewer = 'all',
): string | undefined {
  const own = (side: 'defender' | 'attacker') => viewer === 'all' || viewer === sideIndex(side);
  switch (event.kind) {
    case 'squadBroke':
      return own(event.side) ? `${squadName(event.squad)} broke` : undefined;
    case 'squadRallied':
      return own(event.side) ? `${squadName(event.squad)} rallied` : undefined;
    case 'garrisoned': {
      const building = map.destructibles[event.building]?.name ?? `building ${event.building}`;
      return own(event.side) ? `${squadName(event.squad)} took the ${building}` : undefined;
    }
    case 'demolished':
      return `${map.destructibles[event.target]?.name ?? `Destructible ${event.target}`} destroyed`;
    case 'commandRejected':
      return `Rejected: ${event.reason}`;
    case 'squadDestroyed':
      return `${squadName(event.squad)} destroyed`;
    case 'assaultStarted':
      return 'The assault has started';
    case 'squadWithdrawn':
    case 'shot':
    case 'killed':
    case 'explosion':
    case 'channel':
    case 'sectorTaken': // news of the front (`newsText`)
    case 'waveArrived':
    case 'intel': // on the radio
    case 'strikeCalled': // the enemy's on the radio; all of them on the map
    case 'commanderRejected': // a bug in the doctrine, logged in dev
    case 'wired': // on the radio
    case 'aircraftSpotted': // on the radio
    case 'squadLanded': // on the radio
    case 'liftMissed': // on the radio
    case 'jumped': // on the map
    case 'squadRecruited': // on the map
    case 'defense':
    case 'missionResolved': // the debrief
      return undefined;
  }
}
