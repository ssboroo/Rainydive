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
  Send,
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
  AiBrainMode,
  AiBrainStatus,
  CloudAiPreset,
  RainyVoiceStatus,
  SpeechEngineStatus,
  LicenseStatusDto,
  TelegramStatus,
} from "../lib/types";
import { formatRemainingMn } from "./LicenseGate";

interface SettingsPrivacyProps {
  state: AppStateSnapshot;
  settings: AppSettings;
  onSaveSettings: (s: AppSettings) => Promise<void>;
  onSaveApiKey: (provider: string, key: string) => Promise<void>;
  onClearApiKeys: () => Promise<void>;
  license?: LicenseStatusDto | null;
  onLicenseUpdated?: (dto: LicenseStatusDto) => void;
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
  license = null,
  onLicenseUpdated,
  onReopenOnboarding,
}) => {
  const [licKeyInput, setLicKeyInput] = useState("");
  const [licBusy, setLicBusy] = useState(false);
  const [licNote, setLicNote] = useState<{ ok: boolean; text: string } | null>(null);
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
  const [rainyVoice, setRainyVoice] = useState<RainyVoiceStatus | null>(null);
  const [voiceDownloading, setVoiceDownloading] = useState(false);
  const [voicePackNote, setVoicePackNote] = useState<string | null>(null);
  const [aiStatus, setAiStatus] = useState<AiBrainStatus | null>(null);
  const [aiMode, setAiMode] = useState<AiBrainMode>("auto");
  const [aiPreset, setAiPreset] = useState<CloudAiPreset>("groq");
  const [aiBaseUrl, setAiBaseUrl] = useState("https://api.groq.com/openai/v1");
  const [aiCloudModel, setAiCloudModel] = useState("llama-3.3-70b-versatile");
  const [aiKeyInput, setAiKeyInput] = useState("");
  const [ollamaUrl, setOllamaUrl] = useState("http://127.0.0.1:11434");
  const [ollamaModel, setOllamaModel] = useState("qwen2.5:7b");
  const [ollamaModels, setOllamaModels] = useState<string[]>([]);
  const [aiAutoListen, setAiAutoListen] = useState(true);
  const [aiBusy, setAiBusy] = useState(false);
  const [aiNote, setAiNote] = useState<string | null>(null);
  const [tgStatus, setTgStatus] = useState<TelegramStatus | null>(null);
  const [tgEnabled, setTgEnabled] = useState(false);
  const [tgTokenInput, setTgTokenInput] = useState("");
  const [tgChatIdInput, setTgChatIdInput] = useState("");
  const [tgBusy, setTgBusy] = useState(false);
  const [tgNote, setTgNote] = useState<string | null>(null);

  useEffect(() => {
    let unsubProgress: (() => void) | undefined;
    void Promise.all([
      bridge.listAudioDevices(),
      bridge.getModels(),
      bridge.getAutostart(),
      bridge.getVoicePrefs(),
      bridge.getSpeechEngineStatus(),
      bridge.getRainyVoiceStatus(),
      bridge.getTelegramStatus(),
      bridge.getAiBrainStatus(),
    ]).then(([devs, mods, auto, prefs, eng, rv, tg, ai]) => {
      setEngine(eng);
      setRainyVoice(rv);
      setAiStatus(ai);
      setAiMode(ai.mode);
      setAiPreset(ai.cloud_preset);
      setAiBaseUrl(ai.cloud_base_url);
      setAiCloudModel(ai.cloud_model);
      setOllamaUrl(ai.ollama_url);
      setOllamaModel(ai.ollama_model);
      setOllamaModels(ai.ollama_models);
      setAiAutoListen(ai.auto_listen);
      setTgStatus(tg);
      setTgEnabled(tg.enabled);
      setTgChatIdInput(tg.paired_chat_id ? String(tg.paired_chat_id) : "");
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


  const handleDownloadVoicePack = async () => {
    if (voiceDownloading) return;
    setVoiceDownloading(true);
    setVoicePackNote("RAINY Хоолой 6 багц татаж байна (~188 MB)…");
    try {
      const updated = await bridge.downloadRainyVoices();
      setRainyVoice(updated);
      setVoicePackNote("Бүх 6 RAINY монгол хоолой амжилттай суулаа!");
    } catch (e) {
      setVoicePackNote(e instanceof Error ? e.message : String(e));
    } finally {
      setVoiceDownloading(false);
    }
  };

  const applyCloudPreset = (preset: CloudAiPreset) => {
    setAiPreset(preset);
    if (preset === "open_ai") {
      setAiBaseUrl("https://api.openai.com/v1");
      setAiCloudModel("gpt-4o-mini");
    } else if (preset === "groq") {
      setAiBaseUrl("https://api.groq.com/openai/v1");
      setAiCloudModel("llama-3.3-70b-versatile");
    } else if (preset === "gemini") {
      setAiBaseUrl("https://generativelanguage.googleapis.com/v1beta/openai");
      setAiCloudModel("gemini-2.5-flash");
    }
  };

  const handleProbeOllama = async () => {
    setAiBusy(true);
    setAiNote(null);
    try {
      const mods = await bridge.probeOllamaModels(ollamaUrl);
      setOllamaModels(mods);
      if (mods.length > 0 && !mods.includes(ollamaModel)) {
        setOllamaModel(mods[0]);
      }
      setAiNote(mods.length > 0 ? `Ollama холбогдлоо · ${mods.length} загвар олдлоо` : "Ollama ажиллаж байна, гэхдээ загвар суугаагүй байна");
    } catch (e) {
      setAiNote(e instanceof Error ? e.message : String(e));
    } finally {
      setAiBusy(false);
    }
  };

  const persistAiBrain = async (overrides?: {
    mode?: AiBrainMode;
    autoListen?: boolean;
  }) => {
    setAiBusy(true);
    setAiNote(null);
    try {
      const updated = await bridge.saveAiBrainConfig({
        mode: overrides?.mode ?? aiMode,
        cloudPreset: aiPreset,
        cloudBaseUrl: aiBaseUrl,
        cloudModel: aiCloudModel,
        cloudApiKey: aiKeyInput.trim() || null,
        ollamaUrl,
        ollamaModel,
        autoListen: overrides?.autoListen ?? aiAutoListen,
      });
      setAiStatus(updated);
      setAiMode(updated.mode);
      setAiAutoListen(updated.auto_listen);
      setOllamaModels(updated.ollama_models);
      setAiKeyInput("");
      setAiNote("RAINY AI Тархи тохиргоо шифрлэн хадгаллаа");
      return updated;
    } catch (e) {
      setAiNote(e instanceof Error ? e.message : String(e));
      return null;
    } finally {
      setAiBusy(false);
    }
  };

  const handleSaveAiBrain = async () => {
    await persistAiBrain();
  };

  const handleSaveTelegram = async (overrideEnabled?: boolean) => {
    if (tgBusy) return;
    setTgBusy(true);
    setTgNote(null);
    const nextEnabled = overrideEnabled ?? tgEnabled;
    const parsedChat = tgChatIdInput.trim() ? Number(tgChatIdInput.trim()) : null;
    const chatId = parsedChat !== null && Number.isFinite(parsedChat) ? Math.trunc(parsedChat) : null;
    try {
      const updated = await bridge.saveTelegramConfig(
        nextEnabled,
        tgTokenInput.trim() || null,
        chatId
      );
      setTgStatus(updated);
      setTgEnabled(updated.enabled);
      setTgTokenInput("");
      setTgChatIdInput(updated.paired_chat_id ? String(updated.paired_chat_id) : "");
      setTgNote(
        updated.bot_username
          ? `Хадгаллаа · Холбогдсон: @${updated.bot_username}`
          : "Telegram тохиргоо хадгаллаа"
      );
    } catch (e) {
      setTgNote(e instanceof Error ? e.message : String(e));
    } finally {
      setTgBusy(false);
    }
  };

  const handleTestTelegram = async () => {
    if (tgBusy) return;
    setTgBusy(true);
    try {
      const msg = await bridge.testTelegramMessage();
      setTgNote(msg);
    } catch (e) {
      setTgNote(e instanceof Error ? e.message : String(e));
    } finally {
      setTgBusy(false);
    }
  };

  const handleClearTelegram = async () => {
    if (tgBusy) return;
    setTgBusy(true);
    try {
      const cleared = await bridge.clearTelegramToken();
      setTgStatus(cleared);
      setTgEnabled(false);
      setTgTokenInput("");
      setTgChatIdInput("");
      setTgNote("Telegram токен устгалаа");
    } finally {
      setTgBusy(false);
    }
  };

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
      {/* Row 0: License & 3-Day Trial Card */}
      <div className="studio-surface rounded-2xl px-4 py-3 space-y-2.5">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
          <div className="flex items-start gap-3">
            <div className="w-9 h-9 rounded-2xl bg-[#1764FF]/10 border border-[#1764FF]/20 flex items-center justify-center shrink-0">
              <KeyRound className="w-4.5 h-4.5 text-[#1764FF]" />
            </div>
            <div>
              <div className="flex items-center gap-2 flex-wrap">
                <h2 className="text-[13px] font-semibold text-[#111827]">Лиценз ба Туршилт</h2>
                {license && (
                  <span
                    className={`px-2 py-0.5 rounded-full text-[10.5px] font-semibold ${
                      license.status === "active"
                        ? "bg-emerald-500/15 text-emerald-700"
                        : license.status === "trial"
                          ? "bg-[#1764FF]/12 text-[#1764FF]"
                          : "bg-rose-500/15 text-rose-700"
                    }`}
                  >
                    {license.status === "active"
                      ? "Идэвхтэй лиценз"
                      : license.status === "trial"
                        ? "3 хоногийн туршилт"
                        : license.status === "revoked"
                          ? "Цуцлагдсан"
                          : "Хугацаа дууссан"}
                  </span>
                )}
                {license?.is_lifetime && (
                  <span className="px-2 py-0.5 rounded-full text-[10.5px] font-semibold bg-amber-500/15 text-amber-700">
                    Хугацаагүй
                  </span>
                )}
              </div>
              <p className="text-[11.5px] text-[#8E8E93] mt-0.5 leading-snug">
                {license
                  ? `${license.message_mn}${
                      license.masked_key ? ` · Түлхүүр: ${license.masked_key}` : ""
                    }${
                      !license.is_lifetime && license.remaining_seconds !== null
                        ? ` · ${formatRemainingMn(license.remaining_seconds)}`
                        : ""
                    }${license.customer_name ? ` · ${license.customer_name}` : ""}`
                  : "Лицензийн төлөв шалгаж байна..."}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              disabled={licBusy}
              onClick={async () => {
                setLicBusy(true);
                setLicNote(null);
                try {
                  const dto = await bridge.refreshLicense();
                  onLicenseUpdated?.(dto);
                  setLicNote({ ok: dto.allowed, text: dto.message_mn });
                } catch (e) {
                  setLicNote({ ok: false, text: e instanceof Error ? e.message : String(e) });
                } finally {
                  setLicBusy(false);
                }
              }}
              className="px-3 py-1.5 rounded-xl text-[11.5px] font-semibold bg-white/80 text-[#111827] border border-[#111827]/[0.1] hover:bg-white disabled:opacity-50 transition"
            >
              Дахин шалгах
            </button>
            {license?.status === "active" && (
              <button
                type="button"
                disabled={licBusy}
                onClick={async () => {
                  setLicBusy(true);
                  setLicNote(null);
                  try {
                    const dto = await bridge.deactivateLicense();
                    onLicenseUpdated?.(dto);
                    setLicNote({ ok: true, text: "Энэ төхөөрөмжөөс лицензийг салгалаа." });
                  } catch (e) {
                    setLicNote({ ok: false, text: e instanceof Error ? e.message : String(e) });
                  } finally {
                    setLicBusy(false);
                  }
                }}
                className="px-3 py-1.5 rounded-xl text-[11.5px] font-semibold bg-rose-500/10 text-rose-700 border border-rose-500/20 hover:bg-rose-500/15 disabled:opacity-50 transition"
              >
                Салгах
              </button>
            )}
          </div>
        </div>

        <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-2">
          <input
            type="text"
            value={licKeyInput}
            onChange={(e) => setLicKeyInput(e.target.value.toUpperCase())}
            placeholder="RAINY-XXXX-XXXX-XXXX"
            className="flex-1 px-3 py-1.5 rounded-xl bg-white/90 border border-[#111827]/[0.12] text-[12px] font-mono tracking-wider text-[#111827] placeholder-[#8E8E93] focus:outline-none focus:ring-2 focus:ring-[#1764FF]/30"
          />
          <button
            type="button"
            disabled={licBusy || !licKeyInput.trim()}
            onClick={async () => {
              const clean = licKeyInput.trim().toUpperCase();
              if (!clean) return;
              setLicBusy(true);
              setLicNote(null);
              try {
                const dto = await bridge.activateLicenseKey(clean);
                onLicenseUpdated?.(dto);
                setLicKeyInput("");
                setLicNote({ ok: true, text: "Лиценз амжилттай идэвхжлээ!" });
              } catch (e) {
                setLicNote({ ok: false, text: e instanceof Error ? e.message : String(e) });
              } finally {
                setLicBusy(false);
              }
            }}
            className="px-4 py-1.5 rounded-xl bg-[#1764FF] text-white text-[12px] font-semibold hover:bg-[#1252D6] disabled:opacity-50 transition"
          >
            {licBusy ? "Шалгаж байна..." : "Идэвхжүүлэх"}
          </button>
        </div>

        {licNote && (
          <div
            className={`text-[11.5px] px-3 py-1.5 rounded-xl border ${
              licNote.ok
                ? "bg-emerald-500/10 border-emerald-500/20 text-emerald-700"
                : "bg-rose-500/10 border-rose-500/20 text-rose-700"
            }`}
          >
            {licNote.text}
          </div>
        )}
      </div>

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
                      <span className="text-xs font-semibold text-[#111827] shrink-0">{m.name_mn}</span>
                      <span
                        className={
                          "text-[10px] font-medium px-1.5 py-0.5 rounded shrink-0 " +
                          (m.experimental
                            ? "bg-amber-500/15 text-amber-700"
                            : m.id === "whisper-mn-finetuned"
                              ? "bg-[#1764FF]/10 text-[#1764FF]"
                              : "bg-[#111827]/[0.06] text-[#8E8E93]")
                        }
                      >
                        {m.id === "moonshine-mn"
                          ? "Moonshine"
                          : m.experimental
                            ? "Тусгай"
                            : m.id === "whisper-mn-finetuned"
                              ? "Зөвлөмж"
                              : "Нэмэлт"}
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
                      title={
                        m.id === "moonshine-mn"
                          ? "models/moonshine-mn хавтас руу enc.int8.onnx, dec.int8.onnx, mn_bpe.model хуулна уу"
                          : "models хавтас руу rainy-mn.bin файлыг хуулна уу"
                      }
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
              {rainyVoice && (
                <div className="px-2.5 py-1.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06] space-y-1.5">
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="text-[10.5px] font-medium text-[#111827]">
                      RAINY Хоолой (Офлайн)
                    </span>
                    <span
                      className={
                        "text-[9.5px] font-semibold px-1.5 py-0.5 rounded " +
                        (rainyVoice.runtime_available && rainyVoice.active_voice_ready
                          ? "bg-emerald-500/12 text-emerald-700"
                          : "bg-amber-500/12 text-amber-700")
                      }
                    >
                      {rainyVoice.runtime_available && rainyVoice.active_voice_ready
                        ? "RAINY Хоолой (Офлайн)"
                        : "RAINY Cloud Хоолой"}
                    </span>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <select
                      aria-label="RAINY Хоолой сонгох"
                      value={voice.tts_voice ?? rainyVoice.active_voice}
                      onChange={(e) => void saveVoice({ ...voice, tts_voice: e.target.value })}
                      className="flex-1 h-7 px-2 rounded-lg bg-white border border-[#111827]/10 text-[11px] text-[#111827] focus:outline-none focus:border-[#1764FF]"
                    >
                      {rainyVoice.voices.map((v) => (
                        <option key={v.id} value={v.id} disabled={!v.installed}>
                          {v.name_mn} {v.installed ? "" : "(татаагүй)"}
                        </option>
                      ))}
                    </select>
                    {rainyVoice.voices.some((v) => !v.installed) && (
                      <button
                        type="button"
                        disabled={voiceDownloading}
                        onClick={() => void handleDownloadVoicePack()}
                        className="h-7 px-2 rounded-lg bg-white border border-[#1764FF]/30 text-[10px] font-semibold text-[#1764FF] hover:bg-[#1764FF]/10 transition disabled:opacity-50 shrink-0"
                      >
                        {voiceDownloading ? "Татаж…" : "6 хоолой"}
                      </button>
                    )}
                  </div>
                  {voicePackNote && <div className="text-[10px] text-[#1764FF]">{voicePackNote}</div>}
                </div>
              )}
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

      {/* Row 2.4: RAINY AI Brain (Cloud AI API + Offline Ollama) */}
      <div className="rounded-2xl bg-white/85 border border-[#111827]/[0.07] shadow-[0_8px_24px_-16px_rgba(15,23,42,0.18)] p-3.5 space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <div className="w-7 h-7 rounded-xl bg-[#1764FF]/10 text-[#1764FF] flex items-center justify-center">
              <Sparkles className="w-3.5 h-3.5" />
            </div>
            <div>
              <div className="text-xs font-semibold text-[#111827]">RAINY AI Тархи · Ярилцах горим</div>
              <div className="text-[10.5px] text-[#8E8E93]">
                Cloud AI API (OpenAI / Groq / Gemini) болон Офлайн Ollama хосолсон монгол ярианы тархи
              </div>
            </div>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <span
              className={
                "text-[10px] font-semibold px-2 py-0.5 rounded-full " +
                (aiStatus?.has_cloud_key || aiStatus?.ollama_online
                  ? "bg-emerald-500/12 text-emerald-700"
                  : "bg-[#111827]/[0.06] text-[#8E8E93]")
              }
            >
              {aiStatus?.ollama_online
                ? "Ollama бэлэн"
                : aiStatus?.has_cloud_key
                  ? "Cloud AI бэлэн"
                  : "Тохируулаагүй"}
            </span>
          </div>
        </div>

        {/* Mode selector */}
        <div className="grid grid-cols-3 gap-1.5">
          {([
            ["auto", "Автомат (Cloud → Ollama)"],
            ["cloud_only", "Зөвхөн Cloud AI"],
            ["ollama_only", "Зөвхөн Офлайн Ollama"],
          ] as const).map(([m, label]) => (
            <button
              key={m}
              type="button"
              disabled={aiBusy}
              onClick={() => {
                setAiMode(m);
                void persistAiBrain({ mode: m });
              }}
              className={
                "h-7 rounded-xl text-[11px] font-semibold border transition " +
                (aiMode === m
                  ? "bg-[#1764FF]/10 border-[#1764FF]/45 text-[#1764FF]"
                  : "bg-[#F5F7FA] border-[#111827]/[0.06] text-[#8E8E93] hover:text-[#111827]")
              }
            >
              {label}
            </button>
          ))}
        </div>

        <button
          type="button"
          disabled={aiBusy}
          onClick={() => {
            const next = !aiAutoListen;
            setAiAutoListen(next);
            void persistAiBrain({ autoListen: next });
          }}
          className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06] text-left"
        >
          <div>
            <div className="text-[11px] font-semibold text-[#111827]">Автомат сонсох горим</div>
            <div className="text-[10.5px] text-[#8E8E93]">
              Апп нээгдэхэд микрофоныг автоматаар асааж, яриаг шууд танина
            </div>
          </div>
          <span
            className={
              "relative inline-flex h-5 w-9 shrink-0 rounded-full transition " +
              (aiAutoListen ? "bg-[#1764FF]" : "bg-[#111827]/15")
            }
          >
            <span
              className={
                "absolute top-0.5 h-4 w-4 rounded-full bg-white shadow-sm transition " +
                (aiAutoListen ? "left-4" : "left-0.5")
              }
            />
          </span>
        </button>

        {/* Cloud AI API */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-2">
          <div className="md:col-span-3 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">Cloud үйлчилгээ</label>
            <select
              value={aiPreset}
              onChange={(e) => applyCloudPreset(e.target.value as CloudAiPreset)}
              className="w-full h-8 px-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
            >
              <option value="groq">Groq</option>
              <option value="open_ai">OpenAI</option>
              <option value="gemini">Google Gemini</option>
              <option value="custom">Custom OpenAI API</option>
            </select>
          </div>
          <div className="md:col-span-3 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">Base URL</label>
            <input
              type="text"
              value={aiBaseUrl}
              onChange={(e) => setAiBaseUrl(e.target.value)}
              className="w-full h-8 px-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
            />
          </div>
          <div className="md:col-span-3 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">Загвар (Model)</label>
            <input
              type="text"
              value={aiCloudModel}
              onChange={(e) => setAiCloudModel(e.target.value)}
              className="w-full h-8 px-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
            />
          </div>
          <div className="md:col-span-3 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">
              API Түлхүүр {aiStatus?.has_cloud_key ? "· Хадгалагдсан" : ""}
            </label>
            <input
              type="password"
              value={aiKeyInput}
              onChange={(e) => setAiKeyInput(e.target.value)}
              placeholder={aiStatus?.has_cloud_key ? "•••••••• (шинэчлэх)" : "sk-... / gsk_..."}
              className="w-full h-8 px-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
            />
          </div>
        </div>

        {/* Offline Ollama */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-2">
          <div className="md:col-span-4 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">Офлайн Ollama URL</label>
            <input
              type="text"
              value={ollamaUrl}
              onChange={(e) => setOllamaUrl(e.target.value)}
              className="w-full h-8 px-2.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
            />
          </div>
          <div className="md:col-span-4 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">Ollama загвар</label>
            {ollamaModels.length > 0 ? (
              <select
                value={ollamaModel}
                onChange={(e) => setOllamaModel(e.target.value)}
                className="w-full h-8 px-2 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
              >
                {ollamaModels.map((m) => (
                  <option key={m} value={m}>{m}</option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                value={ollamaModel}
                onChange={(e) => setOllamaModel(e.target.value)}
                placeholder="qwen2.5:7b"
                className="w-full h-8 px-2.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
              />
            )}
          </div>
          <div className="md:col-span-2 flex items-end">
            <button
              type="button"
              disabled={aiBusy}
              onClick={() => void handleProbeOllama()}
              className="w-full h-8 px-2 rounded-xl bg-[#F5F7FA] border border-[#1764FF]/30 text-[#1764FF] text-[11px] font-semibold hover:bg-[#1764FF]/10 transition disabled:opacity-50"
            >
              Загвар шалгах
            </button>
          </div>
          <div className="md:col-span-2 flex items-end">
            <button
              type="button"
              disabled={aiBusy}
              onClick={() => void handleSaveAiBrain()}
              className="w-full h-8 px-2 rounded-xl bg-[#1764FF] text-white text-[11px] font-semibold hover:bg-[#1252D6] transition disabled:opacity-50"
            >
              {aiBusy ? "Хадгалж…" : "Хадгалах"}
            </button>
          </div>
        </div>
        {aiNote && <div className="text-[10.5px] text-[#1764FF]">{aiNote}</div>}
      </div>

      {/* Row 2.5: Telegram Bot Remote Control */}
      <div className="rounded-2xl bg-white/85 border border-[#111827]/[0.07] shadow-[0_8px_24px_-16px_rgba(15,23,42,0.18)] p-3.5 space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <div className="w-7 h-7 rounded-xl bg-[#1764FF]/10 text-[#1764FF] flex items-center justify-center">
              <Send className="w-3.5 h-3.5" />
            </div>
            <div>
              <div className="text-xs font-semibold text-[#111827]">Telegram Бот · Алсын удирдлага</div>
              <div className="text-[10.5px] text-[#8E8E93]">
                Гар утаснаасаа Telegram-аар команд илгээж компьютерээ удирдана (DPAPI шифрлэлттэй)
              </div>
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <span
              className={
                "text-[10px] font-semibold px-2 py-0.5 rounded-full " +
                (tgStatus?.connected
                  ? "bg-emerald-500/12 text-emerald-700"
                  : tgStatus?.last_error
                    ? "bg-rose-500/12 text-rose-600"
                    : "bg-[#111827]/[0.06] text-[#8E8E93]")
              }
            >
              {tgStatus?.connected
                ? `Холбогдсон: @${tgStatus.bot_username ?? "bot"}`
                : tgStatus?.last_error
                  ? "Алдаатай"
                  : "Салсан"}
            </span>
            <button
              type="button"
              aria-label="Telegram бот идэвхжүүлэх"
              aria-pressed={tgEnabled}
              disabled={tgBusy}
              onClick={() => {
                const next = !tgEnabled;
                setTgEnabled(next);
                void handleSaveTelegram(next);
              }}
              className={`w-9 h-5 rounded-full p-0.5 transition flex items-center ${
                tgEnabled ? "bg-[#1764FF] justify-end" : "bg-[#111827]/15 justify-start"
              }`}
            >
              <span className="w-4 h-4 rounded-full bg-white shadow-sm" />
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-12 gap-2">
          <div className="md:col-span-6 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">
              Bot Token (@BotFather) {tgStatus?.has_token ? "· Хадгалагдсан" : ""}
            </label>
            <input
              type="password"
              value={tgTokenInput}
              onChange={(e) => setTgTokenInput(e.target.value)}
              placeholder={tgStatus?.has_token ? "•••••••••••• (шинэчлэх бол оруулна уу)" : "123456789:AAH..."}
              className="w-full h-8 px-2.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
            />
          </div>
          <div className="md:col-span-4 space-y-1">
            <label className="text-[10.5px] font-medium text-[#111827]">
              Зөвшөөрсөн Chat ID (сонголтоор)
            </label>
            <input
              type="text"
              value={tgChatIdInput}
              onChange={(e) => setTgChatIdInput(e.target.value)}
              placeholder="Хоосон бол /start-аар холбогдоно"
              className="w-full h-8 px-2.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
            />
          </div>
          <div className="md:col-span-2 flex items-end">
            <button
              type="button"
              disabled={tgBusy}
              onClick={() => void handleSaveTelegram()}
              className="w-full h-8 px-2.5 rounded-xl bg-[#1764FF] text-white text-[11px] font-semibold hover:bg-[#1252D6] transition disabled:opacity-50"
            >
              {tgBusy ? "Шалгаж…" : "Шалгах & Хадгалах"}
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 text-[10.5px] text-[#8E8E93]">
          <span>
            Хоосон үлдээвэл таны бот руу эхний <code className="px-1 py-0.5 rounded bg-[#F5F7FA] text-[#111827]">/start</code> илгээсэн утас автоматаар эзэмшигчээр холбогдоно.
          </span>
          <div className="flex items-center gap-1.5">
            {tgStatus?.has_token && tgStatus?.paired_chat_id && (
              <button
                type="button"
                disabled={tgBusy}
                onClick={() => void handleTestTelegram()}
                className="px-2 py-1 rounded-lg bg-[#F5F7FA] border border-[#1764FF]/25 text-[#1764FF] font-semibold hover:bg-[#1764FF]/10 transition"
              >
                Туршилтын мессеж илгээх
              </button>
            )}
            {tgStatus?.has_token && (
              <button
                type="button"
                disabled={tgBusy}
                onClick={() => void handleClearTelegram()}
                className="px-2 py-1 rounded-lg bg-rose-500/10 text-rose-600 font-semibold hover:bg-rose-500/15 transition"
              >
                Токен устгах
              </button>
            )}
          </div>
        </div>
        {(tgNote || tgStatus?.last_error) && (
          <div className={`text-[10.5px] ${tgStatus?.last_error && !tgNote ? "text-rose-600" : "text-[#1764FF]"}`}>
            {tgNote ?? tgStatus?.last_error}
          </div>
        )}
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
                <div className="text-[10.5px] text-[#8E8E93]">Rainydive v2.2.0 · Production · Apache-2.0</div>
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
