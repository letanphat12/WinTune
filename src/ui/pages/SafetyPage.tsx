import { useCallback, useEffect, useState } from "react";
import { ArrowRight, FileArchive, FolderOpen, History, LifeBuoy, ShieldCheck, Undo2 } from "lucide-react";
import { api } from "../api/tauriClient";
import { useToast } from "../context/ToastContext";
import { RiskBadge } from "../components/RiskBadge";
import { ConfirmModal } from "../components/ConfirmModal";
import { LoadingState, EmptyState, ErrorState } from "../components/StateView";
import type { ActionRecord, AppPathsDto, RestorePointResult, SessionRecord } from "../types";

function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

function formatTime(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString("vi-VN");
}

function compact(value: unknown): string {
  if (value === null || value === undefined) return "(trống)";
  if (typeof value === "string") return value;
  return JSON.stringify(value);
}

export function SafetyPage() {
  const { showToast } = useToast();
  const [description, setDescription] = useState("WinTune Studio - Điểm khôi phục thủ công");
  const [creating, setCreating] = useState(false);
  const [rpResult, setRpResult] = useState<RestorePointResult | null>(null);
  const [paths, setPaths] = useState<AppPathsDto | null>(null);
  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [confirmSession, setConfirmSession] = useState<SessionRecord | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [s, p] = await Promise.all([api.listAuditSessions(), api.getAppPaths()]);
      setSessions([...s].sort((a, b) => b.created_at.localeCompare(a.created_at)));
      setPaths(p);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const createRp = async () => {
    setCreating(true);
    setRpResult(null);
    try {
      const r = await api.createManualRestorePoint(description.trim() || "WinTune Studio");
      setRpResult(r);
      if (r.created) showToast("success", "Đã tạo Restore Point", r.description);
      else showToast("warning", "Không tạo được Restore Point", r.warning ?? undefined);
    } catch (e) {
      showToast("error", "Tạo Restore Point thất bại", errorMessage(e));
    } finally {
      setCreating(false);
    }
  };

  const rollbackSession = async (session: SessionRecord) => {
    setConfirmSession(null);
    setBusy(session.session_id);
    try {
      const r = await api.rollbackSession(session.session_id);
      if (r.failed.length === 0) {
        showToast(
          "success",
          "Đã khôi phục toàn bộ phiên",
          `${r.succeeded}/${r.total_attempted} thao tác đã hoàn tác thành công.`,
        );
      } else {
        showToast(
          "warning",
          "Khôi phục chưa hoàn tất hết",
          `${r.succeeded}/${r.total_attempted} thành công. Lỗi: ${r.failed
            .map((f) => `${f.target}: ${f.error}`)
            .join("; ")}`,
        );
      }
      await load();
    } catch (e) {
      showToast("error", "Khôi phục phiên thất bại", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  const rollbackAction = async (action: ActionRecord) => {
    setBusy(action.action_id);
    try {
      const report = await api.rollbackAction(action.action_id);
      if (report.failed.length === 0) {
        showToast("success", "Đã hoàn tác thao tác", action.description);
      } else {
        showToast("error", "Hoàn tác thất bại", report.failed.map((f) => f.error).join("; "));
      }
      await load();
    } catch (e) {
      showToast("error", "Hoàn tác thất bại", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="space-y-6">
      <header>
        <h1 className="text-2xl font-semibold text-primary">An toàn &amp; Khôi phục</h1>
        <p className="text-sm text-secondary">
          Tạo System Restore Point, kiểm tra snapshot Trước/Sau và hoàn tác nguyên trạng chỉ với 1 chạm.
        </p>
      </header>

      <section className="space-y-4 rounded-xl border border-subtle bg-card p-5 shadow-sm">
        <h2 className="flex items-center gap-2 text-lg font-semibold text-primary">
          <LifeBuoy size={18} className="text-sky-500" /> System Restore Point
        </h2>
        <div className="flex flex-col gap-3 sm:flex-row">
          <input
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            maxLength={200}
            placeholder="Mô tả điểm khôi phục"
            aria-label="Mô tả điểm khôi phục"
            className="flex-1 rounded-lg border border-subtle bg-app px-3 py-2 text-sm text-primary"
          />
          <button
            type="button"
            data-testid="create-restore-point-btn"
            onClick={() => void createRp()}
            disabled={creating}
            className="inline-flex items-center justify-center gap-2 rounded-lg bg-sky-600 px-4 py-2 text-sm font-semibold text-white transition hover:bg-sky-700 disabled:opacity-60"
          >
            <ShieldCheck size={16} /> {creating ? "Đang tạo..." : "Tạo Restore Point"}
          </button>
        </div>

        {rpResult && (
          <div
            className={`rounded-lg p-3 text-sm ${
              rpResult.created
                ? "bg-emerald-500/10 text-emerald-600 dark:text-emerald-300"
                : "bg-amber-500/10 text-amber-700 dark:text-amber-300"
            }`}
          >
            <div className="font-medium">
              {rpResult.created ? `Đã tạo: ${rpResult.description}` : "Chưa tạo được điểm khôi phục"}
            </div>
            {rpResult.warning && <div className="mt-1">Cảnh báo: {rpResult.warning}</div>}
            {rpResult.remediation && <div className="mt-1">Cách khắc phục: {rpResult.remediation}</div>}
          </div>
        )}

        {paths && (
          <dl className="grid grid-cols-1 gap-2 text-xs md:grid-cols-2">
            <div className="rounded-lg border border-subtle bg-app p-2.5">
              <dt className="flex items-center gap-1 text-secondary">
                <History size={12} /> Sổ nhật ký kiểm toán
              </dt>
              <dd className="mt-0.5 break-all font-mono text-primary">{paths.audit_ledger_path}</dd>
            </div>
            <div className="rounded-lg border border-subtle bg-app p-2.5">
              <dt className="flex items-center gap-1 text-secondary">
                <FolderOpen size={12} /> Thư mục sao lưu Registry (.reg)
              </dt>
              <dd className="mt-0.5 break-all font-mono text-primary">{paths.backups_dir}</dd>
            </div>
          </dl>
        )}
      </section>

      <section className="space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-lg font-semibold text-primary">
            <History size={18} /> Lịch sử thay đổi &amp; Atomic Rollback
          </h2>
          <button
            type="button"
            onClick={() => void load()}
            className="rounded-lg border border-subtle bg-card px-3 py-1.5 text-xs font-medium text-primary hover:bg-app"
          >
            Tải lại
          </button>
        </div>

        {loading && <LoadingState message="Đang tải lịch sử thay đổi..." />}
        {!loading && error && (
          <ErrorState
            title="Lỗi đọc sổ nhật ký an toàn"
            message={error}
            onRetry={() => void load()}
          />
        )}
        {!loading && !error && sessions.length === 0 && (
          <EmptyState
            title="Chưa có phiên thay đổi nào"
            description="Mỗi khi bạn tắt Startup, đổi Service hoặc áp dụng Tweak, toàn bộ trạng thái Trước/Sau sẽ được lưu lại tại đây để hoàn tác bất kỳ lúc nào."
          />
        )}
        {!loading && !error && sessions.length > 0 && (
          <ol className="relative space-y-4 border-l border-subtle pl-6">
            {sessions.map((s) => {
              const allRolledBack = s.actions.length > 0 && s.actions.every((a) => a.rolled_back);
              return (
                <li
                  key={s.session_id}
                  data-testid="audit-session-card"
                  className="rounded-xl border border-subtle bg-card p-4 shadow-sm"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <div className="font-semibold text-primary">{s.title}</div>
                      <div className="text-xs text-secondary">
                        {formatTime(s.created_at)} · {s.actions.length} thao tác
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      {s.restore_point_created && (
                        <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-xs text-emerald-600 dark:text-emerald-300">
                          <ShieldCheck size={12} /> Restore Point
                        </span>
                      )}
                      <button
                        type="button"
                        disabled={allRolledBack || s.actions.length === 0 || busy !== null}
                        onClick={() => setConfirmSession(s)}
                        className="inline-flex items-center gap-1 rounded-lg border border-subtle bg-app px-3 py-1.5 text-xs font-medium text-primary transition hover:border-sky-500 disabled:opacity-50"
                      >
                        <Undo2 size={14} />{" "}
                        {busy === s.session_id ? "Đang khôi phục..." : "Khôi phục toàn bộ phiên"}
                      </button>
                    </div>
                  </div>
                  {s.restore_point_warning && (
                    <p className="mt-2 text-xs text-amber-500">{s.restore_point_warning}</p>
                  )}
                  <ul className="mt-3 space-y-2">
                    {s.actions.map((a) => (
                      <li
                        key={a.action_id}
                        className={`rounded-lg border border-subtle bg-app/70 p-3 text-sm ${
                          a.rolled_back ? "opacity-60" : ""
                        }`}
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="font-medium text-primary">{a.description}</span>
                            <RiskBadge level={a.risk_level} />
                            <span className="text-xs text-secondary">
                              {a.module} · {a.action_type}
                            </span>
                            {a.reg_backup_path && (
                              <span
                                title={a.reg_backup_path}
                                className="inline-flex items-center gap-1 rounded-full bg-sky-500/15 px-2 py-0.5 text-xs text-sky-500"
                              >
                                <FileArchive size={12} /> Có bản sao .reg
                              </span>
                            )}
                          </div>
                          {a.rolled_back ? (
                            <span className="text-xs font-medium text-emerald-500">
                              Đã hoàn tác{a.rolled_back_at ? ` · ${formatTime(a.rolled_back_at)}` : ""}
                            </span>
                          ) : (
                            <button
                              type="button"
                              disabled={busy !== null}
                              onClick={() => void rollbackAction(a)}
                              className="inline-flex items-center gap-1 rounded-lg border border-subtle bg-card px-2.5 py-1 text-xs font-medium text-primary hover:border-sky-500 disabled:opacity-50"
                            >
                              <Undo2 size={12} /> {busy === a.action_id ? "Đang hoàn tác..." : "Hoàn tác"}
                            </button>
                          )}
                        </div>
                        <div className="mt-1 truncate font-mono text-[11px] text-secondary">{a.target}</div>
                        <div className="mt-2 flex flex-wrap items-center gap-2 font-mono text-xs">
                          <span className="rounded bg-rose-500/10 px-2 py-0.5 text-rose-500">
                            Trước: {compact(a.before_value)}
                          </span>
                          <ArrowRight size={12} className="text-secondary" />
                          <span className="rounded bg-emerald-500/10 px-2 py-0.5 text-emerald-500">
                            Sau: {compact(a.after_value)}
                          </span>
                        </div>
                      </li>
                    ))}
                  </ul>
                </li>
              );
            })}
          </ol>
        )}
      </section>

      <ConfirmModal
        open={confirmSession !== null}
        title="Khôi phục toàn bộ phiên"
        description={
          confirmSession
            ? `Sẽ hoàn tác ${confirmSession.actions.filter((a) => !a.rolled_back).length} thao tác trong phiên "${confirmSession.title}" theo thứ tự ngược lại.`
            : ""
        }
        riskLevel="Moderate"
        confirmLabel="Khôi phục ngay"
        onConfirm={() => {
          if (confirmSession) void rollbackSession(confirmSession);
        }}
        onCancel={() => setConfirmSession(null)}
      />
    </div>
  );
}

export default SafetyPage;
