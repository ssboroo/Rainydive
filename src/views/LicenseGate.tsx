import React, { useState } from "react";
import {
  CheckCircle2,
  KeyRound,
  Mail,
  Phone,
  RefreshCw,
  ShieldAlert,
  ArrowLeft,
} from "lucide-react";
import { RainyLogo, RainyWordmark } from "../components/RainyLogo";
import { bridge } from "../lib/bridge";
import type { LicenseStatusDto } from "../lib/types";

export function formatRemainingMn(seconds: number | null): string {
  if (seconds === null || seconds === undefined) return "Хугацаагүй";
  if (seconds <= 0) return "Дууссан";
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days} өдөр ${hours} цаг үлдлээ`;
  if (hours > 0) return `${hours} цаг ${mins} мин үлдлээ`;
  return `${Math.max(1, mins)} мин үлдлээ`;
}

interface LicenseGateProps {
  license: LicenseStatusDto;
  canClose?: boolean;
  onClose?: () => void;
  onUpdated: (dto: LicenseStatusDto) => void;
}

export const LicenseGate: React.FC<LicenseGateProps> = ({
  license,
  canClose = false,
  onClose,
  onUpdated,
}) => {
  const [keyInput, setKeyInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  const handleActivate = async (e: React.FormEvent) => {
    e.preventDefault();
    const clean = keyInput.trim().toUpperCase();
    if (!clean || busy) return;
    setBusy(true);
    setError(null);
    setSuccess(null);
    try {
      const updated = await bridge.activateLicenseKey(clean);
      onUpdated(updated);
      setSuccess("Лиценз амжилттай идэвхжлээ!");
      setKeyInput("");
      if (onClose) {
        setTimeout(() => onClose(), 800);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRefresh = async () => {
    if (refreshing) return;
    setRefreshing(true);
    setError(null);
    setSuccess(null);
    try {
      const updated = await bridge.refreshLicense();
      onUpdated(updated);
      if (updated.allowed) {
        setSuccess("Лицензийн төлөв баталгаажлаа.");
        if (onClose) setTimeout(() => onClose(), 600);
      } else {
        setError(updated.message_mn);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRefreshing(false);
    }
  };

  const isRevoked = license.status === "revoked";
  const isTrial = license.status === "trial";

  return (
    <div className="frosted-card w-[380px] min-h-[420px] px-5 py-4 flex flex-col justify-between select-none">
      {/* Header */}
      <div className="flex items-center justify-between" data-tauri-drag-region>
        <div className="flex items-center gap-2">
          <RainyLogo size={26} />
          <RainyWordmark />
        </div>
        {canClose && onClose && (
          <button
            type="button"
            onClick={onClose}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-semibold bg-white/80 text-[#111827] border border-[#111827]/[0.08] hover:bg-white transition"
          >
            <ArrowLeft className="w-3 h-3" />
            <span>Буцах</span>
          </button>
        )}
      </div>

      {/* Body */}
      <div className="my-3 space-y-3">
        <div className="flex items-start gap-2.5 rounded-2xl bg-white/75 border border-[#111827]/[0.07] p-3">
          <div
            className={`w-9 h-9 rounded-xl flex items-center justify-center shrink-0 ${
              isTrial
                ? "bg-[#1764FF]/10 text-[#1764FF]"
                : "bg-rose-500/10 text-rose-600"
            }`}
          >
            {isTrial ? <KeyRound className="w-4.5 h-4.5" /> : <ShieldAlert className="w-4.5 h-4.5" />}
          </div>
          <div>
            <h2 className="text-[13.5px] font-bold text-[#111827]">
              {isTrial
                ? "Лицензийн түлхүүр оруулах"
                : isRevoked
                  ? "Лиценз цуцлагдсан"
                  : "Туршилтын хугацаа дууслаа"}
            </h2>
            <p className="text-[11.5px] text-[#8E8E93] mt-0.5 leading-snug">
              {isTrial
                ? `3 хоногийн туршилт: ${formatRemainingMn(license.remaining_seconds)}. Бүрэн хувилбар идэвхжүүлэхийн тулд түлхүүрээ оруулна уу.`
                : license.message_mn}
            </p>
          </div>
        </div>

        <form onSubmit={handleActivate} className="space-y-2.5">
          <div>
            <label className="block text-[11px] font-semibold text-[#111827] mb-1">
              Лицензийн түлхүүр
            </label>
            <input
              type="text"
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value.toUpperCase())}
              placeholder="RAINY-XXXX-XXXX-XXXX"
              autoFocus
              className="w-full px-3.5 py-2.5 rounded-xl bg-white/90 border border-[#111827]/[0.12] text-[13px] font-mono tracking-wider text-[#111827] placeholder-[#8E8E93] focus:outline-none focus:ring-2 focus:ring-[#1764FF]/40 focus:border-[#1764FF]"
            />
          </div>

          {error && (
            <div className="rounded-xl bg-rose-500/10 border border-rose-500/20 px-3 py-2 text-[11.5px] text-rose-700 leading-snug">
              {error}
            </div>
          )}

          {success && (
            <div className="rounded-xl bg-emerald-500/10 border border-emerald-500/20 px-3 py-2 text-[11.5px] text-emerald-700 flex items-center gap-1.5">
              <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
              <span>{success}</span>
            </div>
          )}

          <div className="flex items-center gap-2">
            <button
              type="submit"
              disabled={busy || !keyInput.trim()}
              className="flex-1 py-2.5 rounded-xl bg-[#1764FF] text-white text-[12.5px] font-semibold hover:bg-[#1252D6] disabled:opacity-50 transition"
            >
              {busy ? "Шалгаж байна..." : "Идэвхжүүлэх"}
            </button>
            <button
              type="button"
              onClick={handleRefresh}
              disabled={refreshing}
              title="Сервертэй дахин шалгах"
              className="px-3 py-2.5 rounded-xl bg-white/85 border border-[#111827]/[0.1] text-[#111827] text-[12px] font-semibold hover:bg-white disabled:opacity-50 inline-flex items-center gap-1.5 transition"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`} />
              <span>Дахин шалгах</span>
            </button>
          </div>
        </form>
      </div>

      {/* RAINY STUDIO Contact Footer */}
      <div className="pt-2.5 border-t border-[#111827]/[0.07] flex flex-col items-center gap-1 text-[11px] text-[#8E8E93]">
        <div className="font-semibold text-[#111827]">RAINY STUDIO · Лиценз авах бол холбогдоно уу</div>
        <div className="flex items-center gap-3">
          <span className="inline-flex items-center gap-1">
            <Mail className="w-3 h-3 text-[#1764FF]" />
            business@rainy.studio
          </span>
          <span className="inline-flex items-center gap-1">
            <Phone className="w-3 h-3 text-[#1764FF]" />
            90220101
          </span>
        </div>
        <div className="text-[10px] text-[#8E8E93]/80">
          Төхөөрөмжийн ID: <span className="font-mono">{license.machine_id_short}</span>
        </div>
      </div>
    </div>
  );
};
