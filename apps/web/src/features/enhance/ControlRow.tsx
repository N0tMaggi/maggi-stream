import type { EnhanceControl, RangeControl } from "@maggi-stream/core";
import { RotateCcw } from "lucide-react";
import { useId, useState } from "react";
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
  const reset = () => onChange(resetValue);
  return (
    <div className="grid gap-1 py-2.5">
      <div className="flex min-h-7 items-center gap-2">
        <span className={disabled ? "flex-1 text-sm text-muted" : "flex-1 text-sm"}>{control.label}</span>
        {value !== resetValue && !disabled && (
          <IconButton label={`Reset ${control.label} to ${formatValue(control, resetValue)}`} onClick={reset} className="size-7! text-muted [&_svg]:size-3.5!">
            <RotateCcw />
          </IconButton>
        )}
        {control.type === "range" && (
          <NumberInput key={Number(value)} control={control} value={Number(value)} disabled={disabled} onChange={onChange} />
        )}
        {control.type === "toggle" && (
          <Switch label={control.label} checked={value === true} disabled={disabled} onChange={onChange} />
        )}
        {control.type === "select" && (
          <Select
            label={control.label}
            value={String(value)}
            options={control.options}
            disabled={disabled}
            onChange={(next) => onChange(next as EnhanceValue)}
          />
        )}
      </div>
      {control.type === "range" && (
        <Slider
          label={control.label}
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
      <p className="text-xs text-muted">{reason ?? control.description}</p>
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
  const [draft, setDraft] = useState(String(value));
  const unitId = useId();
  const commit = () => {
    const parsed = draft.trim() === "" ? Number.NaN : Number(draft.replace(",", "."));
    const next = Number.isFinite(parsed) ? snap(control, parsed) : value;
    setDraft(String(next));
    if (next !== value) onChange(next);
  };
  return (
    <span className="flex items-center gap-1 text-xs text-muted">
      <input
        type="text"
        inputMode="decimal"
        aria-label={`${control.label} value`}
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
