// The tutorial on River town, put together (plan M12): its script checked against the map,
// the content and the missions, and a `TutorialWire` hooked to the flow, the sim, the store,
// the camera and the tools, measuring UI anchors in the DOM.
import { decodeSectors } from '../../bridge/mapGrid';
import type { ClockSpeed, MapDef, MissionSetup, Vec2 } from '../../bridge/protocol';
import { type MissionId, type ScreenRect, useViewModel } from '../../state/store';
import type { TutorialAnchor } from '../../state/tutorial';
import { parseTutorial, type ScriptContext } from './script';
import { sectorBoxes } from './targets';
import { TutorialWire } from './wire';

export type TutorialParts = {
  /** `content/tutorial.json`. */
  json: unknown;
  content: ScriptContext['content'];
  missions: Readonly<Record<MissionId, MissionSetup>>;
  map: MapDef;
  renderer: { lookAt(point: Vec2): void };
  battlefield: HTMLElement;
  flow: { hold(held: boolean): void };
  sim: { setSpeed(speed: ClockSpeed): void };
  tools: { putAway(): void };
  fastWatch: boolean;
  onFinished: () => void;
};

export function connectTutorial(parts: TutorialParts): TutorialWire {
  const { map, missions } = parts;
  const script = parseTutorial(parts.json, { content: parts.content, map, missions });
  const view = useViewModel.getState();
  view.setTutorialNext({ mission: script.next, name: missions[script.next]?.briefing?.name ?? script.next });
  const sectors = decodeSectors(map);
  return new TutorialWire({
    script,
    ground: { map, sectors, boxes: sectorBoxes(sectors, map.sectors.length) },
    options: { fastWatch: parts.fastWatch },
    flow: parts.flow,
    sim: parts.sim,
    view,
    camera: parts.renderer,
    tools: parts.tools,
    look: () => ({ camera: useViewModel.getState().camera, viewport: rectOf(parts.battlefield) }),
    measure: (anchor: TutorialAnchor) => {
      const element = document.querySelector(`[data-tutorial="${CSS.escape(anchor)}"]`);
      const rect = element && rectOf(element);
      return rect && rect.width > 0 && rect.height > 0 ? rect : undefined;
    },
    later: (f) => requestAnimationFrame(() => f()),
    onFinished: parts.onFinished,
  });
}

function rectOf(element: Element): ScreenRect {
  const r = element.getBoundingClientRect();
  return { x: r.left, y: r.top, width: r.width, height: r.height };
}
