import React, { useEffect, useState } from "react";
import { CheckCircle2, Download, Keyboard, Mic, Sparkles } from "lucide-react";
import { bridge } from "../lib/bridge";
import type { AppStateSnapshot, AudioDeviceInfo, DownloadProgress, ModelInfo } from "../lib/types";
import { RainyLogo } from "./RainyLogo";
import { Waveform } from "./Waveform";

export const ONBOARDING_KEY = "rainydive_onboarding_done_v2";

export function isOnboardingDone(): boolean {
  try {
    return window.localStorage.getItem(ONBOARDING_KEY) === "1";
  } catch {
    return false;
  }
}

export function markOnboardingDone(): void {
  try {
    window.localStorage.setItem(ONBOARDING_KEY, "1");
  } catch {
    /* storage unavailable: onboarding simply shows again next launch */
  }
}

export function resetOnboarding(): void {
  try {
    window.localStorage.removeItem(ONBOARDING_KEY);
  } catch {
    /* ignore */
  }
}

interface OnboardingOverlayProps {
  state: AppStateSnapshot;
  onFinish: () => void;
}

/** Minimal 3-step first-run setup that fits inside the 380×420 main card. */
export const OnboardingOverlay: React.FC<OnboardingOverlayProps> = ({ state, onFinish }) => {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [mic, setMic] = useState<string>(state.selected_audio_device ?? "");
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);

  useEffect(() => {
    void Promise.all([bridge.listAudioDevices(), bridge.getModels()]).then(([devs, mods]) => {
      setDevices(devs);
      setMic((prev) => prev || (devs.find((d) => d.is_default) ?? devs[0])?.name || "");
      setModels(mods);
    });
    let unsub: (() => void) | undefined;
    void bridge.subscribeModelProgress((p) => setProgress(p)).then((u) => {
      unsub = u;
    });
    return () => unsub?.();
  }, []);

  // Verified default: multilingual Whisper Small (ggml-small.bin); Tiny is the quick option.
  const small = models.find((m) => m.id === "whisper-mn-finetuned") ?? models.find((m) => m.id === "whisper-large-v3-turbo-mn") ?? models[0];
  const tiny = models.find((m) => m.id === "whisper-tiny-mn");
  const installedModel =
    [small, tiny, ...models].find((m) => m?.installed && m.id !== "rainy-mn-custom") ??
    models.find((m) => m.installed);
  const [choice, setChoice] = useState<"whisper-mn-finetuned" | "whisper-tiny-mn">("whisper-mn-finetuned");
  const whisper = installedModel ?? (choice === "whisper-tiny-mn" ? (tiny ?? small) : small);

  const download = async () => {
    if (!whisper || downloading) return;
    setDownloading(true);
    setProgress({ model_id: whisper.id, downloaded_bytes: 0, total_bytes: null, percent: 4 });
    try {
      const updated = await bridge.downloadModel(whisper.id, (p) => setProgress(p));
      setModels((prev) => prev.map((m) => (m.id === updated.id ? updated : m)));
    } catch {
      /* keep the step usable; the user can retry or download later */
    } finally {
      setDownloading(false);
      setProgress(null);
    }
  };

  const finish = () => {
    markOnboardingDone();
    onFinish();
  };

  const primary =
    "h-9 px-4 rounded-xl bg-[#1764FF] text-white text-[12.5px] font-semibold hover:bg-[#1252D6] active:scale-[0.98] transition shadow-[0_8px_18px_-6px_rgba(23,100,255,0.55)]";
  const ghost =
    "h-9 px-3 rounded-xl text-[12px] font-medium text-[#8E8E93] hover:text-[#111827] hover:bg-[#111827]/[0.05] transition";

  return (
    <div
      className="absolute inset-0 z-20 rounded-[26px] bg-[#F5F7FA]/95 backdrop-blur-xl px-5 pt-4 pb-4 flex flex-col"
      role="dialog"
      aria-label="Анхны тохиргоо"
      data-testid="onboarding"
    >
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <RainyLogo variant="blue-circle" size={24} />
          <span className="text-[12.5px] font-semibold tracking-tight text-[#111827]">Анхны тохиргоо</span>
        </div>
        <span className="text-[11px] font-semibold text-[#1764FF] bg-[#1764FF]/10 px-2 py-0.5 rounded-full">
          Алхам {step}/3
        </span>
      </div>

      <div className="flex items-center gap-1.5 mt-3" aria-hidden="true">
        {[1, 2, 3].map((n) => (
          <span
            key={n}
            className={"h-1 flex-1 rounded-full transition-colors " + (n <= step ? "bg-[#1764FF]" : "bg-[#111827]/10")}
          />
        ))}
      </div>

      <div className="flex-1 min-h-0 flex flex-col justify-center">
        {step === 1 && (
          <div className="flex flex-col items-center text-center gap-2.5">
            <div className="w-9 h-9 rounded-full bg-[#1764FF]/10 flex items-center justify-center text-[#1764FF]">
              <Mic className="w-4 h-4 stroke-[2.2]" />
            </div>
            <h2 className="text-[18px] font-semibold tracking-tight text-[#111827]">Микрофоноо сонгоно уу</h2>
            <Waveform active bars={state.audio_level.bars} />
            <select
              value={mic}
              onChange={(e) => {
                setMic(e.target.value);
                void bridge.toggleListening(true, e.target.value);
              }}
              aria-label="Микрофон"
              className="w-full h-9 pl-3 pr-8 rounded-xl bg-white border text-ellipsis border-[#111827]/10 text-[12px] text-[#111827] focus:outline-none focus:border-[#1764FF]"
            >
              {devices.length === 0 ? (
                <option value="">Микрофон олдсонгүй</option>
              ) : (
                devices.map((d) => (
                  <option key={d.name} value={d.name}>
                    {d.name}
                    {d.is_default ? " (Үндсэн)" : ""}
                  </option>
                ))
              )}
            </select>
            <p className="text-[11px] text-[#8E8E93] leading-snug">
              Дуу нь зөвхөн энэ компьютер дээр боловсруулагдана.
            </p>
          </div>
        )}

        {step === 2 && (
          <div className="flex flex-col items-center text-center gap-3">
            <div className="w-9 h-9 rounded-full bg-[#1764FF]/10 flex items-center justify-center text-[#1764FF]">
              <Download className="w-4 h-4 stroke-[2.2]" />
            </div>
            <h2 className="text-[18px] font-semibold tracking-tight text-[#111827]">Офлайн монгол загвар</h2>
            <div className="w-full rounded-2xl bg-white border border-[#111827]/[0.07] px-3.5 py-3 text-left">
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-[12.5px] font-semibold text-[#111827] truncate">
                    {whisper?.filename ?? "rainy-mn.bin"}
                  </div>
                  <div className="text-[10.5px] text-[#8E8E93]">
                    {whisper?.id === "whisper-tiny-mn" ? "Whisper Tiny · ~78 MB" : "Whisper Small · ~488 MB"} · SHA-256 шалгалттай
                  </div>
                </div>
                {whisper?.installed ? (
                  <span className="inline-flex items-center gap-1 text-[10.5px] font-semibold px-2 py-1 rounded-lg bg-emerald-500/12 text-emerald-700 shrink-0">
                    <CheckCircle2 className="w-3 h-3" />
                    Суусан
                  </span>
                ) : (
                  <span className="text-[10.5px] font-semibold px-2 py-1 rounded-lg bg-[#111827]/[0.06] text-[#8E8E93] shrink-0">
                    Суугаагүй
                  </span>
                )}
              </div>
              {downloading && (
                <div className="mt-2.5">
                  <div className="h-1.5 w-full rounded-full bg-[#111827]/10 overflow-hidden">
                    <div
                      className="h-full bg-[#1764FF] transition-all"
                      style={{ width: (progress?.percent ?? 0) + "%" }}
                    />
                  </div>
                  <div className="mt-1 text-[10.5px] text-[#8E8E93] text-right">{progress?.percent ?? 0}%</div>
                </div>
              )}
            </div>
            {!installedModel && tiny && (
              <div className="w-full grid grid-cols-2 gap-1.5" role="radiogroup" aria-label="Загвар сонгох">
                {([
                  ["whisper-mn-finetuned", "Монгол · Бэлэн"],
                  ["whisper-tiny-mn", "Tiny · Хурдан"],
                ] as const).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    role="radio"
                    aria-checked={choice === id}
                    disabled={downloading}
                    onClick={() => setChoice(id)}
                    className={
                      "h-8 rounded-xl text-[11.5px] font-semibold border transition " +
                      (choice === id
                        ? "bg-[#1764FF]/[0.09] border-[#1764FF]/45 text-[#1764FF]"
                        : "bg-white border-[#111827]/[0.08] text-[#8E8E93] hover:text-[#111827]")
                    }
                  >
                    {label}
                  </button>
                ))}
              </div>
            )}
            {!whisper?.installed && (
              <button
                type="button"
                disabled={downloading}
                onClick={() => void download()}
                className={primary + " w-full inline-flex items-center justify-center gap-1.5 disabled:opacity-60"}
              >
                <Download className="w-3.5 h-3.5" />
                {downloading ? "Татаж байна…" : "1 товшилтоор татах"}
              </button>
            )}
          </div>
        )}

        {step === 3 && (
          <div className="flex flex-col items-center text-center gap-3">
            <div className="w-10 h-10 rounded-full bg-emerald-500/12 flex items-center justify-center text-emerald-600">
              <Sparkles className="w-5 h-5" />
            </div>
            <h2 className="text-[20px] font-semibold tracking-tight text-[#111827]">Бэлэн!</h2>
            <p className="text-[11.5px] text-[#8E8E93] leading-snug px-2">
              «Рэйни» гэж дуудаад командаа хэлээрэй. Хаанаас ч эдгээр товчоор удирдана.
            </p>
            <div className="w-full grid grid-cols-2 gap-2">
              <div className="rounded-2xl bg-white border border-[#111827]/[0.07] px-2 py-2.5">
                <Keyboard className="w-3.5 h-3.5 text-[#1764FF] mx-auto mb-1" />
                <div className="text-[10.5px] text-[#8E8E93]">Цонх дуудах</div>
                <kbd className="inline-block mt-1 px-2 py-0.5 rounded-md bg-[#F5F7FA] border border-[#111827]/10 text-[11px] font-mono font-semibold text-[#1764FF]">
                  Alt+Space
                </kbd>
              </div>
              <div className="rounded-2xl bg-white border border-[#111827]/[0.07] px-2 py-2.5">
                <Keyboard className="w-3.5 h-3.5 text-rose-500 mx-auto mb-1" />
                <div className="text-[10.5px] text-[#8E8E93]">Яаралтай зогсоох</div>
                <kbd className="inline-block mt-1 px-2 py-0.5 rounded-md bg-[#F5F7FA] border border-rose-500/20 text-[11px] font-mono font-semibold text-rose-600">
                  Ctrl+Alt+Pause
                </kbd>
              </div>
            </div>
          </div>
        )}
      </div>

      <div className="flex items-center justify-between pt-2">
        {step === 1 && (
          <>
            <button type="button" className={ghost} onClick={finish}>
              Алгасах
            </button>
            <button type="button" className={primary} onClick={() => setStep(2)}>
              Үргэлжлүүлэх
            </button>
          </>
        )}
        {step === 2 && (
          <>
            <div className="flex items-center gap-1">
              <button type="button" className={ghost} onClick={() => setStep(1)}>
                Буцах
              </button>
              {!whisper?.installed && (
                <button type="button" className={ghost} onClick={() => setStep(3)}>
                  Дараа татах
                </button>
              )}
            </div>
            <button type="button" className={primary} onClick={() => setStep(3)}>
              Үргэлжлүүлэх
            </button>
          </>
        )}
        {step === 3 && (
          <>
            <button type="button" className={ghost} onClick={() => setStep(2)}>
              Буцах
            </button>
            <button type="button" className={primary + " px-6"} onClick={finish}>
              Эхлэх
            </button>
          </>
        )}
      </div>
    </div>
  );
};
