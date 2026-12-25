import React, { useEffect, useState } from "react";
import {
  CheckCircle2,
  Cpu,
  Download,
  KeyRound,
  Mail,
  Mic,
  Phone,
  Power,
  Volume2,
  Sparkles,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { RainyLogo } from "../components/RainyLogo";
import { bridge } from "../lib/bridge";
import type {
  VoicePrefs,
  AppSettings,
  AppStateSnapshot,
  AudioDeviceInfo,
  CloudSttProvider,
  DownloadProgress,
  ModelInfo,
  SpeechEngineStatus,
} from "../lib/types";

interface SettingsPrivacyProps {
  state: AppStateSnapshot;
  settings: AppSettings;
  onSaveSettings: (s: AppSettings) => Promise<void>;
  onSaveApiKey: (provider: string, key: string) => Promise<void>;
  onClearApiKeys: () => Promise<void>;
  onReopenOnboarding?: () => void;
}

const PROVIDERS = [
  { id: "groq", label: "Groq Whisper (Монгол STT)", hint: "gsk_..." },
  { id: "openai", label: "OpenAI", hint: "sk-..." },
  { id: "gemini", label: "Google Gemini", hint: "AIza..." },
  { id: "claude", label: "Anthropic Claude", hint: "sk-ant-..." },
];

export const SettingsPrivacy: React.FC<SettingsPrivacyProps> = ({
  state,
  settings,
  onSaveSettings,
  onSaveApiKey,
  onClearApiKeys,
  onReopenOnboarding,
}) => {
  const [inputs, setInputs] = useState<Record<string, string>>({});
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedMic, setSelectedMic] = useState<string>(state.selected_audio_device ?? "");
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [autostart, setAutostart] = useState<boolean>(false);
  const [voice, setVoice] = useState<VoicePrefs>({
    tts_enabled: true,
    tts_volume: 90,
    wake_word_enabled: settings.wake_word_enabled,
  });
  const [speakNote, setSpeakNote] = useState<string | null>(null);
  const [engine, setEngine] = useState<SpeechEngineStatus | null>(null);
  const [engineNote, setEngineNote] = useState<string | null>(null);
  const [engineChecking, setEngineChecking] = useState(false);

  useEffect(() => {
    let unsubProgress: (() => void) | undefined;
    void Promise.all([
      bridge.listAudioDevices(),
      bridge.getModels(),
      bridge.getAutostart(),
      bridge.getVoicePrefs(),
      bridge.getSpeechEngineStatus(),
    ]).then(([devs, mods, auto, prefs, eng]) => {
      setEngine(eng);
      setVoice(prefs);
      setDevices(devs);
      if (!selectedMic) {
        const def = devs.find((d) => d.is_default) ?? devs[0];
        if (def) setSelectedMic(def.name);
      }
      setModels(mods);
      setAutostart(auto);
    });

    void bridge.subscribeModelProgress((p) => setProgress(p)).then((u) => {
      unsubProgress = u;
    });

    return () => {
      unsubProgress?.();
    };
  }, []);

  const handleSaveKey = async (provider: string) => {
    const val = (inputs[provider] ?? "").trim();
    if (!val) return;
    await onSaveApiKey(provider, val);
    setInputs((prev) => ({ ...prev, [provider]: "" }));
    setSavedNotice(`${provider.toUpperCase()} түлхүүрийг шифрлэн хадгаллаа`);
    setTimeout(() => setSavedNotice(null), 3000);
  };

  const handleDownloadModel = async (modelId: string) => {
    if (downloadingId) return;
    setDownloadingId(modelId);
    setProgress({ model_id: modelId, downloaded_bytes: 0, total_bytes: null, percent: 5 });
    try {
      const updated = await bridge.downloadModel(modelId, (p) => setProgress(p));
      setModels((prev) => prev.map((m) => (m.id === updated.id ? updated : m)));
      setEngine(await bridge.getSpeechEngineStatus());
    } catch (err) {
      setEngineNote(String(err));
    } finally {
      setDownloadingId(null);
      setProgress(null);
    }
  };

  const handleToggleAutostart = async () => {
    const next = await bridge.setAutostart(!autostart);
    setAutostart(next);
  };


  const saveVoice = async (next: VoicePrefs) => {
    const saved = await bridge.setVoicePrefs(next);
    setVoice(saved);
  };

  const handleSpeakTest = async () => {
    const ok = await bridge.speakTest();
    setSpeakNote(ok ? "«Сайн байна уу, би Рэйни байна.»" : "Дуут хариу дуугүй байна");
    setTimeout(() => setSpeakNote(null), 2500);
  };

  const handleCheckEngine = async () => {
    if (engineChecking) return;
    setEngineChecking(true);
    try {
      const result = await bridge.testSpeechEngine();
      setEngine(result.status);
      setEngineNote(result.message_mn);
      setModels(await bridge.getModels());
    } catch (err) {
      setEngineNote(String(err));
    } finally {
      setEngineChecking(false);
    }
  };

  const isOffline = settings.mode === "offline";
  const meterPct = Math.min(100, Math.round(state.audio_level.rms * 320));

  return (
    <div className="h-full overflow-y-auto px-5 py-2.5 space-y-2.5">
      {/* Row 1: Offline Privacy Shield */}
      <div className="studio-surface rounded-2xl px-4 py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div className="flex items-start gap-3">
          <div className="w-9 h-9 rounded-2xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center shrink-0">
            <ShieldCheck className="w-4.5 h-4.5 text-emerald-600" />
          </div>
          <div>
            <h2 className="text-[13px] font-semibold text-[#111827]">Офлайн тэргүүн нууцлалын бамбай</h2>
            <p className="text-[11.5px] text-[#8E8E93] mt-0.5 leading-snug">
              Офлайн горимд ямар ч аудио, дэлгэцийн зураг эсвэл текст гадаад сервер рүү илгээгдэхгүй.
              «Рэйни» сэрээх үг эхлээд дотооддоо шүүгдэнэ.
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={() =>
            void onSaveSettings({
              ...settings,
              mode: isOffline ? "cloud_agent" : "offline",
            })
          }
          className={`shrink-0 px-3.5 py-1.5 rounded-xl text-xs font-semibold border transition ${
            isOffline
              ? "bg-emerald-500/10 text-emerald-700 border-emerald-500/25 hover:bg-emerald-500/15"
              : "bg-[#1764FF] text-white border-[#1764FF] hover:bg-[#1252D6]"
          }`}
        >
          {isOffline ? "Офлайн горим (Идэвхтэй)" : "Cloud Агент горим"}
        </button>
      </div>

      {/* Row 2: Microphone & Offline ASR Model Manager + System & Hotkeys */}
      <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
        {/* Microphone & Offline Models */}
        <div className="md:col-span-7 studio-surface rounded-2xl p-4 space-y-2.5">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Mic className="w-4 h-4 text-[#1764FF]" />
              <h3 className="text-[13px] font-semibold text-[#111827]">Микрофон ба Офлайн загвар</h3>
            </div>
            <span className="text-[10.5px] font-medium text-[#8E8E93]">
              {state.audio_status_mn}
            </span>
          </div>

          <div className="flex items-center gap-2">
            <select
              value={selectedMic}
              onChange={(e) => {
                setSelectedMic(e.target.value);
                if (state.listening) {
                  void bridge.toggleListening(true, e.target.value);
                }
              }}
              className="flex-1 h-8 px-2.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
            >
              {devices.length === 0 ? (
                <option value="">Микрофон олдсонгүй</option>
              ) : (
                devices.map((d) => (
                  <option key={d.name} value={d.name}>
                    {d.name} {d.is_default ? "(Үндсэн)" : ""}
                  </option>
                ))
              )}
            </select>
            <div className="w-24 h-2 rounded-full bg-[#111827]/[0.07] overflow-hidden shrink-0" title="Шууд дууны түвшин">
              <div
                className="h-full rounded-full bg-gradient-to-r from-[#1764FF] to-[#38BDF8] transition-all duration-150"
                style={{ width: `${Math.max(state.listening ? 18 : 6, meterPct)}%` }}
              />
            </div>
          </div>

          <div className="space-y-1">
            {models.map((m) => {
              const isBusy = downloadingId === m.id;
              const canDownload = Boolean(m.download_url);
              return (
                <div
                  key={m.id}
                  className="px-3 py-1.5 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.06] flex items-center justify-between gap-2"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5 min-w-0">
                      <span className="text-xs font-semibold text-[#111827] shrink-0">{m.filename}</span>
                      <span
                        className={
                          "text-[10px] font-medium px-1.5 py-0.5 rounded shrink-0 " +
                          (m.experimental
                            ? "bg-amber-500/15 text-amber-700"
                            : m.id === "whisper-small-mn"
                              ? "bg-[#1764FF]/10 text-[#1764FF]"
                              : "bg-[#111827]/[0.06] text-[#8E8E93]")
                        }
                      >
                        {m.experimental ? "Тусгай" : m.id === "whisper-small-mn" ? "Зөвлөмж" : "Хурдан"}
                      </span>
                      <span className="text-[10.5px] text-[#8E8E93] truncate">{m.note_mn}</span>
                    </div>
                    {isBusy && progress && (
                      <div className="mt-1 h-1.5 w-full rounded-full bg-[#111827]/10 overflow-hidden">
                        <div
                          className="h-full bg-[#1764FF] transition-all"
                          style={{ width: (progress.percent) + "%" }}
                        />
                      </div>
                    )}
                  </div>

                  {m.installed ? (
                    <span className="inline-flex items-center gap-1 text-[10.5px] font-semibold px-2 py-0.5 rounded-lg bg-emerald-500/12 text-emerald-700 shrink-0">
                      <CheckCircle2 className="w-3 h-3" />
                      <span>Бэлэн</span>
                    </span>
                  ) : canDownload ? (
                    <button
                      type="button"
                      disabled={Boolean(downloadingId)}
                      onClick={() => void handleDownloadModel(m.id)}
                      className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-lg bg-[#1764FF] text-white text-[11px] font-medium hover:bg-[#1252D6] disabled:opacity-50 shrink-0 transition"
                    >
                      <Download className="w-3 h-3" />
                      <span>{isBusy ? (progress?.percent ?? 0) + "%" : "Татах"}</span>
                    </button>
                  ) : (
                    <span
                      className="text-[10.5px] font-medium px-2 py-0.5 rounded-lg bg-[#111827]/[0.06] text-[#8E8E93] shrink-0"
                      title="models хавтас руу rainy-mn.bin файлыг хуулна уу"
                    >
                      Гараар
                    </span>
                  )}
                </div>
              );
            })}
          </div>

          <div className="flex items-center justify-between gap-2 px-3 py-1.5 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.06]">
            <div className="flex items-center gap-1.5 min-w-0">
              <Cpu className="w-3.5 h-3.5 text-[#1764FF] shrink-0" />
              <span className="text-[11.5px] font-medium text-[#111827] whitespace-nowrap">Whisper хөдөлгүүр</span>
              <span
                className={
                  "text-[10.5px] font-semibold px-2 py-0.5 rounded-full truncate " +
                  (engine?.ready ? "bg-emerald-500/12 text-emerald-700" : "bg-amber-500/15 text-amber-700")
                }
                title={engine?.binary_path ?? undefined}
              >
                {engine ? (engineNote ?? engine.hint_mn) : "Шалгаж байна…"}
              </span>
            </div>
            <button
              type="button"
              disabled={engineChecking}
              onClick={() => void handleCheckEngine()}
              className="px-2 py-0.5 rounded-md bg-white border border-[#1764FF]/25 text-[10.5px] font-semibold text-[#1764FF] hover:bg-[#1764FF]/10 disabled:opacity-50 shrink-0 transition"
            >
              {engineChecking ? "…" : "Шалгах"}
            </button>
          </div>
        </div>

        {/* System, Auto-Start & Global Hotkeys */}
        <div className="md:col-span-5 studio-surface rounded-2xl p-3.5 flex flex-col justify-between space-y-2">
          <div className="space-y-2.5">
            <div className="flex items-center gap-2">
              <Cpu className="w-4 h-4 text-[#1764FF]" />
              <h3 className="text-[13px] font-semibold text-[#111827]">Систем ба Товчлуур</h3>
            </div>

            <button
              type="button"
              onClick={() => void handleToggleAutostart()}
              className="w-full px-3 py-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06] flex items-center justify-between gap-2 hover:border-[#1764FF]/35 transition"
            >
              <div className="flex items-center gap-2 text-left">
                <Power className="w-3.5 h-3.5 text-[#1764FF]" />
                <span className="text-xs font-medium text-[#111827]">
                  Windows асахтай зэрэгцэж ажиллах
                </span>
              </div>
              <span
                className={`w-9 h-5 rounded-full p-0.5 transition flex items-center ${
                  autostart ? "bg-[#1764FF] justify-end" : "bg-[#111827]/15 justify-start"
                }`}
              >
                <span className="w-4 h-4 rounded-full bg-white shadow-sm" />
              </span>
            </button>

            <div className="grid grid-cols-2 gap-2">
              <div className="px-2.5 py-1.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06]">
                <div className="text-[10.5px] text-[#8E8E93]">Дуудах товч</div>
                <kbd className="inline-block mt-1 px-2 py-0.5 rounded-md bg-white border border-[#111827]/10 text-[11px] font-mono font-semibold text-[#1764FF]">
                  Alt+Space
                </kbd>
              </div>
              <div className="px-2.5 py-1.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06]">
                <div className="text-[10.5px] text-[#8E8E93]">Яаралтай зогсоох</div>
                <kbd className="inline-block mt-1 px-2 py-0.5 rounded-md bg-white border border-rose-500/20 text-[11px] font-mono font-semibold text-rose-600">
                  Ctrl+Alt+Pause
                </kbd>
              </div>
            </div>
          </div>

            <div className="space-y-1.5">
              <div className="px-2.5 py-1.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06] flex items-center justify-between gap-1.5">
                <span className="flex items-center gap-1.5 min-w-0 text-left">
                  <Volume2 className="w-3.5 h-3.5 text-[#1764FF] shrink-0" />
                  <span className="text-[11.5px] font-medium text-[#111827] whitespace-nowrap">Дуут хариу (TTS)</span>
                </span>
                <div className="flex items-center gap-1 shrink-0">
                  <button
                    type="button"
                    onClick={() => void handleSpeakTest()}
                    className="px-1.5 py-0.5 rounded-md bg-white border border-[#1764FF]/25 text-[10px] font-semibold text-[#1764FF] hover:bg-[#1764FF]/10 transition"
                  >
                    Турших
                  </button>
                  <button
                    type="button"
                    aria-label="Дуут хариу"
                    aria-pressed={voice.tts_enabled}
                    onClick={() => void saveVoice({ ...voice, tts_enabled: !voice.tts_enabled })}
                    className={`w-8 h-[18px] rounded-full p-0.5 transition flex items-center ${
                      voice.tts_enabled ? "bg-[#1764FF] justify-end" : "bg-[#111827]/15 justify-start"
                    }`}
                  >
                    <span className="w-3.5 h-3.5 rounded-full bg-white shadow-sm" />
                  </button>
                </div>
              </div>
              <button
                type="button"
                onClick={() => void saveVoice({ ...voice, wake_word_enabled: !voice.wake_word_enabled })}
                aria-pressed={voice.wake_word_enabled}
                className="w-full px-2.5 py-1.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06] flex items-center justify-between gap-1.5 hover:border-[#1764FF]/35 transition"
              >
                <span className="flex items-center gap-1.5 min-w-0 text-left">
                  <Sparkles className="w-3.5 h-3.5 text-[#1764FF] shrink-0" />
                  <span className="text-[11.5px] font-medium text-[#111827] whitespace-nowrap">«Рэйни» дуудах үгээр сэрээх</span>
                </span>
                <span
                  className={`w-8 h-[18px] rounded-full p-0.5 transition flex items-center shrink-0 ${
                    voice.wake_word_enabled ? "bg-[#1764FF] justify-end" : "bg-[#111827]/15 justify-start"
                  }`}
                >
                  <span className="w-3.5 h-3.5 rounded-full bg-white shadow-sm" />
                </span>
              </button>
            </div>
            {speakNote && <div className="text-[10.5px] text-[#1764FF]">{speakNote}</div>}
          <div className="pt-1.5 border-t border-[#111827]/[0.06] flex items-center justify-between text-[11px]">
            <span className="text-[#8E8E93]">System Tray · Named Mutex</span>
            <button
              type="button"
              onClick={() => onReopenOnboarding?.()}
              className="text-[11px] font-medium text-[#1764FF] hover:underline"
            >
              Анхны тохиргоог дахин нээх
            </button>
          </div>
        </div>
      </div>

      {/* Row 3: DPAPI Vault + Cloud STT + RAINY STUDIO Official Contact */}
      <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
        <div className="md:col-span-7 studio-surface rounded-2xl p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <KeyRound className="w-4 h-4 text-[#1764FF]" />
              <h3 className="text-[13px] font-semibold text-[#111827]">API түлхүүрийн сан (DPAPI)</h3>
            </div>
            <button
              type="button"
              onClick={() => void onClearApiKeys()}
              className="flex items-center gap-1 text-[11px] font-medium px-2.5 py-1 rounded-lg bg-rose-500/10 text-rose-600 border border-rose-500/20 hover:bg-rose-500/15 transition"
            >
              <Trash2 className="w-3 h-3" />
              <span>Арилгах</span>
            </button>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
            {PROVIDERS.map((p) => {
              const configured = state.configured_providers.includes(p.id);
              return (
                <div
                  key={p.id}
                  className="p-2.5 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.06] space-y-1.5"
                >
                  <div className="flex items-center justify-between text-[11.5px]">
                    <span className="font-semibold text-[#111827]">{p.label.split(" ")[0]}</span>
                    <span
                      className={`w-2 h-2 rounded-full ${
                        configured ? "bg-emerald-500" : "bg-[#111827]/15"
                      }`}
                      title={configured ? "Хадгалагдсан" : "Тохируулаагүй"}
                    />
                  </div>
                  <input
                    type="password"
                    value={inputs[p.id] ?? ""}
                    onChange={(e) => setInputs((prev) => ({ ...prev, [p.id]: e.target.value }))}
                    placeholder={p.hint}
                    className="w-full h-7 px-2 rounded-lg bg-white border border-[#111827]/10 text-[11px] text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
                  />
                  <button
                    type="button"
                    onClick={() => void handleSaveKey(p.id)}
                    className="w-full h-7 rounded-lg bg-[#1764FF] text-white text-[11px] font-medium hover:bg-[#1252D6] transition"
                  >
                    Хадгалах
                  </button>
                </div>
              );
            })}
          </div>
          {savedNotice && (
            <div className="text-[11px] text-emerald-700 bg-emerald-500/10 border border-emerald-500/20 rounded-lg px-2.5 py-1.5">
              {savedNotice}
            </div>
          )}
        </div>

        <div className="md:col-span-5 space-y-3">
          <div className="studio-surface rounded-2xl p-3.5 space-y-2">
            <h3 className="text-[13px] font-semibold text-[#111827]">Cloud яриа танилт (STT)</h3>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  { id: "gemini", title: "Gemini", exp: false },
                  { id: "open_ai", title: "OpenAI", exp: false },
                  { id: "chirp3_experimental", title: "Chirp 3", exp: true },
                ] as { id: CloudSttProvider; title: string; exp: boolean }[]
              ).map((opt) => {
                const selected = settings.cloud_stt_provider === opt.id;
                return (
                  <button
                    type="button"
                    key={opt.id}
                    onClick={() => void onSaveSettings({ ...settings, cloud_stt_provider: opt.id })}
                    className={`p-2 rounded-xl text-center border transition ${
                      selected
                        ? "bg-[#1764FF]/[0.09] border-[#1764FF]/45 text-[#1764FF]"
                        : "bg-[#F5F7FA] border-[#111827]/[0.06] text-[#111827] hover:border-[#111827]/15"
                    }`}
                  >
                    <div className="text-[11.5px] font-semibold">{opt.title}</div>
                    <div className="text-[9.5px] text-[#8E8E93]">
                      {opt.exp ? "Туршилтын" : "Үндсэн"}
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="studio-surface rounded-2xl px-4 py-3 flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <RainyLogo variant="blue-circle" size={28} />
              <div>
                <div className="text-xs font-bold tracking-[0.06em] text-[#111827]">RAINY STUDIO</div>
                <div className="text-[10.5px] text-[#8E8E93]">Rainydive v2.0.0 · Production</div>
              </div>
            </div>
            <div className="text-right space-y-0.5 text-[11px] text-[#111827]">
              <div className="flex items-center justify-end gap-1">
                <Mail className="w-3 h-3 text-[#1764FF]" />
                <span>business@rainy.studio</span>
              </div>
              <div className="flex items-center justify-end gap-1">
                <Phone className="w-3 h-3 text-[#1764FF]" />
                <span className="font-mono">90220101</span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
