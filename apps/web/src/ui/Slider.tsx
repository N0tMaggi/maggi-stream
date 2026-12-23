import { clsx } from "clsx";
import type { ComponentProps, CSSProperties } from "react";

interface Props extends Omit<ComponentProps<"input">, "onChange" | "value"> {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange(value: number): void;
}

export function Slider({ label, value, min, max, step, onChange, className, ...props }: Props) {
  const fill = max > min ? ((value - min) / (max - min)) * 100 : 0;
  return (
    <input
      type="range"
      aria-label={label}
      value={value}
      min={min}
      max={max}
      step={step}
      onChange={(event) => onChange(event.target.valueAsNumber)}
      style={{ "--fill": `${fill}%` } as CSSProperties}
      className={clsx("slider", className)}
      {...props}
    />
  );
}
