import { clsx } from "clsx";
import type { ReactNode } from "react";
import { useLocale } from "../i18n/locale.ts";
import { Button } from "./Button.tsx";

export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={clsx("animate-pulse rounded-lg bg-surface", className)} />;
}

export function EmptyState({ title, message, action }: { title: string; message: string; action?: ReactNode }) {
  return (
    <div className="mx-auto grid max-w-sm justify-items-center gap-2 py-20 text-center">
      <h2 className="font-semibold">{title}</h2>
      <p className="text-sm text-muted">{message}</p>
      {action && <div className="mt-3">{action}</div>}
    </div>
  );
}

export function ErrorState({ title, message, onRetry }: { title: string; message: string; onRetry?: () => unknown }) {
  const { t } = useLocale();
  return (
    <div role="alert">
      <EmptyState title={title} message={message} action={onRetry && <Button onClick={() => onRetry()}>{t.common.tryAgain}</Button>} />
    </div>
  );
}
