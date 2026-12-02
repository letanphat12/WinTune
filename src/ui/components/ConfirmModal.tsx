import { useEffect, useId, useRef, useState, type ReactElement } from "react";
import { AlertTriangle, Loader2, X, LifeBuoy } from "lucide-react";
import type { RiskLevel } from "../types";
import { RiskBadge } from "./RiskBadge";

export interface ConfirmModalProps {
  open: boolean;
  title: string;
  description: string;
  details?: string[];
  riskLevel?: RiskLevel;
  showRestorePointToggle?: boolean;
  defaultCreateRestorePoint?: boolean;
  confirmLabel?: string;
  loading?: boolean;
  onConfirm: (createRestorePoint: boolean) => void;
  onCancel: () => void;
}

const CONFIRM_TONE: Record<RiskLevel, string> = {
  Safe: "bg-sky-600 hover:bg-sky-700",
  Moderate: "bg-amber-500 hover:bg-amber-600",
  Advanced: "bg-rose-600 hover:bg-rose-700",
};

export function ConfirmModal({
  open,
  title,
  description,
  details,
  riskLevel,
  showRestorePointToggle = false,
  defaultCreateRestorePoint = true,
  confirmLabel = "Xác nhận",
  loading = false,
  onConfirm,
  onCancel,
}: ConfirmModalProps): ReactElement | null {
  const [createRestorePoint, setCreateRestorePoint] = useState<boolean>(defaultCreateRestorePoint);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const descId = useId();

  useEffect(() => {
    if (!open) return undefined;
    setCreateRestorePoint(defaultCreateRestorePoint);
    const t = window.setTimeout(() => cancelRef.current?.focus(), 0);
    return () => window.clearTimeout(t);
  }, [open, defaultCreateRestorePoint]);

  useEffect(() => {
    if (!open) return undefined;
    const handleKey = (e: KeyboardEvent): void => {
      if (e.key === "Escape" && !loading) {
        e.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [open, loading, onCancel]);

  if (!open) return null;

  const tone = CONFIRM_TONE[riskLevel ?? "Safe"];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
      <div
        className="absolute inset-0 bg-slate-950/60 backdrop-blur-sm"
        onClick={loading ? undefined : onCancel}
        aria-hidden="true"
      />
      <div
        data-testid="confirm-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descId}
        className="relative w-full max-w-md overflow-hidden rounded-2xl border border-subtle bg-card shadow-2xl"
      >
        <div className="flex items-start gap-3 px-6 pt-6">
          <div
            className={[
              "flex h-10 w-10 shrink-0 items-center justify-center rounded-full",
              riskLevel === "Advanced"
                ? "bg-rose-500/15 text-rose-500"
                : riskLevel === "Moderate"
                  ? "bg-amber-500/15 text-amber-500"
                  : "bg-sky-500/15 text-sky-500",
            ].join(" ")}
          >
            <AlertTriangle className="h-5 w-5" aria-hidden="true" />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h2 id={titleId} className="text-base font-semibold text-primary">
                {title}
              </h2>
              {riskLevel && <RiskBadge level={riskLevel} />}
            </div>
            <p id={descId} className="mt-1.5 text-sm leading-relaxed text-secondary">
              {description}
            </p>
          </div>
          <button
            type="button"
            onClick={onCancel}
            disabled={loading}
            aria-label="Đóng"
            className="rounded-md p-1 text-secondary transition hover:bg-slate-200/50 hover:text-primary disabled:opacity-50 dark:hover:bg-slate-800"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        {details && details.length > 0 && (
          <div className="mx-6 mt-4 max-h-48 overflow-y-auto rounded-lg border border-subtle bg-app px-4 py-3">
            <p className="mb-1.5 text-xs font-semibold uppercase tracking-wide text-secondary">
              Các thay đổi dự kiến
            </p>
            <ul className="list-disc space-y-1 pl-4 text-xs text-primary">
              {details.map((d, i) => (
                <li key={`${i}-${d}`}>{d}</li>
              ))}
            </ul>
          </div>
        )}

        {showRestorePointToggle && (
          <label className="mx-6 mt-4 flex cursor-pointer items-start gap-3 rounded-lg border border-subtle px-4 py-3 transition hover:bg-app/70">
            <input
              type="checkbox"
              data-testid="confirm-modal-restore-toggle"
              checked={createRestorePoint}
              onChange={(e) => setCreateRestorePoint(e.target.checked)}
              disabled={loading}
              className="mt-0.5 h-4 w-4 rounded border-subtle text-sky-600 focus:ring-sky-500"
            />
            <span className="text-sm">
              <span className="flex items-center gap-1.5 font-medium text-primary">
                <LifeBuoy className="h-3.5 w-3.5 text-sky-500" aria-hidden="true" />
                Tạo System Restore Point trước khi thực hiện
              </span>
              <span className="mt-0.5 block text-xs text-secondary">
                Khuyến nghị — giúp bạn khôi phục hệ thống an toàn chỉ với 1 lần nhấn.
              </span>
            </span>
          </label>
        )}

        <div className="mt-6 flex justify-end gap-2 border-t border-subtle bg-app/60 px-6 py-4">
          <button
            ref={cancelRef}
            type="button"
            data-testid="confirm-modal-cancel"
            onClick={onCancel}
            disabled={loading}
            className="rounded-lg border border-subtle bg-surface px-4 py-2 text-sm font-medium text-primary transition hover:bg-app disabled:opacity-50"
          >
            Hủy
          </button>
          <button
            type="button"
            data-testid="confirm-modal-submit"
            onClick={() => onConfirm(showRestorePointToggle ? createRestorePoint : false)}
            disabled={loading}
            className={`inline-flex items-center gap-2 rounded-lg px-4 py-2 text-sm font-semibold text-white shadow-sm transition disabled:cursor-not-allowed disabled:opacity-70 ${tone}`}
          >
            {loading && <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />}
            {loading ? "Đang xử lý…" : confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
