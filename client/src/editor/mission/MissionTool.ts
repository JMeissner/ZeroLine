// The mission tools, in Missions mode (the map read-only): a click on a sector passes it to
// the other side (Territory), adds it to or takes it from the deployment area (Deploy) or
// the objective's keep (Keep); a click on a bridge makes it a demolish target or not
// (Bridges); Home puts a side's home, and Command post the player's, where it's clicked, or
// drags it.
import type { Point } from '../doc/doc';
import type { MissionToolChoice } from '../doc/store';
import { distance } from '../tools/geometry';
import { type EditorContext, type EditorTool, type Effect, reach, type Sketch } from '../tools/Tool';
import { cycleTerritory, holder, prepOf, setCommandPost, setHome, toggleDeploy, toggleDemolish, toggleKeep } from './edits';

let drags = 0;

export class MissionTool implements EditorTool {
  readonly choice = { kind: 'select' } as const;
  private drag: string | undefined;

  constructor(readonly mission: MissionToolChoice) {}

  get hint(): string {
    switch (this.mission.kind) {
      case 'territory':
        return 'Click a sector to pass it to the other side';
      case 'deploy':
        return 'Click a defender’s sector to let the player deploy there, or not';
      case 'keep':
        return 'Click a defender’s sector the objective must keep, or not';
      case 'demolish':
        return 'Click a bridge to blow it, or not (a Demolish objective)';
      case 'home':
        return `Click or drag the ${this.mission.side}’s home: where its shaken squads go`;
      case 'commandPost':
        return 'Click or drag the command post: recruited squads come from it, and losing it loses the mission';
    }
  }

  down(at: Point, context: EditorContext): Effect[] {
    const m = context.mission;
    if (!m) return [{ kind: 'status', text: 'Open a mission first' }];
    const doc = m.doc;
    const t = this.mission;
    if (t.kind === 'home') {
      const home = doc.home[t.side];
      this.drag = `home-${++drags}`;
      const label = `${t.side === 'defender' ? 'Defender' : 'Attacker'} home`;
      if (distance([home.x, home.y], at) <= reach(context)) return [];
      return [{ kind: 'missionEdit', doc: setHome(doc, t.side, { x: at[0], y: at[1] }), label, group: this.drag }];
    }
    if (t.kind === 'commandPost') {
      this.drag = `command-post-${++drags}`;
      const post = doc.commandPost?.at;
      if (post && distance([post.x, post.y], at) <= reach(context)) return [];
      return [{ kind: 'missionEdit', doc: setCommandPost(doc, { x: at[0], y: at[1] }), label: 'Command post', group: this.drag }];
    }
    if (t.kind === 'demolish') {
      if (doc.objective?.kind !== 'demolish') return [{ kind: 'status', text: 'Set the objective to Demolish first' }];
      const bridge = m.bridgeAt(at);
      if (!bridge) return [{ kind: 'status', text: 'Click a bridge' }];
      return [{ kind: 'missionEdit', doc: toggleDemolish(doc, bridge), label: `Demolish ${bridge}` }];
    }
    const sector = m.sectorAt(at);
    if (!sector) return [];
    switch (t.kind) {
      case 'territory':
        return [{ kind: 'missionEdit', doc: cycleTerritory(doc, sector), label: `${sector} to the ${holder(doc, sector) === 'defender' ? 'attacker' : 'defender'}` }];
      case 'deploy':
        if (!prepOf(doc)) return [{ kind: 'status', text: 'This mission has no prep' }];
        if (holder(doc, sector) !== 'defender') return [{ kind: 'status', text: `${sector} isn't the defender's` }];
        return [{ kind: 'missionEdit', doc: toggleDeploy(doc, sector), label: `Deploy in ${sector}` }];
      case 'keep':
        if (!doc.objective) return [{ kind: 'status', text: 'Pick an objective first' }];
        if (holder(doc, sector) !== 'defender') return [{ kind: 'status', text: `${sector} isn't the defender's` }];
        return [{ kind: 'missionEdit', doc: toggleKeep(doc, sector), label: `Keep ${sector}` }];
    }
  }

  move(at: Point, context: EditorContext): Effect[] {
    const m = context.mission;
    if (!this.drag || !m) return [];
    if (this.mission.kind === 'commandPost') {
      return [{ kind: 'missionEdit', doc: setCommandPost(m.doc, { x: at[0], y: at[1] }), label: 'Move command post', group: this.drag }];
    }
    if (this.mission.kind !== 'home') return [];
    return [{ kind: 'missionEdit', doc: setHome(m.doc, this.mission.side, { x: at[0], y: at[1] }), label: 'Move home', group: this.drag }];
  }

  up(): Effect[] {
    this.drag = undefined;
    return [];
  }

  key(): Effect[] {
    return [];
  }

  sketches(): Sketch[] {
    return [];
  }
}
