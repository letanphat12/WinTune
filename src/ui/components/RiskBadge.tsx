import type { ReactElement } from "react";
import { ShieldCheck, AlertTriangle, ShieldAlert, type LucideIcon } from "lucide-react";
import type { RiskLevel } from "../types";

interface RiskStyle {
  label: string;
  className: string;
  icon: LucideIcon;
}

const RISK_STYLES: Record<RiskLevel, RiskStyle> = {
  Safe: {
    label: "An toàn",
    className:
      "bg-emerald-500/10 text-emerald-700 ring-emerald-500/25 dark:text-emerald-300",
    icon: ShieldCheck,
  },
  Moderate: {
    label: "Trung bình",
    className:
      "bg-amber-500/10 text-amber-700 ring-amber-500/25 dark:text-amber-300",
    icon: AlertTriangle,
  },
  Advanced: {
    label: "Nâng cao",
    className:
      "bg-rose-500/10 text-rose-700 ring-rose-500/25 dark:text-rose-300",
    icon: ShieldAlert,
  },
};

export function RiskBadge({ level }: { level: RiskLevel }): ReactElement {
  const { label, className, icon: Icon } = RISK_STYLES[level];
  return (
    <span
      data-testid={`risk-badge-${level}`}
      title={`Mức độ rủi ro: ${label}`}
      className={`inline-flex items-center gap-1 whitespace-nowrap rounded-full px-2 py-0.5 text-[11px] font-semibold ring-1 ring-inset ${className}`}
    >
      <Icon className="h-3 w-3" aria-hidden="true" />
      {label}
    </span>
  );
}
