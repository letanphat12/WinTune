import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  Activity,
  AlertTriangle,
  Battery,
  BatteryCharging,
  CheckCircle2,
  Cpu,
  HardDrive,
  HeartPulse,
  Lightbulb,
  Loader2,
  MemoryStick,
  Monitor,
  Trash2,
  Zap,
} from "lucide-react";
import { api } from "../api/tauriClient";
import { useToast } from "../context/ToastContext";
import { LoadingState, ErrorState } from "../components/StateView";
import { SparklineChart } from "../components/SparklineChart";
import type { ModuleId, QuickHealthResponse, TelemetrySnapshot } from "../types";

const POLL_MS = 1000;
const HISTORY_SIZE = 30;

type Grade = QuickHealthResponse["report"]["grade"];

const GRADE_META: Record<Grade, { label: string; text: string; stroke: string }> = {
  Excellent: { label: "Xuất sắc", text: "text-emerald-500", stroke: "#10b981" },
  Good: { label: "Tốt", text: "text-sky-500", stroke: "#0ea5e9" },
  Fair: { label: "Trung bình", text: "text-amber-500", stroke: "#f59e0b" },
  NeedsAttention: { label: "Cần chú ý", text: "text-rose-500", stroke: "#f43f5e" },
};

export interface DashboardPageProps {
  onNavigate?: (m: ModuleId) => void;
}

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function fmt(n: number, digits = 0): string {
  return n.toLocaleString("vi-VN", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

function pushHistory(prev: number[], value: number): number[] {
  const next = [...prev, value];
  return next.length > HISTORY_SIZE ? next.slice(next.length - HISTORY_SIZE) : next;
}

function Card({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="rounded-xl border border-subtle bg-card p-4 shadow-sm">
      <header className="mb-3 flex items-center gap-2 text-sm font-semibold text-primary">
        {icon}
        <span>{title}</span>
      </header>
      {children}
    </section>
  );
}

function Stat({ label, value, accent }: { label: string; value: string; accent?: string }) {
  return (
    <div className="flex items-center justify-between text-sm">
      <span className="flex items-center gap-2 text-secondary">
        {accent && <span className={`h-2.5 w-2.5 rounded-sm ${accent}`} />}
        {label}
      </span>
      <span className="font-medium tabular-nums text-primary">{value}</span>
    </div>
  );
}

function ScoreRing({ score, grade }: { score: number; grade: Grade }) {
  const radius = 52;
  const circumference = 2 * Math.PI * radius;
  const clamped = Math.max(0, Math.min(100, score));
  const offset = circumference * (1 - clamped / 100);
  const meta = GRADE_META[grade];
  return (
    <div className="relative h-36 w-36 shrink-0">
      <svg viewBox="0 0 128 128" className="h-full w-full -rotate-90">
        <circle
          cx="64"
          cy="64"
          r={radius}
          fill="none"
          strokeWidth="10"
          className="stroke-slate-200 dark:stroke-slate-700"
        />
        <circle
          cx="64"
          cy="64"
          r={radius}
          fill="none"
          strokeWidth="10"
          strokeLinecap="round"
          stroke={meta.stroke}
          strokeDasharray={circumference}
          strokeDashoffset={offset}
          style={{ transition: "stroke-dashoffset 700ms ease-out" }}
        />
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center">
        <span className="text-3xl font-bold tabular-nums text-primary">
          {Math.round(clamped)}
        </span>
        <span className={`text-xs font-semibold ${meta.text}`}>{meta.label}</span>
      </div>
    </div>
  );
}

export function DashboardPage({ onNavigate }: DashboardPageProps) {
  const { showToast } = useToast();
  const [snapshot, setSnapshot] = useState<TelemetrySnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ramHistory, setRamHistory] = useState<number[]>([]);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);
  const [health, setHealth] = useState<QuickHealthResponse | null>(null);
  const [scanning, setScanning] = useState(false);
  const inFlight = useRef(false);
  const mounted = useRef(true);

  const poll = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    try {
      const snap = await api.getTelemetrySnapshot();
      if (!mounted.current) return;
      setSnapshot(snap);
      setError(null);
      const ramPct = snap.ram_total_mb > 0 ? (snap.ram_in_use_mb / snap.ram_total_mb) * 100 : 0;
      setRamHistory((h) => pushHistory(h, ramPct));
      setCpuHistory((h) => pushHistory(h, snap.cpu_usage_pct));
    } catch (e) {
      if (mounted.current) setError(e instanceof Error ? e.message : String(e));
    } finally {
      inFlight.current = false;
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    void poll();
    const id = window.setInterval(() => void poll(), POLL_MS);
    return () => {
      mounted.current = false;
      window.clearInterval(id);
    };
  }, [poll]);

  const runScan = async () => {
    setScanning(true);
    try {
      const res = await api.runQuickHealthScan();
      if (!mounted.current) return;
      setHealth(res);
      showToast(
        "success",
        "Quét sức khỏe hoàn tất",
        `Điểm: ${Math.round(res.report.score)}/100 – ${GRADE_META[res.report.grade].label}`,
      );
    } catch (e) {
      showToast("error", "Quét sức khỏe thất bại", e instanceof Error ? e.message : String(e));
    } finally {
      if (mounted.current) setScanning(false);
    }
  };

  if (!snapshot && error) {
    return (
      <ErrorState
        title="Không đọc được dữ liệu hệ thống"
        message={error}
        hint="Kiểm tra quyền thực thi hoặc thử khởi động lại ứng dụng."
        onRetry={() => void poll()}
      />
    );
  }
  if (!snapshot) {
    return <LoadingState message="Đang thu thập thông số hiệu năng thời gian thực..." />;
  }

  const total = Math.max(snapshot.ram_total_mb, 1);
  const ramSegments = [
    { label: "Đang dùng", value: snapshot.ram_in_use_mb, color: "bg-sky-500" },
    { label: "Modified", value: snapshot.ram_modified_mb, color: "bg-amber-500" },
    { label: "Standby", value: snapshot.ram_standby_mb, color: "bg-indigo-400" },
    {
      label: "Khả dụng",
      value: Math.max(snapshot.ram_available_mb - snapshot.ram_standby_mb, 0),
      color: "bg-emerald-400",
    },
  ];
  const ramPct = (snapshot.ram_in_use_mb / total) * 100;
  const hasBattery = snapshot.battery_percent !== null && snapshot.battery_percent !== undefined;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold text-primary">Tổng quan hệ thống</h1>
          <p className="text-sm text-secondary">
            Theo dõi CPU, RAM, Disk I/O theo thời gian thực (cập nhật 1 giây/lần, &lt;1% CPU).
          </p>
        </div>
        <button
          type="button"
          data-testid="quick-health-scan-btn"
          onClick={() => void runScan()}
          disabled={scanning}
          className="inline-flex items-center gap-2 rounded-lg bg-sky-600 px-4 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-sky-700 disabled:cursor-not-allowed disabled:opacity-60"
        >
          {scanning ? <Loader2 className="h-4 w-4 animate-spin" /> : <HeartPulse className="h-4 w-4" />}
          {scanning ? "Đang quét hệ thống..." : "Quét sức khỏe nhanh"}
        </button>
      </div>

      {error && (
        <div className="flex items-center gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-sm text-amber-700 dark:text-amber-300">
          <AlertTriangle className="h-4 w-4" />
          Mất kết nối telemetry tạm thời: {error}
        </div>
      )}

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        <Card icon={<MemoryStick className="h-4 w-4 text-sky-500" />} title="Bộ nhớ RAM">
          <div className="mb-2 flex items-baseline justify-between">
            <span className="text-2xl font-bold tabular-nums text-primary">{fmt(ramPct, 1)}%</span>
            <span className="text-xs text-secondary">{fmt(snapshot.ram_total_mb)} MB</span>
          </div>
          <div className="mb-3 flex h-2.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-700">
            {ramSegments.map((s) => (
              <div
                key={s.label}
                className={s.color}
                style={{ width: `${(s.value / total) * 100}%` }}
                title={`${s.label}: ${fmt(s.value)} MB`}
              />
            ))}
          </div>
          <div className="space-y-1">
            <Stat label="In Use" value={`${fmt(snapshot.ram_in_use_mb)} MB`} accent="bg-sky-500" />
            <Stat label="Standby" value={`${fmt(snapshot.ram_standby_mb)} MB`} accent="bg-indigo-400" />
            <Stat label="Modified" value={`${fmt(snapshot.ram_modified_mb)} MB`} accent="bg-amber-500" />
            <Stat label="Available" value={`${fmt(snapshot.ram_available_mb)} MB`} accent="bg-emerald-400" />
          </div>
        </Card>

        <Card icon={<Cpu className="h-4 w-4 text-violet-500" />} title="Bộ xử lý CPU">
          <div className="mb-2 text-2xl font-bold tabular-nums text-primary">
            {fmt(snapshot.cpu_usage_pct, 1)}%
          </div>
          <div className="mb-3 h-2.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-700">
            <div
              className="h-full bg-violet-500 transition-all"
              style={{ width: `${Math.min(snapshot.cpu_usage_pct, 100)}%` }}
            />
          </div>
          <div className="space-y-1">
            <Stat label="Xung nhịp hiện tại" value={`${fmt(snapshot.cpu_freq_mhz)} MHz`} />
            <Stat label="Tiến trình chạy" value={fmt(snapshot.process_count)} />
          </div>
        </Card>

        <Card icon={<HardDrive className="h-4 w-4 text-teal-500" />} title="Ổ cứng & Disk I/O">
          <div className="space-y-2 pt-1">
            <Stat label="Tốc độ đọc" value={`${fmt(snapshot.disk_read_kbps)} KB/s`} accent="bg-teal-500" />
            <Stat label="Tốc độ ghi" value={`${fmt(snapshot.disk_write_kbps)} KB/s`} accent="bg-orange-500" />
            <Stat label="Ổ hệ thống còn trống" value={`${fmt(snapshot.system_drive_free_gb, 1)} GB`} />
          </div>
        </Card>

        <Card icon={<Monitor className="h-4 w-4 text-sky-500" />} title="Nguồn & Laptop">
          <div className="space-y-2 pt-1">
            <div className="flex items-center justify-between text-sm">
              <span className="flex items-center gap-2 text-secondary">
                {snapshot.is_charging ? (
                  <BatteryCharging className="h-4 w-4 text-emerald-500" />
                ) : (
                  <Battery className="h-4 w-4" />
                )}
                Pin
              </span>
              <span className="font-medium tabular-nums text-primary">
                {hasBattery
                  ? `${fmt(snapshot.battery_percent ?? 0)}%${snapshot.is_charging ? " (đang sạc)" : ""}`
                  : "Nguồn điện trực tiếp"}
              </span>
            </div>
            <div className="flex items-center justify-between text-sm">
              <span className="flex items-center gap-2 text-secondary">
                <Zap className="h-4 w-4 text-amber-500" />
                Power Plan
              </span>
              <span
                className="max-w-[60%] truncate font-medium text-primary"
                title={snapshot.power_plan_name}
              >
                {snapshot.power_plan_name || "Không xác định"}
              </span>
            </div>
          </div>
        </Card>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card icon={<Activity className="h-4 w-4 text-sky-500" />} title={`Biểu đồ RAM % (${HISTORY_SIZE}s gần nhất)`}>
          <SparklineChart data={ramHistory} max={100} color="#0ea5e9" height={76} label="Biểu đồ RAM" />
        </Card>
        <Card icon={<Activity className="h-4 w-4 text-violet-500" />} title={`Biểu đồ CPU % (${HISTORY_SIZE}s gần nhất)`}>
          <SparklineChart data={cpuHistory} max={100} color="#8b5cf6" height={76} label="Biểu đồ CPU" />
        </Card>
      </div>

      {health && (
        <section
          data-testid="health-report-card"
          className="rounded-xl border border-subtle bg-card p-5 shadow-sm"
        >
          <div className="flex flex-col gap-6 md:flex-row">
            <div className="flex flex-col items-center gap-3">
              <ScoreRing score={health.report.score} grade={health.report.grade} />
              <div className="text-center text-xs text-secondary">
                <div>
                  Rác có thể dọn: <b className="text-primary">{formatBytes(health.junk_bytes)}</b>
                </div>
                <div>
                  App khởi động đang bật: <b className="text-primary">{health.enabled_startup_count}</b>
                </div>
              </div>
            </div>
            <div className="grid flex-1 gap-4 md:grid-cols-2">
              <div>
                <h3 className="mb-2 flex items-center gap-2 text-sm font-semibold text-rose-500">
                  <AlertTriangle className="h-4 w-4" /> Vấn đề phát hiện
                </h3>
                {health.report.issues.length === 0 ? (
                  <p className="flex items-center gap-2 text-sm text-emerald-500">
                    <CheckCircle2 className="h-4 w-4" /> Hệ thống gọn gàng, không có điểm nghẽn lớn.
                  </p>
                ) : (
                  <ul className="list-disc space-y-1 pl-5 text-sm text-primary">
                    {health.report.issues.map((it, i) => (
                      <li key={i}>{it}</li>
                    ))}
                  </ul>
                )}
              </div>
              <div>
                <h3 className="mb-2 flex items-center gap-2 text-sm font-semibold text-sky-500">
                  <Lightbulb className="h-4 w-4" /> Khuyến nghị hành động
                </h3>
                {health.report.recommendations.length === 0 ? (
                  <p className="text-sm text-secondary">Không cần tinh chỉnh thêm.</p>
                ) : (
                  <ul className="list-disc space-y-1 pl-5 text-sm text-primary">
                    {health.report.recommendations.map((it, i) => (
                      <li key={i}>{it}</li>
                    ))}
                  </ul>
                )}
              </div>
              {onNavigate && (
                <div className="flex flex-wrap gap-2 md:col-span-2">
                  <button
                    type="button"
                    onClick={() => onNavigate("Cleaner")}
                    className="inline-flex items-center gap-2 rounded-lg border border-subtle bg-surface px-3 py-1.5 text-sm font-medium text-primary transition hover:bg-app"
                  >
                    <Trash2 className="h-4 w-4 text-sky-500" /> Mở Dọn rác & Cache
                  </button>
                  <button
                    type="button"
                    onClick={() => onNavigate("Memory")}
                    className="inline-flex items-center gap-2 rounded-lg border border-subtle bg-surface px-3 py-1.5 text-sm font-medium text-primary transition hover:bg-app"
                  >
                    <MemoryStick className="h-4 w-4 text-sky-500" /> Mở Bộ nhớ RAM
                  </button>
                </div>
              )}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}

export default DashboardPage;
