import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { Cog, Loader2, Power, RefreshCw, Rocket, Search, ShieldAlert } from "lucide-react";
import { api } from "../api/tauriClient";
import { useToast } from "../context/ToastContext";
import { RiskBadge } from "../components/RiskBadge";
import { ConfirmModal } from "../components/ConfirmModal";
import { LoadingState, EmptyState, ErrorState } from "../components/StateView";
import type { ServiceItem, StartupItem } from "../types";

type Tab = "startup" | "services";
type RiskLevel = StartupItem["risk_level"];
type RiskFilter = "All" | "Safe" | "Moderate" | "Advanced";
type SettableMode = Exclude<ServiceItem["start_mode"], "Unknown">;

const RISK_FILTERS: { value: RiskFilter; label: string }[] = [
  { value: "All", label: "Tất cả" },
  { value: "Safe", label: "An toàn" },
  { value: "Moderate", label: "Trung bình" },
  { value: "Advanced", label: "Nâng cao" },
];

const SOURCE_LABEL: Record<StartupItem["source"], string> = {
  RegistryHkcu: "HKCU",
  RegistryHklm: "HKLM",
  StartupFolder: "Folder",
  ScheduledTask: "Task",
};

const STATUS_LABEL: Record<ServiceItem["status"], { label: string; cls: string }> = {
  Running: { label: "Đang chạy", cls: "bg-emerald-500/15 text-emerald-600 dark:text-emerald-300" },
  Stopped: { label: "Đã dừng", cls: "bg-slate-500/15 text-secondary" },
  Paused: { label: "Tạm dừng", cls: "bg-amber-500/15 text-amber-600 dark:text-amber-300" },
  Pending: { label: "Đang xử lý", cls: "bg-sky-500/15 text-sky-600 dark:text-sky-300" },
  Unknown: { label: "Không rõ", cls: "bg-slate-500/10 text-secondary" },
};

const MODE_OPTIONS: SettableMode[] = ["Automatic", "Manual", "Disabled"];

type PendingAction =
  | { kind: "startup"; item: StartupItem; enabled: boolean }
  | { kind: "service"; svc: ServiceItem; mode: SettableMode };

function errMsg(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

function matchesRisk(level: RiskLevel, filter: RiskFilter): boolean {
  return filter === "All" || level === filter;
}

export function StartupServicesPage() {
  const { showToast } = useToast();
  const [tab, setTab] = useState<Tab>("startup");
  const [query, setQuery] = useState("");
  const [riskFilter, setRiskFilter] = useState<RiskFilter>("All");

  const [startupItems, setStartupItems] = useState<StartupItem[] | null>(null);
  const [startupLoading, setStartupLoading] = useState(false);
  const [startupError, setStartupError] = useState<string | null>(null);

  const [services, setServices] = useState<ServiceItem[] | null>(null);
  const [servicesLoading, setServicesLoading] = useState(false);
  const [servicesError, setServicesError] = useState<string | null>(null);

  const [busyId, setBusyId] = useState<string | null>(null);
  const [pending, setPending] = useState<PendingAction | null>(null);
  const [confirming, setConfirming] = useState(false);

  const loadStartup = useCallback(async () => {
    setStartupLoading(true);
    setStartupError(null);
    try {
      setStartupItems(await api.listStartupItems());
    } catch (e) {
      setStartupError(errMsg(e));
    } finally {
      setStartupLoading(false);
    }
  }, []);

  const loadServices = useCallback(async () => {
    setServicesLoading(true);
    setServicesError(null);
    try {
      setServices(await api.listServices());
    } catch (e) {
      setServicesError(errMsg(e));
    } finally {
      setServicesLoading(false);
    }
  }, []);

  useEffect(() => {
    if (tab === "startup" && startupItems === null && !startupLoading && !startupError) {
      void loadStartup();
    }
    if (tab === "services" && services === null && !servicesLoading && !servicesError) {
      void loadServices();
    }
  }, [tab, startupItems, startupLoading, startupError, services, servicesLoading, servicesError, loadStartup, loadServices]);

  const q = query.trim().toLowerCase();

  const filteredStartup = useMemo(
    () =>
      (startupItems ?? []).filter(
        (it) =>
          matchesRisk(it.risk_level, riskFilter) &&
          (q === "" ||
            it.name.toLowerCase().includes(q) ||
            it.command.toLowerCase().includes(q) ||
            it.location.toLowerCase().includes(q)),
      ),
    [startupItems, riskFilter, q],
  );

  const filteredServices = useMemo(
    () =>
      (services ?? []).filter(
        (s) =>
          matchesRisk(s.risk_level, riskFilter) &&
          (q === "" ||
            s.name.toLowerCase().includes(q) ||
            s.display_name.toLowerCase().includes(q) ||
            s.description.toLowerCase().includes(q)),
      ),
    [services, riskFilter, q],
  );

  const executeStartupToggle = async (item: StartupItem, enabled: boolean, createRp: boolean) => {
    setBusyId(item.id);
    try {
      await api.toggleStartupItem(item.id, enabled, createRp);
      setStartupItems((list) =>
        list ? list.map((x) => (x.id === item.id ? { ...x, enabled } : x)) : list,
      );
      showToast(
        "success",
        enabled ? "Đã bật mục khởi động" : "Đã tắt mục khởi động",
        `${item.name} đã được ghi nhận vào lịch sử an toàn.`,
      );
    } catch (e) {
      showToast("error", `Không thể thay đổi ${item.name}`, errMsg(e));
    } finally {
      setBusyId(null);
    }
  };

  const executeServiceMode = async (svc: ServiceItem, mode: SettableMode, createRp: boolean) => {
    if (svc.protected) {
      showToast("warning", "Dịch vụ được bảo vệ cứng", `Không thể thay đổi ${svc.display_name}.`);
      return;
    }
    setBusyId(svc.name);
    try {
      await api.setServiceMode(svc.name, mode, createRp);
      setServices((list) =>
        list ? list.map((x) => (x.name === svc.name ? { ...x, start_mode: mode } : x)) : list,
      );
      showToast("success", "Đã cập nhật dịch vụ", `${svc.display_name} → ${mode}`);
    } catch (e) {
      showToast("error", `Không thể đổi chế độ ${svc.display_name}`, errMsg(e));
    } finally {
      setBusyId(null);
    }
  };

  const requestStartupToggle = (item: StartupItem) => {
    const enabled = !item.enabled;
    if (item.risk_level === "Safe") {
      void executeStartupToggle(item, enabled, false);
      return;
    }
    setPending({ kind: "startup", item, enabled });
  };

  const requestServiceMode = (svc: ServiceItem, mode: SettableMode) => {
    if (svc.protected || mode === svc.start_mode) return;
    setPending({ kind: "service", svc, mode });
  };

  const handleConfirm = async (createRp: boolean) => {
    if (!pending) return;
    setConfirming(true);
    try {
      if (pending.kind === "startup") {
        await executeStartupToggle(pending.item, pending.enabled, createRp);
      } else {
        await executeServiceMode(pending.svc, pending.mode, createRp);
      }
    } finally {
      setConfirming(false);
      setPending(null);
    }
  };

  const modalProps = (() => {
    if (!pending) return null;
    if (pending.kind === "startup") {
      return {
        title: `${pending.enabled ? "Bật" : "Tắt"} khởi động: ${pending.item.name}`,
        description: `${pending.item.impact_note} Lệnh: ${pending.item.command}`,
        riskLevel: pending.item.risk_level,
        confirmLabel: pending.enabled ? "Bật" : "Tắt",
      };
    }
    return {
      title: `Đổi chế độ dịch vụ: ${pending.svc.display_name}`,
      description: `${pending.svc.start_mode} → ${pending.mode}. ${pending.svc.description}`,
      riskLevel: pending.svc.risk_level,
      confirmLabel: "Áp dụng",
    };
  })();

  const refresh = () => {
    if (tab === "startup") void loadStartup();
    else void loadServices();
  };
  const refreshing = tab === "startup" ? startupLoading : servicesLoading;

  const renderStartup = () => {
    if (startupError) {
      return (
        <ErrorState
          title="Không đọc được danh sách khởi động"
          message={startupError}
          onRetry={() => void loadStartup()}
        />
      );
    }
    if (startupItems === null) return <LoadingState message="Đang quét Registry, Startup Folder & Task Scheduler..." />;
    if (filteredStartup.length === 0) {
      return (
        <EmptyState
          title="Không có mục khởi động khớp bộ lọc"
          description={
            startupItems.length === 0
              ? "Không tìm thấy ứng dụng nào khởi động cùng Windows."
              : "Thử thay đổi từ khóa tìm kiếm hoặc bộ lọc mức độ rủi ro."
          }
        />
      );
    }
    return (
      <ul className="divide-y divide-subtle/70">
        {filteredStartup.map((it) => {
          const busy = busyId === it.id;
          return (
            <li key={it.id} className="flex items-center gap-4 py-3">
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="truncate font-medium text-primary">{it.name}</span>
                  <span
                    className="rounded bg-app px-1.5 py-0.5 text-[11px] font-semibold text-secondary"
                    title={it.location}
                  >
                    {SOURCE_LABEL[it.source]}
                  </span>
                  <RiskBadge level={it.risk_level} />
                </div>
                <p className="mt-0.5 text-xs text-secondary">{it.impact_note}</p>
                <p className="mt-0.5 truncate font-mono text-[11px] text-secondary/80" title={it.command}>
                  {it.command}
                </p>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={it.enabled}
                aria-label={`${it.enabled ? "Tắt" : "Bật"} ${it.name}`}
                disabled={busy || busyId !== null}
                onClick={() => requestStartupToggle(it)}
                className={`relative h-6 w-11 shrink-0 rounded-full transition disabled:opacity-60 ${
                  it.enabled ? "bg-sky-600" : "bg-slate-400/50 dark:bg-slate-600"
                }`}
              >
                <span
                  className={`absolute top-0.5 flex h-5 w-5 items-center justify-center rounded-full bg-white shadow transition-all ${
                    it.enabled ? "left-[22px]" : "left-0.5"
                  }`}
                >
                  {busy && <Loader2 className="h-3 w-3 animate-spin text-slate-500" />}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    );
  };

  const renderServices = () => {
    if (servicesError) {
      return (
        <ErrorState
          title="Không đọc được danh sách dịch vụ"
          message={servicesError}
          onRetry={() => void loadServices()}
        />
      );
    }
    if (services === null) return <LoadingState message="Đang tải danh sách Windows Services..." />;
    if (filteredServices.length === 0) {
      return (
        <EmptyState
          title="Không có dịch vụ khớp bộ lọc"
          description={
            services.length === 0
              ? "Không đọc được dịch vụ Windows nào."
              : "Thử thay đổi từ khóa tìm kiếm hoặc bộ lọc."
          }
        />
      );
    }
    return (
      <div className="overflow-x-auto">
        <table className="w-full text-left text-sm">
          <thead className="border-b border-subtle text-xs uppercase text-secondary">
            <tr>
              <th className="py-2 pr-3">Dịch vụ</th>
              <th className="py-2 pr-3">Trạng thái</th>
              <th className="py-2 pr-3">Rủi ro</th>
              <th className="py-2">Kiểu khởi động</th>
            </tr>
          </thead>
          <tbody>
            {filteredServices.map((s) => {
              const status = STATUS_LABEL[s.status];
              const busy = busyId === s.name;
              return (
                <tr key={s.name} className="border-b border-subtle/60 last:border-0 hover:bg-app/50">
                  <td className="max-w-md py-2.5 pr-3">
                    <div className="flex items-center gap-2">
                      <span className="truncate font-medium text-primary" title={s.display_name}>
                        {s.display_name}
                      </span>
                      {s.protected && (
                        <span className="inline-flex shrink-0 items-center gap-1 rounded-full bg-rose-500/15 px-2 py-0.5 text-[11px] font-semibold text-rose-600 dark:text-rose-300">
                          <ShieldAlert className="h-3 w-3" /> Bảo vệ cứng
                        </span>
                      )}
                    </div>
                    <div className="truncate font-mono text-[11px] text-secondary">{s.name}</div>
                    {s.description && (
                      <div className="line-clamp-1 text-xs text-secondary" title={s.description}>
                        {s.description}
                      </div>
                    )}
                  </td>
                  <td className="py-2.5 pr-3">
                    <span className={`rounded-full px-2 py-0.5 text-xs font-medium ${status.cls}`}>
                      {status.label}
                    </span>
                  </td>
                  <td className="py-2.5 pr-3">
                    <RiskBadge level={s.risk_level} />
                  </td>
                  <td className="py-2.5">
                    <div className="flex items-center gap-2">
                      <select
                        value={s.start_mode}
                        disabled={s.protected || busyId !== null}
                        onChange={(e) => requestServiceMode(s, e.target.value as SettableMode)}
                        title={s.protected ? "Dịch vụ bảo mật/hệ thống cốt lõi – không thể thay đổi" : undefined}
                        className="rounded-lg border border-subtle bg-app px-2.5 py-1 text-sm text-primary focus:border-sky-500 focus:outline-none disabled:cursor-not-allowed disabled:opacity-50"
                      >
                        {s.start_mode === "Unknown" && (
                          <option value="Unknown" disabled>
                            Unknown
                          </option>
                        )}
                        {MODE_OPTIONS.map((m) => (
                          <option key={m} value={m}>
                            {m}
                          </option>
                        ))}
                      </select>
                      {busy && <Loader2 className="h-4 w-4 animate-spin text-secondary" />}
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    );
  };

  const tabBtn = (value: Tab, label: string, icon: ReactNode) => (
    <button
      type="button"
      role="tab"
      data-testid={`tab-${value}`}
      aria-selected={tab === value}
      onClick={() => setTab(value)}
      className={`inline-flex items-center gap-2 border-b-2 px-4 py-2 text-sm font-medium transition ${
        tab === value ? "border-sky-500 text-sky-500" : "border-transparent text-secondary hover:text-primary"
      }`}
    >
      {icon}
      {label}
    </button>
  );

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-2xl font-semibold text-primary">Khởi động &amp; Dịch vụ</h1>
        <p className="text-sm text-secondary">
          Tối ưu ứng dụng khởi động từ Registry/Task Scheduler và các Windows Services không thiết yếu.
        </p>
      </div>

      <div role="tablist" className="flex border-b border-subtle">
        {tabBtn("startup", "Khởi động cùng Windows", <Rocket className="h-4 w-4" />)}
        {tabBtn("services", "Dịch vụ Windows", <Cog className="h-4 w-4" />)}
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <div className="relative min-w-[16rem] flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-secondary" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={tab === "startup" ? "Tìm theo tên, lệnh, vị trí..." : "Tìm theo tên dịch vụ, mô tả..."}
            className="w-full rounded-lg border border-subtle bg-card py-2 pl-9 pr-3 text-sm text-primary focus:border-sky-500 focus:outline-none"
          />
        </div>
        <div className="inline-flex overflow-hidden rounded-lg border border-subtle">
          {RISK_FILTERS.map((f) => (
            <button
              key={f.value}
              type="button"
              onClick={() => setRiskFilter(f.value)}
              className={`px-3 py-1.5 text-sm transition ${
                riskFilter === f.value ? "bg-sky-600 text-white" : "bg-card text-secondary hover:text-primary"
              }`}
            >
              {f.label}
            </button>
          ))}
        </div>
        <button
          type="button"
          onClick={refresh}
          disabled={refreshing}
          className="inline-flex items-center gap-2 rounded-lg border border-subtle bg-card px-3 py-1.5 text-sm text-secondary transition hover:text-primary disabled:opacity-50"
        >
          <RefreshCw className={`h-4 w-4 ${refreshing ? "animate-spin" : ""}`} /> Làm mới
        </button>
      </div>

      <section className="rounded-xl border border-subtle bg-card p-4 shadow-sm">
        {tab === "startup" && startupItems && (
          <div className="mb-2 flex items-center gap-2 text-xs text-secondary">
            <Power className="h-3.5 w-3.5" />
            {startupItems.filter((x) => x.enabled).length}/{startupItems.length} mục đang bật
          </div>
        )}
        {tab === "startup" ? renderStartup() : renderServices()}
      </section>

      <ConfirmModal
        open={pending !== null}
        title={modalProps?.title ?? ""}
        description={modalProps?.description ?? ""}
        riskLevel={modalProps?.riskLevel}
        showRestorePointToggle
        confirmLabel={modalProps?.confirmLabel}
        loading={confirming}
        onConfirm={(createRp) => void handleConfirm(createRp)}
        onCancel={() => {
          if (!confirming) setPending(null);
        }}
      />
    </div>
  );
}

export default StartupServicesPage;
