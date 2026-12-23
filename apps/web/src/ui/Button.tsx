import { clsx } from "clsx";
import type { ComponentProps } from "react";
import { Link, type LinkProps } from "react-router";

type Variant = "primary" | "secondary" | "ghost";

const buttonClass = (variant: Variant, className?: string) =>
  clsx(
    "inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-lg px-3.5 text-sm font-medium whitespace-nowrap",
    "transition-colors disabled:cursor-not-allowed disabled:opacity-50 [&_svg]:size-4 [&_svg]:shrink-0",
    variant === "primary" && "bg-accent text-on-accent enabled:hover:bg-accent-hover [a]:hover:bg-accent-hover",
    variant === "secondary" && "border border-border bg-surface enabled:hover:bg-raised [a]:hover:bg-raised",
    variant === "ghost" && "text-muted enabled:hover:bg-raised enabled:hover:text-text [a]:hover:bg-raised [a]:hover:text-text",
    className,
  );

interface Look {
  variant?: Variant;
}

export function Button({ variant = "secondary", className, type = "button", ...props }: ComponentProps<"button"> & Look) {
  return <button type={type} className={buttonClass(variant, className)} {...props} />;
}

export function ButtonLink({ variant = "secondary", className, ...props }: LinkProps & Look) {
  return <Link className={buttonClass(variant, className)} {...props} />;
}

interface IconButtonProps extends ComponentProps<"button"> {
  label: string;
  /** For toggles. Shown in yellow while on. */
  active?: boolean;
}

export function IconButton({ label, active, className, ...props }: IconButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-pressed={active}
      className={clsx(
        "inline-flex size-9 shrink-0 items-center justify-center rounded-lg transition-colors [&_svg]:size-[18px]",
        "enabled:hover:bg-raised disabled:cursor-not-allowed disabled:opacity-40",
        active ? "text-accent" : "text-text",
        className,
      )}
      {...props}
    />
  );
}
