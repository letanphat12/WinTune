import { useMemo, useState } from "react";
import { AlertTriangle, CheckCircle2, HardDrive, ShieldAlert, Sparkles, Trash2 } from "lucide-react";
import { api } from "../api/tauriClient";
import { useToast } from "../context/ToastContext";
import { RiskBadge } from "../components/RiskBadge";
import { ConfirmModal } from "../components/ConfirmModal";
import { LoadingState, EmptyState, ErrorState } from "../components/StateView";
import type { CleanReport, JunkCategoryId, JunkScanItem } from "../types";

type Phase = "idle" | "scanning" | "scanned" | "cleaning" | "done" | "error";

export function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

export function CleanerPage() {
  const { showToast } = useToast();
  const [phase, setPhase] = useState<Phase>("idle");
  const [items, setItems] = useState<JunkScanItem[]>([]);
  const [selected, setSelected] = useState<Set<JunkCategoryId>>(new Set());
  const [report, setReport] = useState<CleanReport | null>(null);
  const [error, setError] = useState<string>("");
  const [confirmOpen, setConfirmOpen] = useState(false);

  const selectedItems = useMemo(
    () => items.filter((i) => selected.has(i.category)),
    [items, selected],
  );
  const selectedBytes = selectedItems.reduce((s, i) => s + i.total_bytes, 0);
  const selectedFiles = selectedItems.reduce((s, i) => s + i.file_count, 0);
  const totalBytes = items.reduce((s, i) => s + i.total_bytes, 0);
  const totalFiles = items.reduce((s, i) => s + i.file_count, 0);

  const runScan = async () => {
    setPhase("scanning");
    setReport(null);
    setError("");
    try {
      const result = await api.scanJunkCategories();
      setItems(result);
      setSelected(
        new Set(result.filter((i) => i.risk_level === "Safe" && i.total_bytes > 0).map((i) => i.category)),
      );
      setPhase("scanned");
      showToast(
        "success",
        "Quét thử Dry-run hoàn tất",
        `Tìm thấy ${formatBytes(result.reduce((s, i) => s + i.total_bytes, 0))} có thể giải phóng.`,
      );
    } catch (e) {
      setError(errorMessage(e));
      setPhase("error");
    }
  };

  const cancel = async () => {
    try {
      await api.cancelCurrentOperation();
      showToast("warning", "Đã gửi yêu cầu hủy", "Tác vụ sẽ dừng ở tệp an toàn kế tiếp.");
    } catch (e) {
      showToast("error", "Không thể hủy tác vụ", errorMessage(e));
    }
  };

  const toggle = (id: JunkCategoryId) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const runClean = async () => {
    setConfirmOpen(false);
    setPhase("cleaning");
    try {
      const r = await api.cleanJunkCategories(items, Array.from(selected));
      setReport(r);
      setPhase("done");
      if (r.cancelled) {
        showToast("warning", "Dọn dẹp đã tạm dừng", `Đã giải phóng ${formatBytes(r.freed_bytes)} trước khi dừng.`);
      } else {
        showToast("success", "Dọn dẹp hoàn tất", `Đã giải phóng ${formatBytes(r.freed_bytes)}.`);
      }
    } catch (e) {
      setError(errorMessage(e));
      setPhase("error");
    }
  };

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold text-primary">Dọn rác &amp; Cache</h1>
          <p className="text-sm text-secondary">
            Quy trình 2 bước an toàn: quét thử Dry-run trước, tự động bỏ qua tệp đang bị khóa.
          </p>
        </div>
        {(phase === "scanned" || phase === "done") && (
          <button
            type="button"
            onClick={() => void runScan()}
            className="rounded-lg border border-subtle bg-card px-4 py-2 text-sm font-medium text-primary transition hover:bg-app"
          >
            Quét lại (Dry-run)
          </button>
        )}
      </header>

      {phase === "idle" && (
        <EmptyState
          title="Chế độ quét thử (Dry-run)"
          description="WinTune Studio chỉ đọc kích thước và đếm tệp rác trước, không xóa bất kỳ dữ liệu nào tới khi bạn chọn và xác nhận."
          action={
            <button
              type="button"
              data-testid="cleaner-scan-btn"
              onClick={() => void runScan()}
              className="inline-flex items-center gap-2 rounded-lg bg-sky-600 px-4 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-sky-700"
            >
              <Sparkles size={16} /> Quét rác ngay (Dry-run)
            </button>
          }
        />
      )}

      {(phase === "scanning" || phase === "cleaning") && (
        <LoadingState
          message={
            phase === "scanning"
              ? "Đang quét thử các thư mục tệp tạm & cache..."
              : "Đang dọn các nhóm rác đã chọn..."
          }
          onCancel={() => void cancel()}
        />
      )}

      {phase === "error" && (
        <ErrorState
          title="Quét/Dọn rác gặp sự cố"
          message={error}
          hint="Nếu bị hủy hoặc thiếu quyền Admin trên thư mục hệ thống, bạn vẫn có thể quét lại với các nhóm Safe."
          onRetry={() => void runScan()}
        />
      )}

      {phase === "done" && report && (
        <div
          data-testid="cleaner-report"
          className="rounded-xl border border-subtle bg-card p-5 shadow-sm"
        >
          <div className="mb-4 flex items-center gap-2">
            {report.cancelled ? (
              <AlertTriangle className="text-amber-500" size={20} />
            ) : (
              <CheckCircle2 className="text-emerald-500" size={20} />
            )}
            <h2 className="text-lg font-semibold text-primary">
              {report.cancelled ? "Dọn dẹp đã bị hủy giữa chừng" : "Kết quả dọn dẹp"}
            </h2>
          </div>
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <Stat label="Tệp đã xóa" value={report.deleted_files.toLocaleString("vi-VN")} />
            <Stat label="Dung lượng giải phóng" value={formatBytes(report.freed_bytes)} />
            <Stat label="Bỏ qua (đang bị khóa)" value={report.skipped_locked.toLocaleString("vi-VN")} />
          </div>
        </div>
      )}

      {phase === "scanned" && (
        <>
          <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-subtle bg-card p-4 shadow-sm">
            <div className="flex items-center gap-3 text-sm text-primary">
              <HardDrive size={20} className="text-sky-500" />
              <span>
                Tổng phát hiện: <b>{formatBytes(totalBytes)}</b> · {totalFiles.toLocaleString("vi-VN")} tệp
              </span>
            </div>
            <div className="flex items-center gap-3">
              <span className="text-sm text-secondary">
                Đã chọn: <b className="text-primary">{formatBytes(selectedBytes)}</b> ·{" "}
                {selectedFiles.toLocaleString("vi-VN")} tệp
              </span>
              <button
                type="button"
                data-testid="cleaner-clean-btn"
                disabled={selected.size === 0}
                onClick={() => setConfirmOpen(true)}
                className="inline-flex items-center gap-2 rounded-lg bg-sky-600 px-4 py-2 text-sm font-semibold text-white transition hover:bg-sky-700 disabled:opacity-50"
              >
                <Trash2 size={16} /> Dọn mục đã chọn
              </button>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {items.map((item) => (
              <label
                key={item.category}
                className={`flex cursor-pointer flex-col gap-3 rounded-xl border bg-card p-4 shadow-sm transition ${
                  selected.has(item.category) ? "border-sky-500 ring-1 ring-sky-500/30" : "border-subtle"
                }`}
              >
                <div className="flex items-start gap-3">
                  <input
                    type="checkbox"
                    className="mt-1 h-4 w-4 rounded border-subtle text-sky-600"
                    checked={selected.has(item.category)}
                    onChange={() => toggle(item.category)}
                  />
                  <div className="flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium text-primary">{item.label}</span>
                      <RiskBadge level={item.risk_level} />
                      {item.requires_admin && (
                        <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-xs text-amber-600 dark:text-amber-300">
                          <ShieldAlert size={12} /> Cần Admin
                        </span>
                      )}
                    </div>
                    <p className="mt-1 text-xs text-secondary">{item.description}</p>
                  </div>
                </div>
                <div className="flex justify-between text-sm">
                  <span className="font-semibold text-primary">{formatBytes(item.total_bytes)}</span>
                  <span className="text-secondary">{item.file_count.toLocaleString("vi-VN")} tệp</span>
                </div>
                {item.browser_running_warning !== null && (
                  <div className="flex items-start gap-2 rounded-lg bg-amber-500/10 p-2 text-xs text-amber-700 dark:text-amber-300">
                    <AlertTriangle size={14} className="mt-0.5 shrink-0" />
                    <span>{item.browser_running_warning}</span>
                  </div>
                )}
              </label>
            ))}
          </div>
        </>
      )}

      <ConfirmModal
        open={confirmOpen}
        title="Xác nhận dọn dẹp"
        description={`Sẽ xóa khoảng ${formatBytes(selectedBytes)} (${selectedFiles.toLocaleString("vi-VN")} tệp) thuộc ${selected.size} danh mục đã chọn. Tệp đang bị khóa sẽ được bỏ qua an toàn.`}
        riskLevel={selectedItems.some((i) => i.risk_level !== "Safe") ? "Moderate" : "Safe"}
        confirmLabel="Dọn ngay"
        onConfirm={() => {
          void runClean();
        }}
        onCancel={() => setConfirmOpen(false)}
      />
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-subtle bg-app p-3">
      <div className="text-xs text-secondary">{label}</div>
      <div className="text-xl font-semibold text-primary">{value}</div>
    </div>
  );
}

export default CleanerPage;
