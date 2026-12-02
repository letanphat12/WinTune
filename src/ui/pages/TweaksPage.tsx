import { useCallback, useEffect, useState } from "react";
import { Briefcase, Check, Cpu, Gamepad2, Plus, RotateCcw, ShieldAlert, Trash2, Zap, type LucideIcon } from "lucide-react";
import { api } from "../api/tauriClient";
import { useToast } from "../context/ToastContext";
import { RiskBadge } from "../components/RiskBadge";
import { ConfirmModal } from "../components/ConfirmModal";
import { LoadingState, ErrorState } from "../components/StateView";
import type { AppGpuPreference, GpuPreferenceMode, PowerPlanInfo, TweakItem, TweakPreset } from "../types";

const GPU_MODE_OPTIONS: Array<{ value: GpuPreferenceMode; label: string }> = [
  { value: "HighPerformance", label: "Hiệu năng cao (GPU rời)" },
  { value: "PowerSaving", label: "Tiết kiệm pin (iGPU)" },
  { value: "SystemDefault", label: "Mặc định Windows" },
];

const PRESETS: Array<{
  id: TweakPreset;
  title: string;
  description: string;
  icon: LucideIcon;
  risk: "Safe" | "Moderate";
}> = [
  {
    id: "OfficeSmooth",
    title: "Laptop Văn Phòng (Mượt + Mát)",
    description: "Balanced Power Plan, tắt ứng dụng chạy nền & trong suốt thừa để mượt và tiết kiệm pin.",
    icon: Briefcase,
    risk: "Safe",
  },
  {
    id: "GamingHeavy",
    title: "Gaming / Đa nhiệm nặng",
    description: "High/Ultimate Performance, tắt Game DVR, giảm animation và bật HAGS (nếu hỗ trợ).",
    icon: Gamepad2,
    risk: "Moderate",
  },
  {
    id: "WindowsDefault",
    title: "Mặc định Windows",
    description: "Khôi phục toàn bộ Power Plan và 7 tinh chỉnh về trạng thái mặc định của Windows.",
    icon: RotateCcw,
    risk: "Safe",
  },
];

type PendingAction =
  | { kind: "preset"; preset: TweakPreset }
  | { kind: "tweak"; tweak: TweakItem; enable: boolean };

function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

export function TweaksPage() {
  const { showToast } = useToast();
  const [plans, setPlans] = useState<PowerPlanInfo[]>([]);
  const [tweaks, setTweaks] = useState<TweakItem[]>([]);
  const [gpuPrefs, setGpuPrefs] = useState<AppGpuPreference[]>([]);
  const [newExePath, setNewExePath] = useState("");
  const [newGpuMode, setNewGpuMode] = useState<GpuPreferenceMode>("HighPerformance");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [pending, setPending] = useState<PendingAction | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [p, t, g] = await Promise.all([
        api.listPowerPlans(),
        api.listTweaks(),
        api.listAppGpuPreferences(),
      ]);
      setPlans(p);
      setTweaks(t);
      setGpuPrefs(g);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const selectPlan = async (plan: PowerPlanInfo) => {
    if (plan.is_active) return;
    setBusy(`plan-${plan.guid}`);
    try {
      await api.setPowerPlan(plan.guid);
      setPlans((prev) => prev.map((p) => ({ ...p, is_active: p.guid === plan.guid })));
      showToast("success", "Đã đổi Power Plan", plan.name);
    } catch (e) {
      showToast("error", "Không thể đổi Power Plan", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  const runTweak = async (tweak: TweakItem, enable: boolean, createRestorePoint: boolean) => {
    setBusy(`tweak-${tweak.id}`);
    try {
      const action = await api.applySingleTweak(tweak.id, enable, createRestorePoint);
      showToast("success", `${enable ? "Đã bật" : "Đã tắt"}: ${tweak.name}`, action.description);
      if (tweak.requires_reboot) {
        showToast("info", "Cần khởi động lại", "Thay đổi HAGS sẽ có hiệu lực sau khi khởi động lại Windows.");
      }
      setTweaks(await api.listTweaks());
    } catch (e) {
      showToast("error", "Áp dụng tinh chỉnh thất bại", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  const onToggle = (tweak: TweakItem) => {
    const enable = !tweak.applied;
    if (tweak.risk_level === "Safe") {
      void runTweak(tweak, enable, false);
    } else {
      setPending({ kind: "tweak", tweak, enable });
    }
  };

  const onConfirm = async (createRestorePoint: boolean) => {
    const action = pending;
    setPending(null);
    if (!action) return;
    if (action.kind === "tweak") {
      await runTweak(action.tweak, action.enable, createRestorePoint);
      return;
    }
    setBusy(`preset-${action.preset}`);
    try {
      const res = await api.applyTweakPreset(action.preset, createRestorePoint);
      const title = PRESETS.find((p) => p.id === action.preset)?.title ?? action.preset;
      const { succeeded, failed, skipped, cancelled } = res.summary;
      showToast(
        failed > 0 ? "warning" : "success",
        `Đã áp dụng: ${title}`,
        `Thành công ${succeeded}, lỗi ${failed}, bỏ qua ${skipped}${cancelled ? ", đã hủy" : ""}.`,
      );
      if (res.session.restore_point_warning) {
        showToast("warning", "Cảnh báo Restore Point", res.session.restore_point_warning);
      }
      const [p, t] = await Promise.all([api.listPowerPlans(), api.listTweaks()]);
      setPlans(p);
      setTweaks(t);
    } catch (e) {
      showToast("error", "Áp dụng preset thất bại", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  const saveGpuPref = async (exePath: string, mode: GpuPreferenceMode, clearInput = false) => {
    setBusy(`gpu-${exePath}`);
    try {
      const action = await api.setAppGpuPreference(exePath, mode);
      showToast("success", "Đã cập nhật ưu tiên GPU", action.description);
      if (clearInput) setNewExePath("");
      setGpuPrefs(await api.listAppGpuPreferences());
    } catch (e) {
      showToast("error", "Không thể lưu cấu hình GPU", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  const deleteGpuPref = async (exePath: string) => {
    setBusy(`gpu-del-${exePath}`);
    try {
      const action = await api.removeAppGpuPreference(exePath);
      showToast("success", "Đã xóa cấu hình GPU", action.description);
      setGpuPrefs(await api.listAppGpuPreferences());
    } catch (e) {
      showToast("error", "Không thể xóa cấu hình GPU", errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  if (loading) return <LoadingState message="Đang tải Power Plans và danh mục tinh chỉnh..." />;
  if (error) {
    return (
      <ErrorState
        title="Không đọc được cấu hình Power & Registry"
        message={error}
        onRetry={() => void load()}
      />
    );
  }

  const pendingPreset =
    pending?.kind === "preset" ? PRESETS.find((p) => p.id === pending.preset) : undefined;

  return (
    <div className="space-y-8">
      <header>
        <h1 className="text-2xl font-semibold text-primary">Tối ưu Độ mượt &amp; Power Plan</h1>
        <p className="text-sm text-secondary">
          Mọi thay đổi Registry và Power Plan đều được sao lưu và hoàn tác 1 chạm trong An toàn &amp; Khôi phục.
        </p>
      </header>

      <section className="space-y-3">
        <h2 className="flex items-center gap-2 text-lg font-semibold text-primary">
          <Zap size={18} className="text-amber-500" /> Chế độ nguồn (Power Plan)
        </h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {plans.map((plan) => (
            <button
              key={plan.guid}
              type="button"
              disabled={busy !== null}
              onClick={() => void selectPlan(plan)}
              className={`flex items-center justify-between rounded-xl border p-4 text-left transition disabled:opacity-60 ${
                plan.is_active
                  ? "border-sky-500 bg-card ring-1 ring-sky-500/30"
                  : "border-subtle bg-card hover:border-sky-500/50"
              }`}
            >
              <div className="min-w-0">
                <div className="font-medium text-primary">{plan.name}</div>
                <div className="truncate font-mono text-xs text-secondary">{plan.guid}</div>
              </div>
              {plan.is_active && (
                <span className="inline-flex shrink-0 items-center gap-1 text-xs font-semibold text-sky-500">
                  <Check size={14} /> Đang dùng
                </span>
              )}
            </button>
          ))}
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="text-lg font-semibold text-primary">Bộ Preset 1 chạm cho Laptop</h2>
        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          {PRESETS.map(({ id, title, description, icon: Icon, risk }) => (
            <button
              key={id}
              type="button"
              data-testid={`preset-${id}`}
              disabled={busy !== null}
              onClick={() => setPending({ kind: "preset", preset: id })}
              className="flex flex-col gap-3 rounded-xl border border-subtle bg-card p-5 text-left shadow-sm transition hover:border-sky-500 disabled:opacity-60"
            >
              <div className="flex items-center justify-between">
                <Icon size={24} className="text-sky-500" />
                <RiskBadge level={risk} />
              </div>
              <div className="font-semibold text-primary">{title}</div>
              <p className="text-xs leading-relaxed text-secondary">{description}</p>
              {busy === `preset-${id}` && <span className="text-xs text-sky-500">Đang áp dụng...</span>}
            </button>
          ))}
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="text-lg font-semibold text-primary">Tinh chỉnh chi tiết</h2>
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {tweaks.map((t) => (
            <div
              key={t.id}
              className="flex items-start justify-between gap-4 rounded-xl border border-subtle bg-card p-4 shadow-sm"
            >
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-medium text-primary">{t.name}</span>
                  <RiskBadge level={t.risk_level} />
                  {t.requires_admin && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-xs text-amber-600 dark:text-amber-300">
                      <ShieldAlert size={12} /> Admin
                    </span>
                  )}
                  {t.requires_reboot && (
                    <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-xs text-sky-500">
                      Cần khởi động lại
                    </span>
                  )}
                </div>
                <p className="mt-1 text-xs text-secondary">{t.description}</p>
                <p className="mt-1 truncate font-mono text-[11px] text-secondary/80">
                  {t.registry_key}\{t.value_name}
                </p>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={t.applied}
                aria-label={`${t.applied ? "Tắt" : "Bật"} ${t.name}`}
                disabled={busy !== null}
                onClick={() => onToggle(t)}
                className={`relative h-6 w-11 shrink-0 rounded-full transition disabled:opacity-60 ${
                  t.applied ? "bg-sky-600" : "bg-slate-400/50 dark:bg-slate-600"
                }`}
              >
                <span
                  className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all ${
                    t.applied ? "left-[22px]" : "left-0.5"
                  }`}
                />
              </button>
            </div>
          ))}
        </div>
      </section>

      <section className="space-y-4">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold text-primary">
            <Cpu size={18} className="text-sky-500" /> Ưu tiên GPU theo ứng dụng (Laptop 2 GPU)
          </h2>
          <p className="text-xs text-secondary">
            Ghi trực tiếp cấu hình DirectX UserGpuPreferences (HKCU) để ép game/phần mềm chạy GPU rời (High Performance) hoặc iGPU tiết kiệm pin.
          </p>
        </div>
        <div className="rounded-xl border border-subtle bg-card p-4 shadow-sm space-y-4">
          <div className="flex flex-col gap-3 md:flex-row">
            <input
              type="text"
              data-testid="gpu-exe-input"
              value={newExePath}
              onChange={(e) => setNewExePath(e.target.value)}
              placeholder="Đường dẫn file .exe (vd: C:\Games\Cyberpunk2077.exe)"
              aria-label="Đường dẫn file exe"
              className="flex-1 rounded-lg border border-subtle bg-app px-3 py-2 text-sm text-primary focus:border-sky-500 focus:outline-none"
            />
            <select
              value={newGpuMode}
              onChange={(e) => setNewGpuMode(e.target.value as GpuPreferenceMode)}
              aria-label="Chế độ GPU"
              className="rounded-lg border border-subtle bg-app px-3 py-2 text-sm text-primary focus:border-sky-500 focus:outline-none"
            >
              {GPU_MODE_OPTIONS.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </select>
            <button
              type="button"
              data-testid="gpu-add-btn"
              disabled={busy !== null || !newExePath.trim()}
              onClick={() => void saveGpuPref(newExePath, newGpuMode, true)}
              className="inline-flex items-center justify-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-semibold text-white transition hover:bg-sky-700 disabled:opacity-50"
            >
              <Plus size={16} /> Thêm / Áp dụng
            </button>
          </div>

          {gpuPrefs.length === 0 ? (
            <p className="text-xs text-secondary">
              Chưa có ứng dụng nào được cấu hình riêng trong DirectX UserGpuPreferences.
            </p>
          ) : (
            <ul className="divide-y divide-subtle/70">
              {gpuPrefs.map((g) => (
                <li key={g.exe_path} className="flex flex-wrap items-center justify-between gap-3 py-2.5">
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-medium text-sm text-primary">
                      {g.exe_path.split(/[/\\]/).pop() ?? g.exe_path}
                    </div>
                    <div className="truncate font-mono text-[11px] text-secondary" title={g.exe_path}>
                      {g.exe_path}
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <select
                      value={g.preference}
                      disabled={busy !== null}
                      onChange={(e) => void saveGpuPref(g.exe_path, e.target.value as GpuPreferenceMode)}
                      className="rounded-lg border border-subtle bg-app px-2.5 py-1.5 text-xs font-medium text-primary focus:border-sky-500 focus:outline-none disabled:opacity-50"
                    >
                      {GPU_MODE_OPTIONS.map((o) => (
                        <option key={o.value} value={o.value}>
                          {o.label}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      disabled={busy !== null}
                      onClick={() => void deleteGpuPref(g.exe_path)}
                      aria-label={`Xóa cấu hình GPU của ${g.exe_path}`}
                      className="rounded-lg border border-subtle bg-app p-1.5 text-secondary transition hover:border-rose-500 hover:text-rose-500 disabled:opacity-50"
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>

      <ConfirmModal
        open={pending !== null}
        title={
          pending?.kind === "preset"
            ? `Áp dụng "${pendingPreset?.title ?? ""}"`
            : `${pending?.kind === "tweak" && pending.enable ? "Bật" : "Tắt"} tinh chỉnh`
        }
        description={
          pending?.kind === "preset"
            ? `${pendingPreset?.description ?? ""} Toàn bộ thay đổi được ghi thành 1 phiên để có thể hoàn tác.`
            : pending?.kind === "tweak"
              ? `${pending.tweak.name}: ${pending.tweak.description}${
                  pending.tweak.requires_reboot ? " (Cần khởi động lại để có hiệu lực.)" : ""
                }`
              : ""
        }
        riskLevel={pending?.kind === "tweak" ? pending.tweak.risk_level : pendingPreset?.risk ?? "Safe"}
        confirmLabel="Áp dụng"
        showRestorePointToggle
        onConfirm={(createRestorePoint) => void onConfirm(createRestorePoint)}
        onCancel={() => setPending(null)}
      />
    </div>
  );
}

export default TweaksPage;
