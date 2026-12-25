import React from "react";
import {
  Activity,
  CheckCircle2,
  FlaskConical,
  OctagonAlert,
  RefreshCw,
  Shield,
  ShieldCheck,
} from "lucide-react";
import type { AppStateSnapshot, JournalEntry } from "../lib/types";

interface AgentJournalProps {
  state: AppStateSnapshot;
  journal: JournalEntry[];
  onToggleDryRun: () => void;
  onEmergencyStop: () => void;
  onResetStop: () => void;
}

export const AgentJournal: React.FC<AgentJournalProps> = ({
  state,
  journal,
  onToggleDryRun,
  onEmergencyStop,
  onResetStop,
}) => {
  const entries = [...journal].reverse();

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold text-[#111827]">Агентын хамгаалалт ба Журнал</h2>
          <p className="text-xs text-[#8E8E93]">
            Алхмын хязгаар, давталт илрүүлэгч, Prompt-Injection хамгаалалт ба Dry-Run хяналт.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onToggleDryRun}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium border transition ${
              state.dry_run
                ? "bg-amber-500/15 text-amber-700 border-amber-500/35"
                : "bg-white text-[#111827] border-[#111827]/10 hover:bg-[#F5F7FA]"
            }`}
          >
            <FlaskConical className="w-3.5 h-3.5" />
            <span>Dry-Run: {state.dry_run ? "Асаалттай" : "Унтраалттай"}</span>
          </button>
          {state.emergency_stopped ? (
            <button
              type="button"
              onClick={onResetStop}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-emerald-600 text-white hover:bg-emerald-700 transition"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              <span>Сэргээх</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={onEmergencyStop}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-rose-500/10 text-rose-600 border border-rose-500/25 hover:bg-rose-500/15 transition"
            >
              <OctagonAlert className="w-3.5 h-3.5" />
              <span>Зогсоох</span>
            </button>
          )}
        </div>
      </div>

      {/* Telemetry Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
        <div className="studio-surface rounded-2xl p-4">
          <div className="flex items-center justify-between text-xs text-[#8E8E93] mb-1.5">
            <span>Алхмын хязгаар</span>
            <Activity className="w-4 h-4 text-[#1764FF]" />
          </div>
          <div className="text-xl font-bold font-mono text-[#111827]">
            {state.steps_used} <span className="text-sm font-normal text-[#8E8E93]">/ {state.step_budget}</span>
          </div>
          <p className="text-[11px] text-[#8E8E93] mt-1">Хэтэрвэл автоматаар зогсоно</p>
        </div>

        <div className="studio-surface rounded-2xl p-4">
          <div className="flex items-center justify-between text-xs text-[#8E8E93] mb-1.5">
            <span>Давталт ба Timeout</span>
            <ShieldCheck className="w-4 h-4 text-emerald-600" />
          </div>
          <div className="text-xl font-bold text-emerald-600">Идэвхтэй</div>
          <p className="text-[11px] text-[#8E8E93] mt-1">Ижил үйлдэл давтагдахыг хориглоно</p>
        </div>

        <div className="studio-surface rounded-2xl p-4">
          <div className="flex items-center justify-between text-xs text-[#8E8E93] mb-1.5">
            <span>Prompt-Injection шүүлт</span>
            <Shield className="w-4 h-4 text-[#1764FF]" />
          </div>
          <div className="text-xl font-bold text-[#1764FF]">Идэвхтэй</div>
          <p className="text-[11px] text-[#8E8E93] mt-1">Дэлгэцийн текстийг өгөгдөл гэж тусгаарлана</p>
        </div>
      </div>

      {/* Structured Journal */}
      <div className="studio-surface rounded-2xl p-5">
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-[#8E8E93]">
            Бүтэцлэгдсэн Журнал ({entries.length} бичлэг)
          </h3>
          <span className="text-[11px] text-[#8E8E93]">
            Нууц түлхүүр, аудио, дэлгэцийн зураг хадгалахгүй
          </span>
        </div>

        <div className="space-y-2">
          {entries.map((entry) => (
            <div
              key={entry.id}
              className="rounded-xl p-3 bg-[#F5F7FA]/90 border border-[#111827]/[0.06] flex flex-col sm:flex-row sm:items-center justify-between gap-2"
            >
              <div>
                <div className="flex items-center gap-2 text-[11px]">
                  <span className="font-mono font-semibold text-[#1764FF]">Алхам #{entry.step_index}</span>
                  <span className="px-1.5 py-0.5 rounded bg-white border border-[#111827]/[0.07] text-[#111827]">
                    {entry.action_kind}
                  </span>
                  <span className="text-[#8E8E93]">{entry.outcome}</span>
                </div>
                <p className="text-xs text-[#111827] mt-1">{entry.summary_mn}</p>
              </div>
              <div className="flex items-center gap-1.5 text-[11px] text-[#8E8E93] shrink-0">
                <CheckCircle2 className="w-3.5 h-3.5 text-[#1764FF]" />
                <span className="font-mono">
                  {new Date(entry.timestamp).toLocaleTimeString("mn-MN")}
                </span>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
