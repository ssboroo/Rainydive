import React, { useEffect, useState } from "react";
import {
  Activity,
  Grid3X3,
  LayoutGrid,
  Minimize2,
  Minus,
  X,
  OctagonAlert,
  RotateCcw,
  Settings2,
  Sparkles,
} from "lucide-react";
import { MainCard } from "./components/MainCard";
import { isOnboardingDone, resetOnboarding } from "./components/OnboardingOverlay";
import { MinimizedPill } from "./components/MinimizedPill";
import { RainyLogo, RainyWordmark } from "./components/RainyLogo";
import { bridge, isTauriRuntime } from "./lib/bridge";
import type {
  AppSettings,
  AppStateSnapshot,
  CustomPhrase,
  ExpandedTab,
  JournalEntry,
  LicenseStatusDto,
  WindowMode,
} from "./lib/types";
import { LicenseGate } from "./views/LicenseGate";
import { AgentJournal } from "./views/AgentJournal";
import { Personalization } from "./views/Personalization";
import { SettingsPrivacy } from "./views/SettingsPrivacy";
import { ToolsApps } from "./views/ToolsApps";
import { ToolsWorkbench } from "./views/ToolsWorkbench";

const SETTINGS_TABS: {
  id: ExpandedTab;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}[] = [
  { id: "settings", label: "Тохиргоо ба Нууцлал", icon: Settings2 },
  { id: "personal", label: "Миний хэллэг", icon: Sparkles },
  { id: "apps", label: "100+ Программ", icon: LayoutGrid },
  { id: "tools", label: "Хэрэгслүүд", icon: Grid3X3 },
  { id: "agent", label: "Агент ба Журнал", icon: Activity },
];

function initialModeFromHash(): WindowMode {
  const hash = window.location.hash.replace("#", "");
  if (hash === "pill") return "pill";
  if (hash === "settings" || hash === "tools" || hash === "apps" || hash === "personal" || hash === "agent") {
    return "settings";
  }
  return "card";
}

function initialTabFromHash(): ExpandedTab {
  const hash = window.location.hash.replace("#", "") as ExpandedTab;
  return ["settings", "personal", "tools", "apps", "agent"].includes(hash) ? hash : "settings";
}

export const App: React.FC = () => {
  const [windowMode, setWindowMode] = useState<WindowMode>(initialModeFromHash);
  const [activeTab, setActiveTab] = useState<ExpandedTab>(initialTabFromHash);
  const [state, setState] = useState<AppStateSnapshot | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [phrases, setPhrases] = useState<CustomPhrase[]>([]);
  const [journal, setJournal] = useState<JournalEntry[]>([]);
  const [heard, setHeard] = useState("");
  const [lastResult, setLastResult] = useState<string | null>(null);
  const [license, setLicense] = useState<LicenseStatusDto | null>(null);
  const [licenseModalOpen, setLicenseModalOpen] = useState(false);
  const [onboardingOpen, setOnboardingOpen] = useState<boolean>(() => !isOnboardingDone());

  useEffect(() => {
    let unsubState: (() => void) | undefined;
    let unsubJournal: (() => void) | undefined;
    let unsubAudio: (() => void) | undefined;
    let unsubWindow: (() => void) | undefined;

    void Promise.all([
      bridge.getAppState(),
      bridge.getSettings(),
      bridge.getPhrases(),
      bridge.getJournal(),
      bridge.getLicenseStatus(),
    ]).then(([s, cfg, ph, jr, lic]) => {
      setState(s);
      setSettings(cfg);
      setPhrases(ph);
      setJournal(jr);
      setLicense(lic);
    });

    let unsubLicense: (() => void) | undefined;
    void bridge.subscribeLicenseStatus((dto) => setLicense(dto)).then((u) => {
      unsubLicense = u;
    });

    void bridge.subscribeState((snap) => setState(snap)).then((u) => {
      unsubState = u;
    });
    void bridge
      .subscribeJournal((entry) => {
        setJournal((prev) => (prev.some((e) => e.id === entry.id) ? prev : [...prev, entry]));
      })
      .then((u) => {
        unsubJournal = u;
      });

    void bridge.subscribeAudioLevel((level) => {
      setState((prev) => (prev ? { ...prev, audio_level: level } : prev));
    }).then((u) => {
      unsubAudio = u;
    });
    void bridge.subscribeWindowMode((mode) => {
      setWindowMode(mode);
      window.location.hash = mode;
    }).then((u) => {
      unsubWindow = u;
    });

    let unsubTranscript: (() => void) | undefined;
    void bridge.subscribeTranscript((ev) => {
      setHeard(ev.command?.trim() ?? "");
      if (ev.text.trim()) setLastResult(ev.text);
    }).then((u) => {
      unsubTranscript = u;
    });

    return () => {
      unsubState?.();
      unsubJournal?.();
      unsubAudio?.();
      unsubWindow?.();
      unsubTranscript?.();
      unsubLicense?.();
    };
  }, []);

  // Sync native Tauri window size whenever windowMode changes
  useEffect(() => {
    void bridge.setWindowMode(windowMode);
    if (windowMode === "settings") void bridge.getPhrases().then(setPhrases);
  }, [windowMode]);

  // Esc collapses expanded Settings back to the compact card
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && windowMode === "settings") {
        setWindowMode("card");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [windowMode]);

  if (!state || !settings) {
    return (
      <div className="h-screen w-screen rainy-canvas flex items-center justify-center text-sm text-[#8E8E93]">
        RAINYDIVE ачаалж байна...
      </div>
    );
  }

  const refreshAll = async () => {
    const [s, cfg, jr] = await Promise.all([
      bridge.getAppState(),
      bridge.getSettings(),
      bridge.getJournal(),
    ]);
    setState(s);
    setSettings(cfg);
    setJournal(jr);
  };

  const runWithFeedback = async (cmd: string) => {
    let message = "";
    try {
      const res = await bridge.runCommand(cmd);
      message = res.message_mn;
    } catch (error) {
      message = String(error);
    }
    setLastResult(message || null);
    await refreshAll();
    return message;
  };
  const handleRunCommand = async (cmd: string) => { await runWithFeedback(cmd); };

  const inTauri = isTauriRuntime();

  // MODE 1: Minimized Dark #111827 Pill (320x60)
  if (windowMode === "pill") {
    return (
      <div
        className={`h-screen w-screen flex items-center justify-center ${
          inTauri ? "bg-transparent" : "rainy-canvas"
        }`}
      >
        <MinimizedPill
          listening={state.listening && !state.emergency_stopped}
          bars={state.audio_level.bars}
          onExpandToCard={() => {
            setWindowMode("card");
            window.location.hash = "card";
          }}
          onToggleListen={(e) => {
            e.stopPropagation();
            void bridge.toggleListening(!state.listening).then(setState);
          }}
        />
      </div>
    );
  }

  // License Gate when expired/revoked (except in settings view) or when user opens license modal
  if (license && ((!license.allowed && windowMode !== "settings") || licenseModalOpen)) {
    return (
      <div
        className={`h-screen w-screen flex items-center justify-center ${
          inTauri ? "bg-transparent" : "rainy-canvas p-2"
        }`}
      >
        <LicenseGate
          license={license}
          canClose={license.allowed}
          onClose={() => setLicenseModalOpen(false)}
          onUpdated={(dto) => setLicense(dto)}
        />
      </div>
    );
  }

  // MODE 2: Default Main Compact Frosted Card (380x420)
  if (windowMode === "card") {
    return (
      <div
        className={`h-screen w-screen flex items-center justify-center ${
          inTauri ? "bg-transparent" : "rainy-canvas p-2"
        }`}
      >
        <div className="w-full h-full max-w-[480px] max-h-[560px]">
        <MainCard
          state={state}
          lastResult={lastResult}
          onDismissResult={() => setLastResult(null)}
          onMinimizeToPill={() => {
            setWindowMode("pill");
            window.location.hash = "pill";
          }}
          onOpenAgent={() => {
            setActiveTab("agent");
            setWindowMode("settings");
            window.location.hash = "agent";
          }}
          onOpenSettings={() => {
            setActiveTab("settings");
            setWindowMode("settings");
            window.location.hash = "settings";
          }}
          onToggleMode={() => {
            const next = state.mode === "offline" ? "cloud_agent" : "offline";
            void bridge.setMode(next).then(refreshAll);
          }}
          onToggleListen={() => {
            void bridge.toggleListening(!state.listening).then(setState);
          }}
          onRunCommand={handleRunCommand}
          onApprove={async (id) => {
            const entry = await bridge.approveAction(id);
            setLastResult(entry.summary_mn);
            await refreshAll();
          }}
          onCancelApproval={async () => {
            const entry = await bridge.cancelAction();
            setLastResult(entry.summary_mn);
            await refreshAll();
          }}
          onEmergencyStop={async () => {
            await bridge.triggerEmergencyStop();
            await refreshAll();
          }}
          onResetStop={async () => {
            await bridge.resetEmergencyStop();
            await refreshAll();
          }}
          license={license}
          onOpenLicense={() => setLicenseModalOpen(true)}
          onboardingOpen={onboardingOpen}
          onOnboardingFinish={() => setOnboardingOpen(false)}
        />
        </div>
      </div>
    );
  }

  // MODE 3: Expanded Settings & Tools Window (960x640) — Exact RAINY STUDIO Light Frosted Glass
  return (
    <div
      className={`h-screen w-screen flex items-center justify-center ${
        inTauri ? "bg-transparent" : "rainy-canvas p-2"
      }`}
    >
      <div
        className={`frosted-card flex flex-col overflow-hidden ${
          inTauri ? "w-full h-full rounded-[20px]" : "w-full max-w-[960px] h-[640px] rounded-[24px]"
        }`}
      >
        {/* Minimal Light Frosted Header (draggable) */}
        <header
          data-tauri-drag-region
          className="h-16 shrink-0 px-4 flex items-center justify-between gap-2 border-b border-[#111827]/[0.07] bg-white/55 select-none cursor-grab active:cursor-grabbing"
        >
          <div data-tauri-drag-region className="flex items-center gap-2.5 shrink-0">
            <RainyLogo variant="blue-circle" size={28} />
            <div className="leading-tight">
              <RainyWordmark className="text-[14px] block" />
              <span className="text-[10.5px] text-[#8E8E93]">Тохиргоо ба Хэрэгслүүд</span>
            </div>
          </div>

          {/* Compact Pill Tabs */}
          <nav className="flex items-center gap-1 bg-[#111827]/[0.045] p-1 rounded-2xl">
            {SETTINGS_TABS.map((t) => {
              const Icon = t.icon;
              const active = activeTab === t.id;
              return (
                <button
                  type="button"
                  key={t.id}
                  onClick={() => {
                    setActiveTab(t.id);
                    window.location.hash = t.id;
                  }}
                  className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl text-[11.5px] font-medium whitespace-nowrap transition ${
                    active
                      ? "bg-white text-[#1764FF] shadow-sm"
                      : "text-[#8E8E93] hover:text-[#111827]"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  <span>{t.label}</span>
                </button>
              );
            })}
          </nav>

          {/* Right Controls: Always-reachable Emergency Stop + Хумих */}
          <div className="flex items-center gap-2 shrink-0">
            {state.emergency_stopped ? (
              <button
                type="button"
                onClick={() => void bridge.resetEmergencyStop().then(refreshAll)}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-emerald-600 text-white hover:bg-emerald-700 transition"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                <span>Сэргээх</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void bridge.triggerEmergencyStop().then(refreshAll)}
                title="Яаралтай зогсоох (Ctrl+Alt+Pause)"
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-rose-500/10 text-rose-600 border border-rose-500/25 hover:bg-rose-500/15 transition"
              >
                <OctagonAlert className="w-3.5 h-3.5" />
                <span>Зогсоох</span>
              </button>
            )}

            <button
              type="button"
              onClick={() => {
                setWindowMode("card");
                window.location.hash = "card";
              }}
              title="Жижиг карт руу хумих (Esc)"
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-white text-[#111827] border border-[#111827]/10 hover:bg-[#F5F7FA] transition shadow-sm"
            >
              <Minimize2 className="w-3.5 h-3.5 text-[#1764FF]" />
              <span>Хумих</span>
            </button>

            <div className="flex items-center gap-1 pl-1 border-l border-[#111827]/10">
              <button
                type="button"
                onClick={() => void bridge.minimizeWindow()}
                title="Цонхыг багасгах"
                className="w-7 h-7 rounded-lg flex items-center justify-center text-[#8E8E93] hover:text-[#111827] hover:bg-[#111827]/[0.06] transition"
              >
                <Minus className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => void bridge.closeWindow()}
                title="Хаах"
                className="w-7 h-7 rounded-lg flex items-center justify-center text-[#8E8E93] hover:text-rose-600 hover:bg-rose-500/10 transition"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </header>

        {/* Active Tab View */}
        <main className="flex-1 min-h-0 overflow-hidden bg-[#F5F7FA]/45">
          {activeTab === "settings" && (
            <SettingsPrivacy
              state={state}
              settings={settings}
              onSaveSettings={async (s) => {
                setSettings(await bridge.saveSettings(s));
                await refreshAll();
              }}
              onSaveApiKey={async (provider, key) => {
                await bridge.saveApiKey(provider, key);
                await refreshAll();
              }}
              onClearApiKeys={async () => {
                await bridge.clearApiKeys();
                await refreshAll();
              }}
              license={license}
              onLicenseUpdated={(dto) => setLicense(dto)}
              onReopenOnboarding={() => {
                resetOnboarding();
                setOnboardingOpen(true);
                setWindowMode("card");
                window.location.hash = "card";
              }}
            />
          )}

          {activeTab === "personal" && (
            <Personalization
              heard={heard}
              state={state}
              settings={settings}
              phrases={phrases}
              onSavePhrase={async (p) => {
                setPhrases(await bridge.savePhrase(p));
              }}
              onDeletePhrase={async (id) => {
                setPhrases(await bridge.deletePhrase(id));
              }}
              onSaveSettings={async (s) => {
                setSettings(await bridge.saveSettings(s));
                await refreshAll();
              }}
            />
          )}

          {activeTab === "apps" && <ToolsApps />}

          {activeTab === "tools" && <ToolsWorkbench onRunCommand={runWithFeedback} />}

          {activeTab === "agent" && (
            <AgentJournal
              state={state}
              journal={journal}
              onToggleDryRun={() => {
                void bridge.setDryRun(!state.dry_run).then(refreshAll);
              }}
              onEmergencyStop={() => {
                void bridge.triggerEmergencyStop().then(refreshAll);
              }}
              onResetStop={() => {
                void bridge.resetEmergencyStop().then(refreshAll);
              }}
            />
          )}
        </main>
      </div>
    </div>
  );
};
