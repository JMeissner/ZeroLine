// The tool for each choice in the toolbar.
import type { ToolChoice } from '../doc/store';
import { MeasureTool } from './MeasureTool';
import { PathTool } from './PathTool';
import { PlaceTool } from './PlaceTool';
import { RectTool } from './RectTool';
import { SelectTool } from './SelectTool';
import { SplitTool } from './SplitTool';
import { SightTool } from './SightTool';
import { TemplateTool } from './TemplateTool';
import type { EditorTool } from './Tool';

export function makeTool(choice: ToolChoice): EditorTool {
  switch (choice.kind) {
    case 'select':
      return new SelectTool();
    case 'road':
    case 'area':
    case 'hill':
    case 'line':
    case 'approach':
      return new PathTool(choice);
    case 'building':
    case 'bridge':
      return new RectTool(choice);
    case 'point':
    case 'label':
      return new PlaceTool(choice);
    case 'split':
      return new SplitTool();
    case 'measure':
      return new MeasureTool();
    case 'template':
      return new TemplateTool(choice);
    case 'sight':
      return new SightTool(choice);
  }
}
