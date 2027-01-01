import { createContext, use, useCallback, useEffect, useState, type ReactNode } from "react";

const ToastContext = createContext<(message: string) => void>(() => undefined);

/** Shows a short confirmation at the bottom of the screen. */
export const useToast = () => use(ToastContext);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toast, setToast] = useState<{ message: string } | null>(null);
  const show = useCallback((message: string) => setToast({ message }), []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 3500);
    return () => clearTimeout(timer);
  }, [toast]);

  return (
    <ToastContext value={show}>
      {children}
      <div role="status" className="pointer-events-none fixed inset-x-4 bottom-28 z-[60] flex justify-center">
        {toast && (
          <p className="max-w-lg rounded-lg border border-border bg-surface px-4 py-2.5 text-sm"><span className="line-clamp-3 wrap-anywhere">{toast.message}</span></p>
        )}
      </div>
    </ToastContext>
  );
}
