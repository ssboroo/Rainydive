import React, { useState } from "react";
import { Cpu, KeyRound, Mail, Phone, ShieldCheck, Trash2 } from "lucide-react";
import { RainyLogo } from "../components/RainyLogo";
import type { AppSettings, AppStateSnapshot, CloudSttProvider } from "../lib/types";

interface SettingsPrivacyProps {
  state: AppStateSnapshot;
  settings: AppSettings;
  onSaveSettings: (s: AppSettings) => Promise<void>;
  onSaveApiKey: (provider: string, key: string) => Promise<void>;
  onClearApiKeys: () => Promise<void>;
}

const PROVIDERS = [
  { id: "gemini", label: "Google Gemini", hint: "AIza..." },
  { id: "openai", label: "OpenAI", hint: "sk-..." },
  { id: "claude", label: "Anthropic Claude", hint: "sk-ant-..." },
];

export const SettingsPrivacy: React.FC<SettingsPrivacyProps> = ({
  state,
  settings,
  onSaveSettings,
  onSaveApiKey,
  onClearApiKeys,
}) => {
  const [inputs, setInputs] = useState<Record<string, string>>({});
  const [savedNotice, setSavedNotice] = useState<string | null>(null);

  const handleSaveKey = async (provider: string) => {
    const val = (inputs[provider] ?? "").trim();
    if (!val) return;
    await onSaveApiKey(provider, val);
    setInputs((prev) => ({ ...prev, [provider]: "" }));
    setSavedNotice(`${provider.toUpperCase()} түлхүүрийг шифрлэн хадгаллаа`);
    setTimeout(() => setSavedNotice(null), 3000);
  };

  const isOffline = settings.mode === "offline";

  return (
    <div className="h-full overflow-y-auto px-5 py-3.5 space-y-3">
      {/* Offline Privacy Shield */}
      <div className="studio-surface rounded-2xl px-4 py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div className="flex items-start gap-3">
          <div className="w-10 h-10 rounded-2xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center shrink-0">
            <ShieldCheck className="w-5 h-5 text-emerald-600" />
          </div>
          <div>
            <h2 className="text-sm font-semibold text-[#111827]">Офлайн тэргүүн нууцлалын бамбай</h2>
            <p className="text-xs text-[#8E8E93] mt-0.5 leading-relaxed">
              Офлайн горимд ямар ч аудио, дэлгэцийн зураг эсвэл текст гадаад сервер рүү илгээгдэхгүй.
              «Рэйни» сэрээх үг үргэлж эхлээд дотооддоо шүүгдэнэ.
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
          className={`shrink-0 px-4 py-2 rounded-xl text-xs font-semibold border transition ${
            isOffline
              ? "bg-emerald-500/10 text-emerald-700 border-emerald-500/25 hover:bg-emerald-500/15"
              : "bg-[#1764FF] text-white border-[#1764FF] hover:bg-[#1252D6]"
          }`}
        >
          {isOffline ? "Офлайн горим (Идэвхтэй)" : "Cloud Агент горим"}
        </button>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* DPAPI API Key Vault */}
        <div className="lg:col-span-7 studio-surface rounded-2xl p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <KeyRound className="w-4 h-4 text-[#1764FF]" />
              <h3 className="text-sm font-semibold text-[#111827]">API түлхүүрийн шифрлэгдсэн сан</h3>
            </div>
            <button
              type="button"
              onClick={() => void onClearApiKeys()}
              className="flex items-center gap-1 text-[11px] font-medium px-2.5 py-1 rounded-lg bg-rose-500/10 text-rose-600 border border-rose-500/20 hover:bg-rose-500/15 transition"
            >
              <Trash2 className="w-3 h-3" />
              <span>Түлхүүр арилгах</span>
            </button>
          </div>

          <p className="text-[11px] text-[#8E8E93]">
            Хамгаалалт: <span className="text-[#1764FF] font-mono font-medium">{state.secret_protection}</span>
          </p>

          <div className="space-y-2">
            {PROVIDERS.map((p) => {
              const configured = state.configured_providers.includes(p.id);
              return (
                <div
                  key={p.id}
                  className="p-3 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.06] space-y-2"
                >
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-medium text-[#111827]">{p.label}</span>
                    <span
                      className={`text-[10px] font-medium px-2 py-0.5 rounded-full ${
                        configured
                          ? "bg-emerald-500/12 text-emerald-700 border border-emerald-500/25"
                          : "bg-[#111827]/[0.05] text-[#8E8E93]"
                      }`}
                    >
                      {configured ? "Хадгалагдсан" : "Тохируулаагүй"}
                    </span>
                  </div>
                  <div className="flex gap-2">
                    <input
                      type="password"
                      value={inputs[p.id] ?? ""}
                      onChange={(e) => setInputs((prev) => ({ ...prev, [p.id]: e.target.value }))}
                      placeholder={`${p.hint} түлхүүр оруулах`}
                      className="flex-1 h-8 px-3 rounded-lg bg-white border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
                    />
                    <button
                      type="button"
                      onClick={() => void handleSaveKey(p.id)}
                      className="h-8 px-3 rounded-lg bg-[#1764FF] text-white text-xs font-medium hover:bg-[#1252D6] transition"
                    >
                      Хадгалах
                    </button>
                  </div>
                </div>
              );
            })}
          </div>

          {savedNotice && (
            <div className="text-xs text-emerald-700 bg-emerald-500/10 border border-emerald-500/25 rounded-xl px-3 py-2">
              {savedNotice}
            </div>
          )}
        </div>

        {/* Right Column: Cloud STT + System Diagnostics + RAINY STUDIO About */}
        <div className="lg:col-span-5 space-y-3">
          <div className="studio-surface rounded-2xl p-3.5 space-y-2">
            <h3 className="text-sm font-semibold text-[#111827]">Cloud яриа танилт (STT)</h3>
            <div className="space-y-1.5">
              {(
                [
                  { id: "gemini", title: "Gemini STT (Үндсэн)", note: "API түлхүүрээр шууд ажиллана", exp: false },
                  { id: "open_ai", title: "OpenAI STT (Үндсэн)", note: "Whisper / GPT-4o Transcribe", exp: false },
                  { id: "chirp3_experimental", title: "Google Chirp 3", note: "OAuth токен гараар шинэчилнэ", exp: true },
                ] as { id: CloudSttProvider; title: string; note: string; exp: boolean }[]
              ).map((opt) => {
                const selected = settings.cloud_stt_provider === opt.id;
                return (
                  <button
                    type="button"
                    key={opt.id}
                    onClick={() => void onSaveSettings({ ...settings, cloud_stt_provider: opt.id })}
                    className={`w-full p-2.5 rounded-xl text-left border transition ${
                      selected
                        ? "bg-[#1764FF]/[0.08] border-[#1764FF]/40"
                        : "bg-[#F5F7FA]/80 border-[#111827]/[0.06] hover:border-[#111827]/15"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-medium text-[#111827]">{opt.title}</span>
                      {opt.exp && (
                        <span className="text-[10px] font-medium px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-700">
                          Туршилтын
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-[#8E8E93] mt-0.5">{opt.note}</div>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="studio-surface rounded-2xl p-3.5 space-y-1.5">
            <div className="flex items-center gap-2">
              <Cpu className="w-4 h-4 text-[#1764FF]" />
              <h3 className="text-sm font-semibold text-[#111827]">Системийн оношилгоо</h3>
            </div>
            <div className="space-y-1 text-xs">
              <div className="flex justify-between">
                <span className="text-[#8E8E93]">Яаралтай зогсоох товч</span>
                <span className="font-mono font-medium text-rose-600">{settings.emergency_hotkey}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#8E8E93]">Ганц хувь хамгаалалт</span>
                <span className="text-emerald-700 font-medium">Named Mutex идэвхтэй</span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#8E8E93]">Цөм / Интерфэйс</span>
                <span className="font-mono text-[#111827]">Tauri v2 · Rust + React</span>
              </div>
            </div>
          </div>

          {/* Official RAINY STUDIO Contact / About Card */}
          <div className="studio-surface rounded-2xl px-4 py-3 flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <RainyLogo variant="blue-circle" size={32} />
              <div>
                <div className="text-xs font-bold tracking-[0.06em] text-[#111827]">RAINY STUDIO</div>
                <div className="text-[11px] text-[#8E8E93]">Rainydive v2.0 · Албан ёсны холбоо</div>
              </div>
            </div>
            <div className="text-right space-y-0.5 text-[11px] text-[#111827]">
              <div className="flex items-center justify-end gap-1.5">
                <Mail className="w-3 h-3 text-[#1764FF]" />
                <span>business@rainy.studio</span>
              </div>
              <div className="flex items-center justify-end gap-1.5">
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
