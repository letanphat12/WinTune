import type { ReactElement, ReactNode } from "react";
import { Loader2, Inbox, AlertOctagon, RotateCw, Lightbulb } from "lucide-react";

export function LoadingState({
  message,
  onCancel,
}: {
  message: string;
  onCancel?: () => void;
}): ReactElement {
  return (
    <div
      data-testid="state-loading"
      role="status"
      aria-live="polite"
      className="flex flex-col items-center justify-center gap-3 rounded-xl border border-subtle bg-card px-6 py-12 text-center"
    >
      <Loader2 className="h-8 w-8 animate-spin text-sky-500" aria-hidden="true" />
      <p className="text-sm text-secondary">{message}</p>
      {onCancel && (
        <button
          type="button"
          data-testid="state-loading-cancel"
          onClick={onCancel}
          className="mt-1 rounded-lg border border-subtle px-3 py-1.5 text-xs font-medium text-primary transition hover:bg-app"
        >
          Hủy tác vụ
        </button>
      )}
    </div>
  );
}

export function EmptyState({
  title,
  description,
  action,
}: {
  title: string;
  description: string;
  action?: ReactNode;
}): ReactElement {
  return (
    <div
      data-testid="state-empty"
      className="flex flex-col items-center justify-center gap-2 rounded-xl border border-subtle bg-card px-6 py-12 text-center"
    >
      <div className="mb-1 flex h-12 w-12 items-center justify-center rounded-full bg-app text-secondary">
        <Inbox className="h-6 w-6" aria-hidden="true" />
      </div>
      <h3 className="text-sm font-semibold text-primary">{title}</h3>
      <p className="max-w-md text-sm text-secondary">{description}</p>
      {action && <div className="mt-3">{action}</div>}
    </div>
  );
}

export function ErrorState({
  title,
  message,
  hint,
  onRetry,
}: {
  title: string;
  message: string;
  hint?: string;
  onRetry?: () => void;
}): ReactElement {
  return (
    <div
      data-testid="state-error"
      role="alert"
      className="flex flex-col items-center justify-center gap-2 rounded-xl border border-rose-500/30 bg-card px-6 py-12 text-center"
    >
      <div className="mb-1 flex h-12 w-12 items-center justify-center rounded-full bg-rose-500/15 text-rose-500">
        <AlertOctagon className="h-6 w-6" aria-hidden="true" />
      </div>
      <h3 className="text-sm font-semibold text-primary">{title}</h3>
      <p className="max-w-md break-words text-sm text-secondary">{message}</p>
      {hint && (
        <p className="mt-1 flex max-w-md items-start gap-1.5 rounded-lg bg-amber-500/10 px-3 py-2 text-left text-xs text-amber-700 dark:text-amber-300">
          <Lightbulb className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden="true" />
          <span>{hint}</span>
        </p>
      )}
      {onRetry && (
        <button
          type="button"
          data-testid="state-error-retry"
          onClick={onRetry}
          className="mt-3 inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white transition hover:bg-sky-700"
        >
          <RotateCw className="h-4 w-4" aria-hidden="true" />
          Thử lại
        </button>
      )}
    </div>
  );
}
