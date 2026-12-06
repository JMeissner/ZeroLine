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

/** Settings, from the title or the pause menu: volume (kept for when sound comes), key
 * hints, render quality, the frame meter. Every change is written through at once. */
export function SettingsPanel({ onChange, onBack }: SettingsPanelProps) {
  const settings = useViewModel((vm) => vm.settings);
  return (
    <div className="scrim">
      <section className="panel modal settings" aria-label="Settings" data-testid="settings">
        <h2>Settings</h2>
        <label className="setting">
          <span className="setting-label">Volume</span>
          <input
            type="range"
            min={0}
            max={100}
            step={5}
            value={settings.volume}
            aria-label="Volume"
            onChange={(e) => onChange({ ...settings, volume: Number(e.target.value) })}
          />
          <span className="setting-value tabular">{settings.volume}</span>
        </label>
        <p className="muted setting-note">Sound comes in a later build.</p>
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
