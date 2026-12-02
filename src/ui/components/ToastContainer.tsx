import type { ReactElement } from "react";
import { CheckCircle2, XCircle, AlertTriangle, Info, X, type LucideIcon } from "lucide-react";
import { useToast, type ToastItemData, type ToastKind } from "../context/ToastContext";

const KIND_STYLE: Record<ToastKind, { icon: LucideIcon; accent: string; iconColor: string }> = {
  success: { icon: CheckCircle2, accent: "border-l-emerald-500", iconColor: "text-emerald-500" },
  error: { icon: XCircle, accent: "border-l-rose-500", iconColor: "text-rose-500" },
  warning: { icon: AlertTriangle, accent: "border-l-amber-500", iconColor: "text-amber-500" },
  info: { icon: Info, accent: "border-l-sky-500", iconColor: "text-sky-500" },
};

function ToastItem({
  toast,
  onDismiss,
}: {
  toast: ToastItemData;
  onDismiss: (id: string) => void;
}): ReactElement {
  const { icon: Icon, accent, iconColor } = KIND_STYLE[toast.type];
  return (
    <div
      data-testid={`toast-${toast.type}`}
      role={toast.type === "error" ? "alert" : "status"}
      className={`pointer-events-auto flex w-80 items-start gap-3 rounded-xl border border-subtle border-l-4 bg-card px-4 py-3 shadow-xl ${accent}`}
    >
      <Icon className={`mt-0.5 h-5 w-5 shrink-0 ${iconColor}`} aria-hidden="true" />
      <div className="min-w-0 flex-1">
        <p className="text-sm font-semibold text-primary">{toast.title}</p>
        {toast.message && (
          <p className="mt-0.5 break-words text-xs leading-relaxed text-secondary">
            {toast.message}
          </p>
        )}
      </div>
      <button
        type="button"
        onClick={() => onDismiss(toast.id)}
        aria-label="Đóng thông báo"
        className="rounded-md p-0.5 text-secondary transition hover:bg-app hover:text-primary"
      >
        <X className="h-4 w-4" aria-hidden="true" />
      </button>
    </div>
  );
}

export function ToastContainer(): ReactElement {
  const { toasts, dismissToast } = useToast();
  return (
    <div
      data-testid="toast-container"
      aria-live="polite"
      className="pointer-events-none fixed bottom-4 right-4 z-[60] flex flex-col-reverse gap-2"
    >
      {toasts.map((t) => (
        <ToastItem key={t.id} toast={t} onDismiss={dismissToast} />
      ))}
    </div>
  );
}
