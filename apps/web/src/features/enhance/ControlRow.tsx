import type { EnhanceControl, RangeControl } from "@maggi-stream/core";
import { Info, RotateCcw } from "lucide-react";
import { useId, useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { IconButton } from "../../ui/Button.tsx";
import { Select } from "../../ui/Select.tsx";
import { Slider } from "../../ui/Slider.tsx";
import { Switch } from "../../ui/Switch.tsx";
import { formatValue, snap, type EnhanceValue } from "./controls.ts";

interface Props {
  control: EnhanceControl;
  value: EnhanceValue;
  /** Where a reset leads: the value of the selected preset. */
  resetValue: EnhanceValue;
  disabled: boolean;
  /** Why it is disabled, unless the group already says so. */
  reason: string | null;
  onChange(value: EnhanceValue): void;
}

export function ControlRow({ control, value, resetValue, disabled, reason, onChange }: Props) {
  const locale = useLocale();
  const { t, pictureText } = locale;
  const { label, description } = pictureText.control(control.key);
  const reset = () => onChange(resetValue);
  const [explained, setExplained] = useState(false);
  const helpId = useId();
  return (
    <div className="grid gap-1 py-2.5">
      <div className="flex min-h-7 items-center gap-2">
        <span className={disabled ? "text-sm text-muted" : "text-sm"}>{label}</span>
        <button
          type="button"
          aria-label={t.picture.about(label)}
          aria-expanded={explained}
          aria-controls={explained ? helpId : undefined}
          onClick={() => setExplained(!explained)}
          className="mr-auto grid size-7 shrink-0 place-items-center rounded-md text-muted hover:bg-raised hover:text-text aria-expanded:text-accent"
        >
          <Info aria-hidden className="size-3.5" />
        </button>
        {value !== resetValue && !disabled && (
          <IconButton label={t.picture.resetTo(label, formatValue(control, resetValue, locale))} onClick={reset} className="size-7! text-muted [&_svg]:size-3.5!">
            <RotateCcw />
          </IconButton>
        )}
        {control.type === "range" && (
          <NumberInput key={Number(value)} control={control} value={Number(value)} disabled={disabled} onChange={onChange} />
        )}
        {control.type === "toggle" && (
          <Switch label={label} checked={value === true} disabled={disabled} onChange={onChange} />
        )}
        {control.type === "select" && (
          <Select
            label={label}
            value={String(value)}
            options={control.options.map(({ value }) => ({ value, label: pictureText.option(control.key, value)?.label ?? value }))}
            disabled={disabled}
            onChange={(next) => onChange(next as EnhanceValue)}
          />
        )}
      </div>
      {control.type === "range" && (
        <Slider
          label={label}
          value={Number(value)}
          min={control.min}
          max={control.max}
          step={control.step}
          disabled={disabled}
          onChange={onChange}
          onDoubleClick={reset}
          className="w-full"
        />
      )}
      <p className="text-xs text-muted">{reason ?? pictureText.option(control.key, String(value))?.help ?? description}</p>
      {explained && <Explanation id={helpId} control={control} />}
    </div>
  );
}

function Explanation({ id, control }: { id: string; control: EnhanceControl }) {
  const { pictureText } = useLocale();
  return (
    <div id={id} className="mt-1 grid gap-2 rounded-lg bg-raised p-3 text-xs leading-relaxed">
      <p>{pictureText.control(control.key).help}</p>
      {control.type === "select" && (
        <dl className="grid gap-2">
          {control.options.map(({ value }) => {
            const option = pictureText.option(control.key, value);
            return (
              <div key={value}>
                <dt className="font-semibold">{option?.label}</dt>
                <dd className="text-muted">{option?.help}</dd>
              </div>
            );
          })}
        </dl>
      )}
    </div>
  );
}

interface NumberInputProps {
  control: RangeControl;
  value: number;
  disabled: boolean;
  onChange(value: number): void;
}

/** Keeps what is being typed and applies it on Enter or when leaving the field. */
function NumberInput({ control, value, disabled, onChange }: NumberInputProps) {
  const { t, format, pictureText } = useLocale();
  const [draft, setDraft] = useState(() => format.number(value));
  const unitId = useId();
  const commit = () => {
    const parsed = draft.trim() === "" ? Number.NaN : Number(draft.replace(",", "."));
    const next = Number.isFinite(parsed) ? snap(control, parsed) : value;
    setDraft(format.number(next));
    if (next !== value) onChange(next);
  };
  return (
    <span className="flex items-center gap-1 text-xs text-muted">
      <input
        type="text"
        inputMode="decimal"
        aria-label={t.picture.valueOf(pictureText.control(control.key).label)}
        aria-describedby={control.unit ? unitId : undefined}
        value={draft}
        disabled={disabled}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit();
        }}
        className="h-7 w-14 rounded-md border border-border bg-bg px-2 text-right text-sm text-text tabular-nums disabled:opacity-40"
      />
      {control.unit && <span id={unitId} className="w-4">{control.unit}</span>}
    </span>
  );
}
