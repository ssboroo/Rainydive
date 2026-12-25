import React, { useState } from "react";
import { AudioWaveform, Lock, Plus, Sparkles, Trash2 } from "lucide-react";
import type { AppSettings, AppStateSnapshot, CustomPhrase } from "../lib/types";

interface PersonalizationProps {
  state: AppStateSnapshot;
  settings: AppSettings;
  phrases: CustomPhrase[];
  onSavePhrase: (p: CustomPhrase) => Promise<void>;
  onDeletePhrase: (id: string) => Promise<void>;
  onSaveSettings: (s: AppSettings) => Promise<void>;
}

export const Personalization: React.FC<PersonalizationProps> = ({
  state,
  settings,
  phrases,
  onSavePhrase,
  onDeletePhrase,
  onSaveSettings,
}) => {
  const [name, setName] = useState("");
  const [trigger, setTrigger] = useState("");
  const [action, setAction] = useState("");

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !trigger.trim() || !action.trim()) return;
    await onSavePhrase({
      id: "phrase-" + Date.now(),
      name: name.trim(),
      trigger: trigger.trim(),
      action_command: action.trim(),
      enabled: true,
    });
    setName("");
    setTrigger("");
    setAction("");
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Custom Phrases CRUD */}
        <div className="lg:col-span-7 studio-surface rounded-2xl p-5 space-y-4">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-[#1764FF]" />
            <h2 className="text-sm font-semibold text-[#111827]">Миний хэллэг ({phrases.length})</h2>
          </div>

          <form onSubmit={(e) => void handleAdd(e)} className="grid grid-cols-1 sm:grid-cols-3 gap-2">
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Нэр (ж.нь: Тайлан)"
              className="h-9 px-3 rounded-xl bg-white border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
            />
            <input
              value={trigger}
              onChange={(e) => setTrigger(e.target.value)}
              placeholder="Хэлэх үг"
              className="h-9 px-3 rounded-xl bg-white border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
            />
            <div className="flex gap-1.5">
              <input
                value={action}
                onChange={(e) => setAction(e.target.value)}
                placeholder="Гүйцэтгэх команд"
                className="flex-1 min-w-0 h-9 px-3 rounded-xl bg-white border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] focus:outline-none focus:border-[#1764FF]"
              />
              <button
                type="submit"
                className="h-9 px-3 rounded-xl bg-[#1764FF] text-white text-xs font-semibold flex items-center gap-1 hover:bg-[#1252D6] transition shrink-0"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>Нэмэх</span>
              </button>
            </div>
          </form>

          <div className="space-y-2">
            {phrases.map((p) => (
              <div
                key={p.id}
                className="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.06]"
              >
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-[#111827]">{p.name}</div>
                  <div className="text-[11px] text-[#8E8E93] mt-0.5">
                    «{p.trigger}» → <span className="text-[#1764FF] font-medium">{p.action_command}</span>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => void onDeletePhrase(p.id)}
                  title="Устгах"
                  className="p-1.5 rounded-lg text-[#8E8E93] hover:text-rose-600 hover:bg-rose-500/10 transition"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        </div>

        {/* Voice Profile & Offline Speech Model */}
        <div className="lg:col-span-5 space-y-4">
          <div className="studio-surface rounded-2xl p-5 space-y-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <AudioWaveform className="w-4 h-4 text-[#1764FF]" />
                <h2 className="text-sm font-semibold text-[#111827]">Миний хоолой</h2>
              </div>
              <span className="inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-full bg-emerald-500/12 text-emerald-700 border border-emerald-500/25">
                <Lock className="w-2.5 h-2.5" />
                DPAPI шифрлэгдсэн
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2 text-xs">
              <div className="p-3 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06]">
                <div className="text-[11px] text-[#8E8E93]">Эзэмшигч</div>
                <div className="text-[#111827] font-semibold mt-0.5">{state.voice_profile.owner_name}</div>
              </div>
              <div className="p-3 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06]">
                <div className="text-[11px] text-[#8E8E93]">Хоолойн дээж</div>
                <div className="text-[#1764FF] font-mono font-semibold mt-0.5">
                  {state.voice_profile.samples_count} бичлэг
                </div>
              </div>
            </div>
            <p className="text-[11px] text-[#8E8E93] leading-relaxed">
              speaker.json нь Windows DPAPI (CryptProtectData)-аар шифрлэгдэж, зөвхөн таны компьютерт хадгалагдана.
            </p>
          </div>

          <div className="studio-surface rounded-2xl p-5 space-y-2.5">
            <h2 className="text-sm font-semibold text-[#111827]">Офлайн яриа таних загвар</h2>
            <button
              type="button"
              onClick={() =>
                void onSaveSettings({ ...settings, offline_speech_model: "whisper_mn" })
              }
              className={`w-full p-3 rounded-xl text-left border transition ${
                settings.offline_speech_model === "whisper_mn"
                  ? "bg-[#1764FF]/[0.08] border-[#1764FF]/40"
                  : "bg-[#F5F7FA]/80 border-[#111827]/[0.06] hover:border-[#111827]/15"
              }`}
            >
              <div className="text-xs font-semibold text-[#111827]">Whisper MN (Үндсэн · Зөвлөмж)</div>
              <div className="text-[11px] text-[#8E8E93] mt-0.5">
                Шууд горим болон офлайн монгол яриаг тогтвортой танина.
              </div>
            </button>

            <button
              type="button"
              onClick={() =>
                void onSaveSettings({
                  ...settings,
                  offline_speech_model: "moonshine_mn_experimental",
                })
              }
              className={`w-full p-3 rounded-xl text-left border transition ${
                settings.offline_speech_model === "moonshine_mn_experimental"
                  ? "bg-amber-500/10 border-amber-500/40"
                  : "bg-[#F5F7FA]/80 border-[#111827]/[0.06] hover:border-[#111827]/15"
              }`}
            >
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-[#111827]">Moonshine MN</span>
                <span className="text-[10px] font-medium px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-700">
                  Туршилтын
                </span>
              </div>
              <div className="text-[11px] text-[#8E8E93] mt-0.5">
                Анхаар: Moonshine сонгоход шууд урсгал (live streaming) түр унтарна.
              </div>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
