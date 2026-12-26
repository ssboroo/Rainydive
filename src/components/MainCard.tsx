import React, { useEffect, useRef, useState } from "react";
import { bridge } from "../lib/bridge";
import {
  CheckCircle2,
  MessageCircle,
  Mic,
  Minus,
  OctagonAlert,
  Pause,
  RotateCcw,
  Settings,
  ShieldAlert,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import type { AppStateSnapshot, ChatMessage, GoalTaskState, LicenseStatusDto, VoiceState } from "../lib/types";
import { formatRemainingMn } from "../views/LicenseGate";
import { RainyLogo, RainyWordmark } from "./RainyLogo";
import { Waveform } from "./Waveform";
import { OnboardingOverlay } from "./OnboardingOverlay";

interface MainCardProps {
  state: AppStateSnapshot;
  lastResult: string | null;
  onDismissResult: () => void;
  onMinimizeToPill: () => void;
  onOpenSettings: () => void;
  onOpenAgent?: () => void;
  onToggleMode: () => void;
  onToggleListen: () => void;
  onRunCommand: (cmd: string) => Promise<void>;
  onApprove: (id: string) => Promise<void>;
  onCancelApproval: () => Promise<void>;
  onEmergencyStop: () => Promise<void>;
  onResetStop: () => Promise<void>;
  license?: LicenseStatusDto | null;
  onOpenLicense?: () => void;
  onboardingOpen?: boolean;
  onOnboardingFinish?: () => void;
}

/**
 * Exact RAINY STUDIO default compact frosted-glass card (380x420).
 */
export const MainCard: React.FC<MainCardProps> = ({
  state,
  lastResult,
  onDismissResult,
  onMinimizeToPill,
  onOpenSettings,
  onOpenAgent,
  onToggleMode,
  onToggleListen,
  onRunCommand,
  onApprove,
  onCancelApproval,
  onEmergencyStop,
  onResetStop,
  license = null,
  onOpenLicense,
  onboardingOpen = false,
  onOnboardingFinish,
}) => {
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const [goalTask, setGoalTask] = useState<GoalTaskState | null>(null);
  const [chatMode, setChatMode] = useState(false);
  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([]);
  const [voiceState, setVoiceState] = useState<VoiceState>("idle");
  const chatEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    void bridge.getChatHistory().then((msgs) => {
      if (alive) setChatMessages(msgs);
    });
    let unsubChat: (() => void) | undefined;
    let unsubVoice: (() => void) | undefined;
    void bridge.subscribeChatReply((rep) => {
      setChatMessages((prev) => {
        const exists = prev.some((m) => m.id === rep.assistant_message.id);
        if (exists) return prev;
        return [...prev.slice(-22), rep.user_message, rep.assistant_message];
      });
    }).then((u) => {
      unsubChat = u;
    });
    void bridge.subscribeVoiceState((vs) => setVoiceState(vs)).then((u) => {
      unsubVoice = u;
    });
    return () => {
      alive = false;
      unsubChat?.();
      unsubVoice?.();
    };
  }, []);

  useEffect(() => {
    if (chatMode) chatEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [chatMessages, chatMode]);

  useEffect(() => {
    let alive = true;
    const load = () => {
      void bridge.getAgentState().then((t) => {
        if (alive) setGoalTask(t);
      });
    };
    load();
    let unsub: (() => void) | undefined;
    void bridge.subscribeAgentEvent(() => load()).then((u) => {
      unsub = u;
    });
    return () => {
      alive = false;
      unsub?.();
    };
  }, [state.agent_state, state.emergency_stopped]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = input.trim();
    if (!trimmed || busy) return;
    setBusy(true);
    try {
      if (chatMode) {
        const rep = await bridge.sendChatMessage(trimmed, true);
        setChatMessages((prev) => {
          const exists = prev.some((m) => m.id === rep.assistant_message.id);
          if (exists) return prev;
          return [...prev.slice(-22), rep.user_message, rep.assistant_message];
        });
      } else {
        await onRunCommand(trimmed);
      }
      setInput("");
    } finally {
      setBusy(false);
    }
  };

  const headline = state.emergency_stopped
    ? "Яаралтай зогссон"
    : state.pending_approval
    ? "Зөвшөөрөл хүлээж байна"
    : busy || voiceState === "thinking"
    ? "Бодож байна…"
    : voiceState === "speaking"
    ? "Ярьж байна…"
    : voiceState === "transcribing"
    ? "Хөрвүүлж байна…"
    : state.listening
    ? "Сонсож байна…"
    : state.agent_state === "paused"
    ? "Түр зогссон"
    : "Бэлэн байна";

  const isOffline = state.mode === "offline";

  return (
    <div className="frosted-card w-[380px] min-h-[420px] rounded-[26px] p-5 flex flex-col justify-between relative overflow-hidden">
      {/* Top Bar (draggable frameless header) */}
      <div data-tauri-drag-region className="flex items-center justify-between cursor-grab active:cursor-grabbing select-none">
        <div data-tauri-drag-region className="flex items-center gap-2">
          <RainyLogo variant="blue-circle" size={26} />
          <RainyWordmark className="text-[13px]" />
          <button
            type="button"
            onClick={onToggleMode}
            title="Офлайн / Cloud горим солих"
            className="ml-1 inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full bg-white/75 border border-[#111827]/[0.08] text-[11px] font-medium text-[#111827] hover:bg-white transition"
          >
            <span
              className={`w-1.5 h-1.5 rounded-full ${
                isOffline ? "bg-emerald-500" : "bg-[#1764FF]"
              }`}
            />
            <span>{isOffline ? "Офлайн" : "Cloud"}</span>
          </button>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => {
              setChatMode((v) => {
                const next = !v;
                if (next && !state.listening && !state.emergency_stopped) {
                  onToggleListen();
                }
                return next;
              });
            }}
            title="Монгол AI дуут ярилцах горим"
            className={`h-7 px-2 rounded-full flex items-center gap-1 text-[11px] font-semibold border transition ${
              chatMode
                ? "bg-[#1764FF] text-white border-[#1764FF]"
                : "bg-white/75 text-[#111827] border-[#111827]/[0.08] hover:bg-white"
            }`}
          >
            <MessageCircle className="w-3 h-3" />
            <span>Ярилцах</span>
          </button>
          <button
            type="button"
            onClick={onMinimizeToPill}
            title="Жижигрүүлэх (Рэйни капсул)"
            className="w-7 h-7 rounded-full flex items-center justify-center text-[#8E8E93] hover:text-[#111827] hover:bg-[#111827]/[0.06] transition"
          >
            <Minus className="w-4 h-4" />
          </button>
          <button
            type="button"
            onClick={onMinimizeToPill}
            title="Нуух"
            className="w-7 h-7 rounded-full flex items-center justify-center text-[#8E8E93] hover:text-[#111827] hover:bg-[#111827]/[0.06] transition"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </div>

      {license && license.status === "trial" && (
        <div className="mt-1.5 px-2.5 py-1 rounded-full bg-[#1764FF]/[0.08] border border-[#1764FF]/20 flex items-center justify-between text-[10.5px]">
          <span className="text-[#111827] font-medium truncate">
            Туршилт: {formatRemainingMn(license.remaining_seconds)}
          </span>
          {onOpenLicense && (
            <button
              type="button"
              onClick={onOpenLicense}
              className="ml-2 shrink-0 font-semibold text-[#1764FF] hover:underline"
            >
              Лиценз оруулах
            </button>
          )}
        </div>
      )}

      {chatMode ? (
        <div className="flex-1 my-2 flex flex-col min-h-[185px] max-h-[215px]">
          <div className="flex items-center justify-between mb-1.5 px-1">
            <span className="text-[11px] font-semibold text-[#1764FF]">{headline}</span>
            {chatMessages.length > 0 && (
              <button
                type="button"
                onClick={() => {
                  void bridge.clearChatHistory();
                  setChatMessages([]);
                }}
                className="inline-flex items-center gap-1 text-[10.5px] text-[#8E8E93] hover:text-rose-600 transition"
              >
                <Trash2 className="w-3 h-3" />
                <span>Яриа цэвэрлэх</span>
              </button>
            )}
          </div>
          <div className="flex-1 overflow-y-auto space-y-2 pr-1">
            {chatMessages.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-center px-4 text-[11.5px] text-[#8E8E93]">
                <p className="font-medium text-[#111827]">RAINY-тэй монголоор ярилцаарай</p>
                <p className="mt-1">Микрофон дээр дарах эсвэл доор бичээд асуулт, команд өгнө үү.</p>
              </div>
            ) : (
              chatMessages.map((m) => (
                <div
                  key={m.id}
                  className={`flex flex-col ${m.role === "user" ? "items-end" : "items-start"}`}
                >
                  <div
                    className={`max-w-[85%] rounded-2xl px-3 py-1.5 text-[11.5px] leading-snug ${
                      m.role === "user"
                        ? "bg-[#1764FF] text-white"
                        : "bg-white/90 text-[#111827] border border-[#111827]/[0.07]"
                    }`}
                  >
                    {m.text}
                  </div>
                  {m.role === "assistant" && m.provider && (
                    <span className="mt-0.5 px-1 text-[9.5px] text-[#8E8E93]">{m.provider}</span>
                  )}
                </div>
              ))
            )}
            <div ref={chatEndRef} />
          </div>
        </div>
      ) : (
        /* Center Hero: Mic + Symmetric Blue/Cyan Waveform + Status Headline */
        <div className="flex flex-col items-center justify-center py-3 space-y-2.5">
          <div className="w-9 h-9 rounded-full bg-[#1764FF]/10 flex items-center justify-center text-[#1764FF]">
            <Mic className="w-4 h-4 stroke-[2.2]" />
          </div>

          <Waveform active={state.listening || (!state.emergency_stopped && !state.pending_approval)} bars={state.audio_level.bars} />

          <h1 className="text-[22px] font-semibold tracking-tight text-[#111827]">
            {headline}
          </h1>
        </div>
      )}

      {/* Contextual Slim Overlay: Emergency Stop / Approval Card / Command Result */}
      {state.emergency_stopped && (
        <div className="mb-2.5 rounded-2xl px-3.5 py-2.5 bg-rose-500/10 border border-rose-500/25 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-xs font-medium text-rose-700">
            <OctagonAlert className="w-4 h-4 shrink-0" />
            <span>Яаралтай зогсоолт идэвхтэй</span>
          </div>
          <button
            type="button"
            onClick={() => void onResetStop()}
            className="px-2.5 py-1 rounded-xl bg-rose-600 text-white text-[11px] font-semibold flex items-center gap-1 hover:bg-rose-700 transition"
          >
            <RotateCcw className="w-3 h-3" />
            <span>Сэргээх</span>
          </button>
        </div>
      )}

      {!state.emergency_stopped && state.pending_approval && (
        <div className="mb-2.5 rounded-2xl p-3 bg-amber-500/10 border border-amber-500/30 space-y-2">
          <div className="flex items-start gap-2">
            <ShieldAlert className="w-4 h-4 text-amber-600 shrink-0 mt-0.5" />
            <div className="min-w-0">
              <div className="text-xs font-semibold text-[#111827]">
                {state.pending_approval.title_mn}
              </div>
              <div className="text-[11px] text-[#4B5563] leading-snug">
                {state.pending_approval.detail_mn}
              </div>
            </div>
          </div>
          <div className="flex items-center justify-end gap-1.5">
            <button
              type="button"
              onClick={() => void onCancelApproval()}
              className="px-2.5 py-1 rounded-xl text-[11px] font-medium bg-white/80 text-[#111827] border border-[#111827]/10 hover:bg-white flex items-center gap-1 transition"
            >
              <XCircle className="w-3 h-3" />
              <span>Цуцлах</span>
            </button>
            <button
              type="button"
              onClick={() => void onApprove(state.pending_approval!.id)}
              className="px-3 py-1 rounded-xl text-[11px] font-semibold bg-[#1764FF] text-white hover:bg-[#1252D6] flex items-center gap-1 transition"
            >
              <CheckCircle2 className="w-3 h-3" />
              <span>Зөвшөөрөх</span>
            </button>
          </div>
        </div>
      )}

      {!state.emergency_stopped && !state.pending_approval && lastResult && (
        <div className="mb-2.5 rounded-2xl px-3 py-2 bg-white/80 border border-[#111827]/[0.08] flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <CheckCircle2 className="w-3.5 h-3.5 text-[#1764FF] shrink-0" />
            <span className="text-[11.5px] text-[#111827] truncate">{lastResult}</span>
          </div>
          <button
            type="button"
            onClick={onDismissResult}
            className="text-[#8E8E93] hover:text-[#111827] shrink-0"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Compact agent status / approval pill */}
      {!state.emergency_stopped &&
        goalTask?.task_id &&
        (goalTask.pending_approval || goalTask.state === "running" || goalTask.state === "planning") && (
          <button
            type="button"
            onClick={onOpenAgent ?? onOpenSettings}
            title="Агент ба Журнал руу очих"
            className={`mb-2.5 w-full rounded-full px-3 py-1.5 border flex items-center gap-2 text-[11.5px] transition ${
              goalTask.pending_approval
                ? "bg-amber-500/10 border-amber-500/30 text-amber-800 hover:bg-amber-500/15"
                : "bg-[#1764FF]/[0.07] border-[#1764FF]/20 text-[#1764FF] hover:bg-[#1764FF]/10"
            }`}
          >
            <span
              className={`w-1.5 h-1.5 rounded-full shrink-0 animate-pulse ${
                goalTask.pending_approval ? "bg-amber-500" : "bg-[#1764FF]"
              }`}
            />
            <span className="truncate">
              {goalTask.pending_approval
                ? `Эрсдэлийн зөвшөөрөл хүлээж байна · Алхам #${goalTask.pending_approval.step_index}`
                : `Агент ажиллаж байна · «${goalTask.goal ?? ""}»`}
            </span>
          </button>
        )}

      {/* Clean Light Rounded Input Pill */}
      <form onSubmit={(e) => void submit(e)} className="mb-4">
        <input
          ref={inputRef}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          disabled={busy}
          placeholder={chatMode ? "RAINY-д бичих эсвэл ярих…" : "Тооны машинаа нээ"}
          className="w-full h-11 px-4 rounded-2xl bg-white/80 border border-[#111827]/[0.09] text-[13.5px] text-[#111827] placeholder:text-[#8E8E93] text-center focus:outline-none focus:bg-white focus:border-[#1764FF]/50 focus:ring-4 focus:ring-[#1764FF]/10 transition"
        />
      </form>

      {/* Bottom 3-Button Circular Dock */}
      <div className="flex items-center justify-center gap-6 pb-1">
        {/* Left: Pause / Emergency Stop */}
        <button
          type="button"
          onClick={() => {
            if (state.listening) {
              onToggleListen();
            } else {
              void onEmergencyStop();
            }
          }}
          title={state.listening ? "Түр зогсоох" : "Яаралтай зогсоох (Ctrl+Alt+Pause)"}
          className={`w-12 h-12 rounded-full flex items-center justify-center border transition shadow-sm ${
            state.emergency_stopped
              ? "bg-rose-500/15 border-rose-500/35 text-rose-600"
              : "bg-white/80 border-[#111827]/[0.08] text-[#111827] hover:bg-white"
          }`}
        >
          {state.emergency_stopped ? (
            <OctagonAlert className="w-5 h-5" />
          ) : (
            <Pause className="w-4 h-4 fill-[#111827]" />
          )}
        </button>

        {/* Center: Large #1764FF Circular Microphone Button */}
        <button
          type="button"
          onClick={onToggleListen}
          title={state.listening ? "Сонсохоо зогсоох" : "Дуугаар удирдах"}
          className="w-16 h-16 rounded-full bg-[#1764FF] hover:bg-[#1356DF] active:scale-95 text-white flex items-center justify-center transition shadow-[0_12px_28px_-4px_rgba(23,100,255,0.55)]"
        >
          <Mic className="w-6 h-6 stroke-[2.2]" />
        </button>

        {/* Right: Settings Gear -> Expands to 960x640 Settings & Tools */}
        <button
          type="button"
          onClick={onOpenSettings}
          title="Тохиргоо ба Хэрэгслүүд"
          className="w-12 h-12 rounded-full bg-white/80 border border-[#111827]/[0.08] text-[#111827] hover:bg-white flex items-center justify-center transition shadow-sm"
        >
          <Settings className="w-5 h-5 stroke-[1.9]" />
        </button>
      </div>
      {onboardingOpen && (
        <OnboardingOverlay state={state} onFinish={() => onOnboardingFinish?.()} />
      )}
    </div>
  );
};
