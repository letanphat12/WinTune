import { useCallback, useEffect, useRef, useState, type ChangeEvent } from "react";
import { ArrowRight, Lock, Loader2, MemoryStick, RefreshCw, Save, Settings2, Sparkles } from "lucide-react";
import { api } from "../api/tauriClient";
import { useToast } from "../context/ToastContext";
import { LoadingState, EmptyState, ErrorState } from "../components/StateView";
import type { AutoCleanConfig, MemoryCleanResult, ProcessMemInfo, TelemetrySnapshot } from "../types";

const TOP_LIMIT = 20;
const TELEMETRY_POLL_MS = 2000;
const MIN_COOLDOWN = 30;

function fmt(n: number, digits = 0): string {
  return n.toLocaleString("vi-VN", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

function errMsg(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

const panelCls = "rounded-xl border border-subtle bg-card p-5 shadow-sm";
const inputCls =
  "w-full rounded-lg border border-subtle bg-app px-3 py-1.5 text-sm text-primary focus:border-sky-500 focus:outline-none focus:ring-2 focus:ring-sky-500/25 disabled:opacity-50";

export function MemoryPage() {
  const { showToast } = useToast();
  const mounted = useRef(true);

  const [snapshot, setSnapshot] = useState<TelemetrySnapshot | null>(null);
  const [snapError, setSnapError] = useState<string | null>(null);

  const [purgeStandby, setPurgeStandby] = useState(false);
  const [optimizing, setOptimizing] = useState(false);
  const [result, setResult] = useState<MemoryCleanResult | null>(null);

  const [config, setConfig] = useState<AutoCleanConfig | null>(null);
  const [configError, setConfigError] = useState<string | null>(null);
  const [savingConfig, setSavingConfig] = useState(false);

  const [showProtected, setShowProtected] = useState(false);
  const [processes, setProcesses] = useState<ProcessMemInfo[] | null>(null);
  const [procLoading, setProcLoading] = useState(true);
  const [procError, setProcError] = useState<string | null>(null);

  const loadSnapshot = useCallback(async () => {
    try {
      const snap = await api.getTelemetrySnapshot();
      if (!mounted.current) return;
      setSnapshot(snap);
      setSnapError(null);
    } catch (e) {
      if (mounted.current) setSnapError(errMsg(e));
    }
  }, []);

  const loadConfig = useCallback(async () => {
    setConfigError(null);
    try {
      const cfg = await api.getAutoCleanConfig();
      if (mounted.current) setConfig(cfg);
    } catch (e) {
      if (mounted.current) setConfigError(errMsg(e));
    }
  }, []);

  const loadProcesses = useCallback(async (includeProtected: boolean) => {
    setProcLoading(true);
    setProcError(null);
    try {
      const list = await api.getTopProcesses(TOP_LIMIT, includeProtected);
      if (mounted.current) setProcesses(list);
    } catch (e) {
      if (mounted.current) setProcError(errMsg(e));
    } finally {
      if (mounted.current) setProcLoading(false);
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    void loadSnapshot();
    void loadConfig();
    const id = window.setInterval(() => void loadSnapshot(), TELEMETRY_POLL_MS);
    return () => {
      mounted.current = false;
      window.clearInterval(id);
    };
  }, [loadSnapshot, loadConfig]);

  useEffect(() => {
    void loadProcesses(showProtected);
  }, [showProtected, loadProcesses]);

  const optimize = async () => {
    setOptimizing(true);
    try {
      const res = await api.optimizeMemoryNow(purgeStandby);
      if (!mounted.current) return;
      setResult(res);
      showToast(
        "success",
        "Đã dọn RAM hoàn tất",
        `Giải phóng ${fmt(res.freed_mb)} MB từ ${res.trimmed_processes} tiến trình.`,
      );
      if (res.warnings.length > 0) {
        showToast("warning", "Lưu ý khi dọn Standby List", res.warnings.join(" • "));
      }
      void loadSnapshot();
      void loadProcesses(showProtected);
    } catch (e) {
      showToast("error", "Dọn RAM thất bại", errMsg(e));
    } finally {
      if (mounted.current) setOptimizing(false);
    }
  };

  const updateField = <K extends keyof AutoCleanConfig>(key: K, value: AutoCleanConfig[K]) => {
    setConfig((c) => (c ? { ...c, [key]: value } : c));
  };

  const numberHandler =
    (key: "threshold_free_pct" | "threshold_free_mb" | "cooldown_secs") =>
    (e: ChangeEvent<HTMLInputElement>) => {
      const v = Number(e.target.value);
      if (!Number.isNaN(v)) updateField(key, v);
    };

  const configInvalid =
    config !== null &&
    (config.cooldown_secs < MIN_COOLDOWN ||
      config.threshold_free_pct < 1 ||
      config.threshold_free_pct > 90 ||
      config.threshold_free_mb < 0);

  const saveConfig = async () => {
    if (!config) return;
    if (configInvalid) {
      showToast(
        "warning",
        "Cấu hình không hợp lệ",
        `Cooldown tối thiểu ${MIN_COOLDOWN}s, ngưỡng % từ 1–90, ngưỡng MB ≥ 0.`,
      );
      return;
    }
    setSavingConfig(true);
    try {
      await api.updateAutoCleanConfig({
        ...config,
        cooldown_secs: Math.round(config.cooldown_secs),
      });
      showToast("success", "Đã lưu cấu hình Auto-Clean");
    } catch (e) {
      showToast("error", "Lưu cấu hình thất bại", errMsg(e));
    } finally {
      if (mounted.current) setSavingConfig(false);
    }
  };

  const renderRamBar = () => {
    if (!snapshot) {
      return snapError ? (
        <ErrorState
          title="Không đọc được thông số RAM"
          message={snapError}
          onRetry={() => void loadSnapshot()}
        />
      ) : (
        <LoadingState message="Đang đọc thông số RAM..." />
      );
    }
    const total = Math.max(snapshot.ram_total_mb, 1);
    const freeOnly = Math.max(snapshot.ram_available_mb - snapshot.ram_standby_mb, 0);
    const segs = [
      { label: "In Use", value: snapshot.ram_in_use_mb, color: "bg-sky-500" },
      { label: "Modified", value: snapshot.ram_modified_mb, color: "bg-amber-500" },
      { label: "Standby", value: snapshot.ram_standby_mb, color: "bg-indigo-400" },
      { label: "Free", value: freeOnly, color: "bg-emerald-400" },
    ];
    return (
      <>
        <div className="mb-2 flex items-baseline justify-between text-sm text-secondary">
          <span>
            Tổng RAM: <b className="text-primary">{fmt(total)} MB</b>
          </span>
          <span>
            Khả dụng: <b className="text-emerald-500">{fmt(snapshot.ram_available_mb)} MB</b>
          </span>
        </div>
        <div className="flex h-3.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-700">
          {segs.map((s) => (
            <div
              key={s.label}
              className={`${s.color} transition-all`}
              style={{ width: `${(s.value / total) * 100}%` }}
              title={`${s.label}: ${fmt(s.value)} MB`}
            />
          ))}
        </div>
        <div className="mt-3 grid grid-cols-2 gap-3 text-sm md:grid-cols-4">
          {[
            { label: "In Use", value: snapshot.ram_in_use_mb, color: "bg-sky-500" },
            { label: "Standby", value: snapshot.ram_standby_mb, color: "bg-indigo-400" },
            { label: "Modified", value: snapshot.ram_modified_mb, color: "bg-amber-500" },
            { label: "Available", value: snapshot.ram_available_mb, color: "bg-emerald-400" },
          ].map((s) => (
            <div key={s.label} className="flex items-center gap-2">
              <span className={`h-2.5 w-2.5 rounded-sm ${s.color}`} />
              <span className="text-secondary">{s.label}</span>
              <span className="ml-auto font-medium tabular-nums text-primary">{fmt(s.value)} MB</span>
            </div>
          ))}
        </div>
      </>
    );
  };

  const renderProcesses = () => {
    if (procLoading && !processes) {
      return <LoadingState message="Đang tải danh sách tiến trình..." />;
    }
    if (procError) {
      return (
        <ErrorState
          title="Không lấy được danh sách tiến trình"
          message={procError}
          onRetry={() => void loadProcesses(showProtected)}
        />
      );
    }
    if (!processes || processes.length === 0) {
      return <EmptyState title="Không có tiến trình" description="Không tìm thấy tiến trình phù hợp bộ lọc." />;
    }
    const maxMb = Math.max(...processes.map((p) => p.memory_mb), 1);
    return (
      <div className="overflow-x-auto">
        <table className="w-full text-left text-sm">
          <thead className="border-b border-subtle text-xs uppercase text-secondary">
            <tr>
              <th className="py-2 pr-3">#</th>
              <th className="py-2 pr-3">Tiến trình</th>
              <th className="py-2 pr-3">PID</th>
              <th className="w-1/3 py-2 pr-3">Chiếm dụng RAM</th>
              <th className="py-2">Chế độ an toàn</th>
            </tr>
          </thead>
          <tbody>
            {processes.map((p, i) => (
              <tr
                key={`${p.pid}-${p.name}`}
                className="border-b border-subtle/60 last:border-0 hover:bg-app/60"
              >
                <td className="py-2.5 pr-3 tabular-nums text-secondary">{i + 1}</td>
                <td className="max-w-[16rem] truncate py-2.5 pr-3 font-medium text-primary" title={p.name}>
                  {p.name}
                </td>
                <td className="py-2.5 pr-3 tabular-nums text-secondary">{p.pid}</td>
                <td className="py-2.5 pr-3">
                  <div className="flex items-center gap-2">
                    <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-slate-200 dark:bg-slate-700">
                      <div
                        className={`h-full ${p.is_protected ? "bg-slate-400" : "bg-sky-500"}`}
                        style={{ width: `${(p.memory_mb / maxMb) * 100}%` }}
                      />
                    </div>
                    <span className="w-20 text-right tabular-nums text-primary">{fmt(p.memory_mb)} MB</span>
                  </div>
                </td>
                <td className="py-2.5">
                  {p.is_protected ? (
                    <span
                      className="inline-flex items-center gap-1 rounded-full bg-slate-500/15 px-2 py-0.5 text-xs font-medium text-secondary"
                      title="Tiến trình hệ thống Windows quan trọng – không can thiệp"
                    >
                      <Lock className="h-3 w-3" /> Được bảo vệ
                    </span>
                  ) : (
                    <span className="text-xs text-emerald-500">Hỗ trợ Trim Working Set</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    );
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-primary">Tối ưu Bộ nhớ RAM</h1>
        <p className="text-sm text-secondary">
          Dọn Working Set &amp; Standby List qua Win32 API chuẩn; tiến trình hệ thống cốt lõi luôn được bảo vệ.
        </p>
      </div>

      <section className={panelCls}>
        <header className="mb-4 flex items-center gap-2 text-sm font-semibold text-primary">
          <MemoryStick className="h-4 w-4 text-sky-500" /> Phân bổ bộ nhớ hiện tại
        </header>
        {renderRamBar()}
        <div className="mt-5 flex flex-wrap items-center gap-4">
          <button
            type="button"
            data-testid="optimize-ram-btn"
            onClick={() => void optimize()}
            disabled={optimizing}
            className="inline-flex items-center gap-2 rounded-lg bg-sky-600 px-4 py-2 text-sm font-semibold text-white shadow-sm transition hover:bg-sky-700 disabled:cursor-not-allowed disabled:opacity-60"
          >
            {optimizing ? <Loader2 className="h-4 w-4 animate-spin" /> : <Sparkles className="h-4 w-4" />}
            {optimizing ? "Đang giải phóng RAM..." : "Dọn RAM ngay"}
          </button>
          <label className="inline-flex cursor-pointer items-center gap-2 text-sm text-primary">
            <input
              type="checkbox"
              checked={purgeStandby}
              onChange={(e) => setPurgeStandby(e.target.checked)}
              disabled={optimizing}
              className="h-4 w-4 rounded border-subtle text-sky-600 focus:ring-sky-500"
            />
            Dọn cả Standby List (yêu cầu quyền Admin)
          </label>
        </div>

        {result && (
          <div
            data-testid="memory-clean-result"
            className="mt-5 grid gap-3 rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-4 md:grid-cols-4"
          >
            <div className="md:col-span-2">
              <div className="text-xs uppercase text-secondary">RAM khả dụng: Trước → Sau</div>
              <div className="mt-1 flex items-center gap-2 text-lg font-semibold tabular-nums text-primary">
                {fmt(result.before_available_mb)} MB
                <ArrowRight className="h-4 w-4 text-emerald-500" />
                <span className="text-emerald-500">{fmt(result.after_available_mb)} MB</span>
              </div>
            </div>
            <div>
              <div className="text-xs uppercase text-secondary">Đã giải phóng</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-emerald-500">
                {fmt(result.freed_mb)} MB
              </div>
            </div>
            <div>
              <div className="text-xs uppercase text-secondary">Tiến trình đã trim</div>
              <div className="mt-1 text-lg font-semibold tabular-nums text-primary">
                {result.trimmed_processes}
                <span className="ml-2 text-xs font-normal text-secondary">
                  (bỏ qua {result.skipped_protected} bảo vệ)
                </span>
              </div>
            </div>
          </div>
        )}
      </section>

      <section className={panelCls}>
        <header className="mb-4 flex items-center gap-2 text-sm font-semibold text-primary">
          <Settings2 className="h-4 w-4 text-violet-500" /> Tự động dọn RAM nền (Auto-Clean Threshold)
        </header>
        {configError ? (
          <ErrorState title="Lỗi đọc cấu hình" message={configError} onRetry={() => void loadConfig()} />
        ) : !config ? (
          <LoadingState message="Đang tải cấu hình Auto-Clean..." />
        ) : (
          <div className="space-y-4">
            <label className="inline-flex cursor-pointer items-center gap-3 text-sm text-primary">
              <button
                type="button"
                role="switch"
                aria-checked={config.enabled}
                onClick={() => updateField("enabled", !config.enabled)}
                className={`relative h-6 w-11 rounded-full transition ${
                  config.enabled ? "bg-sky-600" : "bg-slate-400/50 dark:bg-slate-600"
                }`}
              >
                <span
                  className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all ${
                    config.enabled ? "left-[22px]" : "left-0.5"
                  }`}
                />
              </button>
              {config.enabled ? "Đang bật tự động dọn khi RAM thấp" : "Đang tắt"}
            </label>
            <div className="grid gap-4 md:grid-cols-3">
              <label className="block text-sm">
                <span className="mb-1 block text-secondary">Ngưỡng RAM trống (%)</span>
                <input
                  type="number"
                  min={1}
                  max={90}
                  value={config.threshold_free_pct}
                  onChange={numberHandler("threshold_free_pct")}
                  disabled={!config.enabled}
                  className={inputCls}
                />
              </label>
              <label className="block text-sm">
                <span className="mb-1 block text-secondary">Ngưỡng RAM trống (MB)</span>
                <input
                  type="number"
                  min={0}
                  step={128}
                  value={config.threshold_free_mb}
                  onChange={numberHandler("threshold_free_mb")}
                  disabled={!config.enabled}
                  className={inputCls}
                />
              </label>
              <label className="block text-sm">
                <span className="mb-1 block text-secondary">Cooldown tối thiểu (giây ≥ {MIN_COOLDOWN})</span>
                <input
                  type="number"
                  min={MIN_COOLDOWN}
                  value={config.cooldown_secs}
                  onChange={numberHandler("cooldown_secs")}
                  disabled={!config.enabled}
                  className={`${inputCls} ${config.cooldown_secs < MIN_COOLDOWN ? "border-rose-500" : ""}`}
                />
              </label>
            </div>
            <button
              type="button"
              onClick={() => void saveConfig()}
              disabled={savingConfig || configInvalid}
              className="inline-flex items-center gap-2 rounded-lg bg-violet-600 px-4 py-2 text-sm font-medium text-white transition hover:bg-violet-700 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {savingConfig ? <Loader2 className="h-4 w-4 animate-spin" /> : <Save className="h-4 w-4" />}
              Lưu cấu hình
            </button>
          </div>
        )}
      </section>

      <section className={panelCls}>
        <header className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <span className="text-sm font-semibold text-primary">Top {TOP_LIMIT} tiến trình chiếm dụng RAM</span>
          <div className="flex items-center gap-3">
            <label className="inline-flex cursor-pointer items-center gap-2 text-sm text-secondary">
              <input
                type="checkbox"
                checked={showProtected}
                onChange={(e) => setShowProtected(e.target.checked)}
                className="h-4 w-4 rounded border-subtle text-sky-600 focus:ring-sky-500"
              />
              Hiện tiến trình hệ thống được bảo vệ
            </label>
            <button
              type="button"
              onClick={() => void loadProcesses(showProtected)}
              disabled={procLoading}
              title="Làm mới"
              className="rounded-md p-1.5 text-secondary transition hover:bg-app disabled:opacity-50"
            >
              <RefreshCw className={`h-4 w-4 ${procLoading ? "animate-spin" : ""}`} />
            </button>
          </div>
        </header>
        {renderProcesses()}
      </section>
    </div>
  );
}

export default MemoryPage;
