import { clsx } from "clsx";
import type { ComponentProps } from "react";

export const fieldClass =
  "h-10 w-full rounded-lg border border-border bg-bg px-3 text-sm placeholder:text-muted focus-visible:outline-offset-0";

export function TextField({ label, className, ...props }: ComponentProps<"input"> & { label: string }) {
  return (
    <label className={clsx("grid gap-1.5 text-sm font-medium", className)}>
      {label}
      <input className={clsx(fieldClass, "font-normal")} {...props} />
    </label>
  );
}
