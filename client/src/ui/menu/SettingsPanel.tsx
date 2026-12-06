import { KEYS } from '../../state/keys';
import { type Settings, useViewModel } from '../../state/store';
import { Button } from '../kit/Button';

export type SettingsPanelProps = {
  onChange: (settings: Settings) => void;
  onBack: () => void;
};

function Choice<T extends string>({ label, value, options, onPick }: { label: string; value: T; options: { value: T; label: string }[]; onPick: (value: T) => void }) {
  return (
    <div className="setting">
      <span className="setting-label">{label}</span>
      <span className="segmented" role="group" aria-label={label}>
        {options.map((o) => (
          <button key={o.value} type="button" aria-pressed={o.value === value} onClick={() => onPick(o.value)}>
            {o.label}
          </button>
        ))}
      </span>
    </div>
  );
}

function Volume({ label, value, onPick }: { label: string; value: number; onPick: (value: number) => void }) {
  return (
    <label className="setting">
      <span className="setting-label">{label}</span>
      <input type="range" min={0} max={100} step={5} value={value} aria-label={label} onChange={(e) => onPick(Number(e.target.value))} />
      <span className="setting-value tabular">{value}</span>
    </label>
  );
}

/** Settings, from the title or the pause menu: the volumes and mute, key hints, render
 * quality, the frame meter. Every change is written through at once. */
export function SettingsPanel({ onChange, onBack }: SettingsPanelProps) {
  const settings = useViewModel((vm) => vm.settings);
  return (
    <div className="scrim">
      <section className="panel modal settings" aria-label="Settings" data-testid="settings">
        <h2>Settings</h2>
        <Volume label="Master" value={settings.volume} onPick={(volume) => onChange({ ...settings, volume })} />
        <Volume label="Effects" value={settings.effects} onPick={(effects) => onChange({ ...settings, effects })} />
        <Volume label="Music" value={settings.music} onPick={(music) => onChange({ ...settings, music })} />
        <Choice
          label="Sound"
          value={settings.sound}
          options={[
            { value: 'on', label: 'On' },
            { value: 'off', label: 'Off' },
          ]}
          onPick={(sound) => onChange({ ...settings, sound })}
        />
        <Choice
          label="Key hints"
          value={settings.keyHints}
          options={[
            { value: 'show', label: 'Show' },
            { value: 'hide', label: 'Hide' },
          ]}
          onPick={(keyHints) => onChange({ ...settings, keyHints })}
        />
        <Choice
          label="Quality"
          value={settings.quality}
          options={[
            { value: 'high', label: 'High' },
            { value: 'low', label: 'Low' },
          ]}
          onPick={(quality) => onChange({ ...settings, quality })}
        />
        <Choice
          label="Frame meter"
          value={settings.frameMeter}
          options={[
            { value: 'show', label: 'Show' },
            { value: 'hide', label: 'Hide' },
          ]}
          onPick={(frameMeter) => onChange({ ...settings, frameMeter })}
        />
        <div className="modal-actions">
          <Button variant="primary" keyHint={KEYS.back} onClick={onBack}>
            Back
          </Button>
        </div>
      </section>
    </div>
  );
}
