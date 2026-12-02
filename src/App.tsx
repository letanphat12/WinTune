import { useEffect, useState } from "react";
import { ThemeProvider } from "./ui/context/ThemeContext";
import { ToastProvider, useToast } from "./ui/context/ToastContext";
import { api, isTauriRuntime } from "./ui/api/tauriClient";
import { Sidebar } from "./ui/components/Sidebar";
import { ToastContainer } from "./ui/components/ToastContainer";
import { DashboardPage } from "./ui/pages/DashboardPage";
import { MemoryPage } from "./ui/pages/MemoryPage";
import { StartupServicesPage } from "./ui/pages/StartupServicesPage";
import { CleanerPage } from "./ui/pages/CleanerPage";
import { TweaksPage } from "./ui/pages/TweaksPage";
import { SafetyPage } from "./ui/pages/SafetyPage";
import type { ModuleId, UacStatus } from "./ui/types";

function Shell() {
  const { showToast } = useToast();
  const [activeModule, setActiveModule] = useState<ModuleId>("Dashboard");
  const [visited, setVisited] = useState<Set<ModuleId>>(() => new Set<ModuleId>(["Dashboard"]));
  const [uacStatus, setUacStatus] = useState<UacStatus | null>(null);
  const [elevating, setElevating] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .getUacStatus()
      .then((s) => {
        if (alive) setUacStatus(s);
      })
      .catch(() => {
        if (alive) setUacStatus(null);
      });
    return () => {
      alive = false;
    };
  }, []);

  const navigate = (mod: ModuleId) => {
    setActiveModule(mod);
    setVisited((prev) => (prev.has(mod) ? prev : new Set(prev).add(mod)));
  };

  const handleRequestElevation = async () => {
    setElevating(true);
    try {
      await api.restartAsAdmin();
    } catch (e) {
      showToast(
        "warning",
        "Không thể nâng quyền Admin",
        e instanceof Error ? e.message : String(e),
      );
    } finally {
      setElevating(false);
    }
  };

  return (
    <div className="flex h-screen overflow-hidden bg-app text-primary">
      <Sidebar
        activeModule={activeModule}
        onNavigate={navigate}
        uacStatus={uacStatus}
        onRequestElevation={() => void handleRequestElevation()}
        elevating={elevating}
      />
      <main className="flex-1 overflow-y-auto p-6">
        {!isTauriRuntime() && (
          <div className="mb-4 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3.5 py-2 text-xs text-amber-700 dark:text-amber-300">
            Đang chạy ở chế độ xem trước trình duyệt (Browser Preview) — sử dụng dữ liệu mô phỏng an toàn.
          </div>
        )}
        {visited.has("Dashboard") && (
          <section hidden={activeModule !== "Dashboard"} aria-hidden={activeModule !== "Dashboard"}>
            <DashboardPage onNavigate={navigate} />
          </section>
        )}
        {visited.has("Memory") && (
          <section hidden={activeModule !== "Memory"} aria-hidden={activeModule !== "Memory"}>
            <MemoryPage />
          </section>
        )}
        {visited.has("StartupServices") && (
          <section
            hidden={activeModule !== "StartupServices"}
            aria-hidden={activeModule !== "StartupServices"}
          >
            <StartupServicesPage />
          </section>
        )}
        {visited.has("Cleaner") && (
          <section hidden={activeModule !== "Cleaner"} aria-hidden={activeModule !== "Cleaner"}>
            <CleanerPage />
          </section>
        )}
        {visited.has("Tweaks") && (
          <section hidden={activeModule !== "Tweaks"} aria-hidden={activeModule !== "Tweaks"}>
            <TweaksPage />
          </section>
        )}
        {visited.has("Safety") && (
          <section hidden={activeModule !== "Safety"} aria-hidden={activeModule !== "Safety"}>
            <SafetyPage key={activeModule === "Safety" ? "active" : "cached"} />
          </section>
        )}
      </main>
      <ToastContainer />
    </div>
  );
}

export default function App() {
  return (
    <ThemeProvider>
      <ToastProvider>
        <Shell />
      </ToastProvider>
    </ThemeProvider>
  );
}
