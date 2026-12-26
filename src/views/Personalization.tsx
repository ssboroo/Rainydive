import React, { useEffect, useState } from "react";
import { AudioWaveform, CheckCircle2, Lock, Mic, Plus, RotateCcw, Save, Sparkles, Trash2 } from "lucide-react";
import { bridge } from "../lib/bridge";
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

  // Interactive "Миний хоолой" state
  const [ownerName, setOwnerName] = useState(state.voice_profile.owner_name);
  const [samplesCount, setSamplesCount] = useState(state.voice_profile.samples_count);
  const [calibrated, setCalibrated] = useState(state.voice_profile.calibrated);
  const [recordingSample, setRecordingSample] = useState(false);
  const [voiceNote, setVoiceNote] = useState<string | null>(null);

  useEffect(() => {
    setOwnerName(state.voice_profile.owner_name);
    setSamplesCount(state.voice_profile.samples_count);
    setCalibrated(state.voice_profile.calibrated);
  }, [state.voice_profile]);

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

  const handleSaveOwner = async () => {
    const trimmed = ownerName.trim();
    if (!trimmed) return;
    const updated = await bridge.saveVoiceProfile(trimmed);
    setOwnerName(updated.owner_name);
    setVoiceNote("Эзэмшигчийн нэр хадгалагдлаа");
    setTimeout(() => setVoiceNote(null), 2500);
  };

  const handleRecordSample = async () => {
    if (recordingSample) return;
    setRecordingSample(true);
    setVoiceNote("«Рэйни, сайн байна уу» гэж тод хэлнэ үү... (2 сек)");
    await new Promise((r) => setTimeout(r, 1800));
    try {
      const updated = await bridge.enrollVoiceSample();
      setSamplesCount(updated.samples_count);
      setCalibrated(updated.calibrated);
      setVoiceNote(
        updated.calibrated
          ? "Таны хоолойн профайл бүрэн баталгаажлаа!"
          : `Дээж #${updated.samples_count} амжилттай бүртгэгдлээ (нийт 3 дээж хэрэгтэй)`
      );
    } finally {
      setRecordingSample(false);
    }
  };

  const handleResetVoice = async () => {
    const updated = await bridge.resetVoiceProfile();
    setSamplesCount(updated.samples_count);
    setCalibrated(updated.calibrated);
    setVoiceNote("Хоолойн дээжүүдийг цэвэрлэлээ");
    setTimeout(() => setVoiceNote(null), 2500);
  };

  const progressPct = Math.min(100, Math.round((samplesCount / 3) * 100));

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
                  className="p-1.5 rounded-lg text-[#8E8E93] hover:text-rose-600 hover:bg-rose-500/10 transition shrink-0"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        </div>

        {/* Right Column: Interactive Voiceprint + Offline Speech Engine */}
        <div className="lg:col-span-5 space-y-4">
          <div className="studio-surface rounded-2xl p-5 space-y-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <AudioWaveform className="w-4 h-4 text-[#1764FF]" />
                <h2 className="text-sm font-semibold text-[#111827]">Миний хоолой</h2>
              </div>
              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-700 text-[10.5px] font-medium">
                <Lock className="w-3 h-3" />
                <span>DPAPI</span>
              </span>
            </div>

            <p className="text-[11.5px] text-[#8E8E93] leading-relaxed">
              Өөрийн хоолойн 3 дээж бүртгэснээр өрөөнд өөр хүн «Рэйни» гэж дуудахад андуурч ажиллахаас сэргийлнэ.
            </p>

            {/* Owner name input + Save */}
            <div className="flex items-center gap-1.5">
              <input
                value={ownerName}
                onChange={(e) => setOwnerName(e.target.value)}
                placeholder="Эзэмшигчийн нэр"
                className="flex-1 min-w-0 h-8 px-3 rounded-xl bg-white border border-[#111827]/10 text-xs text-[#111827] focus:outline-none focus:border-[#1764FF]"
              />
              <button
                type="button"
                onClick={() => void handleSaveOwner()}
                className="h-8 px-3 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs font-medium text-[#111827] hover:border-[#1764FF]/40 flex items-center gap-1 transition shrink-0"
              >
                <Save className="w-3.5 h-3.5 text-[#1764FF]" />
                <span>Хадгалах</span>
              </button>
            </div>

            {/* Sample progress */}
            <div className="px-3 py-2.5 rounded-xl bg-[#F5F7FA] border border-[#111827]/[0.06] space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="text-[#8E8E93]">Бүртгэгдсэн дээж</span>
                <span className="font-semibold text-[#111827] flex items-center gap-1">
                  {calibrated && <CheckCircle2 className="w-3.5 h-3.5 text-emerald-600" />}
                  {samplesCount} / 3 бичлэг
                </span>
              </div>
              <div className="h-1.5 w-full rounded-full bg-[#111827]/10 overflow-hidden">
                <div
                  className={`h-full rounded-full transition-all ${
                    calibrated ? "bg-emerald-500" : "bg-[#1764FF]"
                  }`}
                  style={{ width: `${progressPct}%` }}
                />
              </div>
            </div>

            {/* Action buttons */}
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={recordingSample}
                onClick={() => void handleRecordSample()}
                className="flex-1 h-9 px-3 rounded-xl bg-[#1764FF] text-white text-xs font-semibold flex items-center justify-center gap-1.5 hover:bg-[#1252D6] disabled:opacity-60 transition"
              >
                <Mic className={`w-3.5 h-3.5 ${recordingSample ? "animate-pulse" : ""}`} />
                <span>{recordingSample ? "Бичиж байна..." : "Хоолойн дээж бичих"}</span>
              </button>
              <button
                type="button"
                disabled={samplesCount === 0 || recordingSample}
                onClick={() => void handleResetVoice()}
                title="Хоолойн дээж цэвэрлэх"
                className="h-9 px-3 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-xs font-medium text-[#8E8E93] hover:text-rose-600 hover:border-rose-500/30 disabled:opacity-40 flex items-center gap-1 transition"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                <span>Цэвэрлэх</span>
              </button>
            </div>

            {voiceNote && (
              <div className="text-[11px] font-medium text-[#1764FF]">{voiceNote}</div>
            )}
          </div>

          <div className="studio-surface rounded-2xl p-5 space-y-2.5">
            <h3 className="text-sm font-semibold text-[#111827]">Офлайн ярианы хөдөлгүүр</h3>
            <button
              type="button"
              onClick={() =>
                void onSaveSettings({
                  ...settings,
                  offline_speech_model: "whisper_mn",
                })
              }
              className={`w-full p-3 rounded-xl text-left border transition ${
                settings.offline_speech_model === "whisper_mn"
                  ? "bg-[#1764FF]/[0.08] border-[#1764FF]/40"
                  : "bg-[#F5F7FA]/80 border-[#111827]/[0.06] hover:border-[#111827]/15"
              }`}
            >
              <div className="text-xs font-semibold text-[#111827]">Whisper Монгол · Тусгай сургалттай (Үндсэн · Зөвлөмж)</div>
              <div className="text-[11px] text-[#8E8E93] mt-0.5">
                Blgn94/whisper-small-mn-v3 · суулгагчтай хамт бэлэн. Монгол кирилл яриа болон командыг өндөр нарийвчлалтай танина.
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
                <span className="text-xs font-semibold text-[#111827]">Moonshine MN · ONNX</span>
                <span className="text-[10px] font-medium px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-700">
                  Сонголт
                </span>
              </div>
              <div className="text-[11px] text-[#8E8E93] mt-0.5">
                orgilj/moonshine-mn · int8 ONNX · whisper.cpp биш. Загвар дутуу бол Whisper руу автоматаар шилжинэ.
              </div>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
