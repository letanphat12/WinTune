import type { ReactElement } from "react";
import {
  LayoutDashboard,
  MemoryStick,
  Rocket,
  Trash2,
  SlidersHorizontal,
  ShieldCheck,
  Sun,
  Moon,
  ShieldAlert,
  Shield,
  Loader2,
  Gauge,
  type LucideIcon,
} from "lucide-react";
import type { ModuleId, UacStatus } from "../types";
import { useTheme } from "../context/ThemeContext";

interface NavItem {
  id: ModuleId;
  label: string;
  icon: LucideIcon;
}

const NAV_ITEMS: readonly NavItem[] = [
  { id: "Dashboard", label: "Tổng quan", icon: LayoutDashboard },
  { id: "Memory", label: "Bộ nhớ RAM", icon: MemoryStick },
  { id: "StartupServices", label: "Khởi động & Dịch vụ", icon: Rocket },
  { id: "Cleaner", label: "Dọn rác & Cache", icon: Trash2 },
  { id: "Tweaks", label: "Tối ưu & Power", icon: SlidersHorizontal },
  { id: "Safety", label: "An toàn & Khôi phục", icon: ShieldCheck },
];

export interface SidebarProps {
  activeModule: ModuleId;
  onNavigate: (id: ModuleId) => void;
  uacStatus: UacStatus | null;
  onRequestElevation?: () => void;
  elevating?: boolean;
}

export function Sidebar({
  activeModule,
  onNavigate,
  uacStatus,
  onRequestElevation,
  elevating = false,
}: SidebarProps): ReactElement {
  const { theme, toggleTheme } = useTheme();
  const isDark = theme === "dark";
  const isAdmin = uacStatus?.is_admin ?? false;

  return (
    <aside
      className="flex h-full w-[220px] shrink-0 flex-col border-r border-subtle bg-surface"
      aria-label="Điều hướng chính"
    >
      <div className="flex items-center gap-2.5 px-4 pb-4 pt-5">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-sky-500 to-blue-600 text-white shadow-md shadow-sky-500/25">
          <Gauge className="h-5 w-5" aria-hidden="true" />
        </div>
        <div className="leading-tight">
          <p className="text-sm font-semibold text-primary">WinTune Studio</p>
          <p className="text-[11px] text-secondary">Tối ưu Windows an toàn</p>
        </div>
      </div>

      <nav className="flex-1 space-y-1 overflow-y-auto px-3 py-2">
        {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
          const active = id === activeModule;
          return (
            <button
              key={id}
              type="button"
              data-testid={`nav-${id}`}
              onClick={() => onNavigate(id)}
              aria-current={active ? "page" : undefined}
              className={[
                "group flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-[13px] font-medium transition-colors duration-150",
                "focus:outline-none focus-visible:ring-2 focus-visible:ring-sky-500",
                active
                  ? "bg-sky-500/15 text-sky-600 dark:text-sky-300"
                  : "text-secondary hover:bg-slate-200/60 hover:text-primary dark:hover:bg-slate-800/70",
              ].join(" ")}
            >
              <Icon
                className={[
                  "h-4 w-4 shrink-0 transition-colors",
                  active ? "text-sky-600 dark:text-sky-400" : "text-secondary group-hover:text-primary",
                ].join(" ")}
                aria-hidden="true"
              />
              <span className="truncate">{label}</span>
            </button>
          );
        })}
      </nav>

      <div className="space-y-3 border-t border-subtle p-3">
        {isAdmin ? (
          <div
            data-testid="uac-badge"
            className="flex items-center gap-2 rounded-lg bg-emerald-500/10 px-3 py-2 text-xs font-medium text-emerald-700 dark:text-emerald-300"
          >
            <ShieldCheck className="h-4 w-4 shrink-0" aria-hidden="true" />
            <span>Administrator</span>
          </div>
        ) : (
          <div
            data-testid="uac-badge"
            className="space-y-2 rounded-lg bg-amber-500/10 px-3 py-2.5 text-xs text-amber-800 dark:text-amber-300"
          >
            <div className="flex items-center gap-2 font-semibold">
              <ShieldAlert className="h-4 w-4 shrink-0" aria-hidden="true" />
              <span>{uacStatus?.mode_label ?? "Standard User"}</span>
            </div>
            <p className="text-[11px] leading-snug opacity-90">
              Một số tính năng hệ thống cần quyền Admin.
            </p>
            {onRequestElevation && (uacStatus?.can_elevate ?? true) && (
              <button
                type="button"
                data-testid="elevate-button"
                onClick={onRequestElevation}
                disabled={elevating}
                className="flex w-full items-center justify-center gap-1.5 rounded-md bg-amber-500 px-2 py-1.5 text-[11px] font-semibold text-white transition hover:bg-amber-600 disabled:cursor-not-allowed disabled:opacity-60"
              >
                {elevating ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <Shield className="h-3.5 w-3.5" aria-hidden="true" />
                )}
                Chạy với quyền Admin
              </button>
            )}
          </div>
        )}

        <button
          type="button"
          data-testid="theme-toggle"
          onClick={toggleTheme}
          aria-label={isDark ? "Chuyển sang giao diện sáng" : "Chuyển sang giao diện tối"}
          className="flex w-full items-center justify-between rounded-lg px-3 py-2 text-xs font-medium text-secondary transition hover:bg-slate-200/60 hover:text-primary dark:hover:bg-slate-800/70"
        >
          <span>{isDark ? "Chế độ Tối" : "Chế độ Sáng"}</span>
          <span className="relative flex h-5 w-9 items-center rounded-full bg-slate-300 transition-colors dark:bg-slate-700">
            <span
              className={[
                "absolute flex h-4 w-4 items-center justify-center rounded-full bg-white shadow transition-transform duration-200",
                isDark ? "translate-x-[18px]" : "translate-x-0.5",
              ].join(" ")}
            >
              {isDark ? (
                <Moon className="h-2.5 w-2.5 text-indigo-600" aria-hidden="true" />
              ) : (
                <Sun className="h-2.5 w-2.5 text-amber-500" aria-hidden="true" />
              )}
            </span>
          </span>
        </button>
      </div>
    </aside>
  );
}
