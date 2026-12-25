import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  CheckCircle2,
  Eye,
  FlaskConical,
  Monitor,
  OctagonAlert,
  Play,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import { bridge } from "../lib/bridge";
import type {

  AppStateSnapshot,
  GoalRiskLevel,
  GoalTaskState,
  JournalEntry,
  ScreenInspection,
  StepPhase,
} from "../lib/types";

interface AgentJournalProps {
  state: AppStateSnapshot;
  journal: JournalEntry[];
  onToggleDryRun: () => void;
  onEmergencyStop: () => void;
  onResetStop: () => void;
}

const PHASES: { id: StepPhase; label: string }[] = [
  { id: "observe", label: "Ажиглах" },
  { id: "plan", label: "Төлөвлөх" },
  { id: "risk_gate", label: "Эрсдэл" },
  { id: "act", label: "Гүйцэтгэх" },
  { id: "verify", label: "Баталгаажуулах" },
];

const EXAMPLES = [
  "Тооны машин нээгээд 25+75 бод",
  "Тэмдэглэл нээгээд сануулга бич",
  "Цонхыг зүүн тийш наагаад дуу чангал",
  "Файлуудыг устга",
];

const RISK_MN: Record<GoalRiskLevel, string> = { low: "Бага", medium: "Дунд", high: "Өндөр" };

function statusTone(status: string): string {
  switch (status) {
    case "awaiting_approval":
      return "bg-amber-500/12 text-amber-700 border-amber-500/30";
    case "rejected":
    case "cancelled":
    case "failed":
      return "bg-rose-500/10 text-rose-600 border-rose-500/25";
    case "dry_run":
      return "bg-[#1764FF]/10 text-[#1764FF] border-[#1764FF]/25";
    case "approved":
      return "bg-emerald-500/10 text-emerald-700 border-emerald-500/25";
    default:
      return "bg-white text-[#4B5563] border-[#111827]/[0.08]";
  }
}

function phaseTone(phase: StepPhase): string {
  switch (phase) {
    case "observe":
      return "bg-[#1764FF]/10 text-[#1764FF]";
    case "plan":
      return "bg-indigo-500/10 text-indigo-600";
    case "risk_gate":
      return "bg-amber-500/12 text-amber-700";
    case "act":
      return "bg-emerald-500/10 text-emerald-700";
    default:
      return "bg-sky-500/10 text-sky-700";
  }
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const AgentJournal: React.FC<AgentJournalProps> = ({
  state,
  journal,
  onToggleDryRun,
  onEmergencyStop,
  onResetStop,
}) => {
  const [goal, setGoal] = useState(EXAMPLES[0]);
  const [task, setTask] = useState<GoalTaskState | null>(null);
  const [inspection, setInspection] = useState<ScreenInspection | null>(null);
  const [visibleCount, setVisibleCount] = useState(0);
  const [busy, setBusy] = useState(false);
  const [inspecting, setInspecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const revealToken = useRef(0);

  const reveal = useCallback(async (total: number, from: number) => {
    const token = ++revealToken.current;
    setVisibleCount(from);
    for (let i = from + 1; i <= total; i++) {
      await sleep(170);
      if (revealToken.current !== token) return;
      setVisibleCount(i);
    }
  }, []);

  useEffect(() => {
    void bridge.getAgentState().then((s) => {
      if (s.task_id) {
        setTask(s);
        setVisibleCount(s.events.length);
      }
    });
    void bridge.inspectScreen().then(setInspection).catch(() => undefined);
  }, []);

  // Emergency stop cancels any pending approval; refresh the task snapshot.
  useEffect(() => {
    if (state.emergency_stopped) {
      void bridge.getAgentState().then((s) => {
        setTask(s.task_id ? s : null);
        setVisibleCount(s.events.length);
      });
    }
  }, [state.emergency_stopped]);

  const applyResult = (r: GoalTaskState | (GoalTaskState & object), from: number) => {
    setTask(r as GoalTaskState);
    void reveal(r.events.length, from);
  };

  const runGoal = async (text?: string) => {
    const g = (text ?? goal).trim();
    if (!g || busy) return;
    setBusy(true);
    setError(null);
    try {
      const insp = await bridge.inspectScreen();
      setInspection(insp);
      const res = await bridge.runAgentGoal(g, state.dry_run);
      applyResult({ ...res, task_id: res.task_id || null, goal: res.goal || null, next_step: 0 }, 0);
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  };

  const inspect = async () => {
    setInspecting(true);
    setError(null);
    try {
      setInspection(await bridge.inspectScreen());
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setInspecting(false);
    }
  };

  const decide = async (approve: boolean) => {
    if (!task) return;
    const from = task.events.length;
    setBusy(true);
    setError(null);
    try {
      const res = approve ? await bridge.approveAgentStep() : await bridge.rejectAgentStep();
      applyResult({ ...res, task_id: res.task_id || null, goal: res.goal || null, next_step: 0 }, from);
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  };

  const events = task?.events ?? [];
  const shown = events.slice(0, visibleCount);
  const revealing = visibleCount < events.length;
  const pending = !state.emergency_stopped && !revealing ? task?.pending_approval ?? null : null;

  const activePhase: StepPhase | null = useMemo(() => {
    if (!shown.length) return null;
    return shown[shown.length - 1].phase;
  }, [shown]);

  const recentJournal = [...journal].reverse().slice(0, 3);

  return (
    <div className="h-full overflow-y-auto px-6 py-4 space-y-3">
      {/* Header */}
      <div className="flex items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold text-[#111827]">Ухаалаг агент ба Журнал</h2>
          <p className="text-xs text-[#8E8E93]">
            Ажиглах → Төлөвлөх → Эрсдэл → Гүйцэтгэх → Баталгаажуулах. Өндөр эрсдэлтэй алхам таны зөвшөөрөлгүйгээр хийгдэхгүй.
          </p>
        </div>
        <div className="flex items-center gap-2 shrink-0 text-[11px] text-[#8E8E93]">
          <span className="font-mono">
            Алхам {state.steps_used}/{state.step_budget}
          </span>
        </div>
      </div>

      {/* Goal runner bar */}
      <div className="studio-surface rounded-2xl p-3 space-y-2">
        <form
          className="flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void runGoal();
          }}
        >
          <input
            value={goal}
            onChange={(e) => setGoal(e.target.value)}
            placeholder="Зорилгоо бичнэ үү, ж: Тооны машин нээгээд 25+75 бод"
            disabled={state.emergency_stopped}
            className="flex-1 min-w-0 h-9 px-3 rounded-xl bg-white border border-[#111827]/10 text-xs text-[#111827] placeholder:text-[#8E8E93] outline-none focus:border-[#1764FF]/50 focus:ring-2 focus:ring-[#1764FF]/15 transition"
          />
          <button
            type="submit"
            disabled={busy || state.emergency_stopped || !goal.trim()}
            className="h-9 px-3.5 rounded-xl bg-[#1764FF] text-white text-xs font-semibold flex items-center gap-1.5 hover:bg-[#1252D6] disabled:opacity-50 transition"
          >
            <Play className="w-3.5 h-3.5 fill-white" />
            Ажиллуулах
          </button>
          <button
            type="button"
            onClick={onToggleDryRun}
            aria-pressed={state.dry_run}
            className={
              "h-9 px-3 rounded-xl text-xs font-medium border flex items-center gap-1.5 transition " +
              (state.dry_run
                ? "bg-amber-500/15 text-amber-700 border-amber-500/35"
                : "bg-white text-[#111827] border-[#111827]/10 hover:bg-[#F5F7FA]")
            }
          >
            <FlaskConical className="w-3.5 h-3.5" />
            Туршилт (Dry-Run){state.dry_run ? ": Асаалттай" : ""}
          </button>
          <button
            type="button"
            onClick={() => void inspect()}
            disabled={inspecting || state.emergency_stopped}
            className="h-9 px-3 rounded-xl text-xs font-medium bg-white text-[#111827] border border-[#111827]/10 hover:bg-[#F5F7FA] flex items-center gap-1.5 disabled:opacity-50 transition"
          >
            <Monitor className="w-3.5 h-3.5 text-[#1764FF]" />
            Дэлгэц шалгах
          </button>
          {state.emergency_stopped ? (
            <button
              type="button"
              onClick={onResetStop}
              className="h-9 px-3 rounded-xl text-xs font-semibold bg-emerald-600 text-white hover:bg-emerald-700 flex items-center gap-1.5 transition"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              Сэргээх
            </button>
          ) : (
            <button
              type="button"
              onClick={onEmergencyStop}
              className="h-9 px-3 rounded-xl text-xs font-semibold bg-rose-500/10 text-rose-600 border border-rose-500/25 hover:bg-rose-500/15 flex items-center gap-1.5 transition"
            >
              <OctagonAlert className="w-3.5 h-3.5" />
              Яаралтай зогсоох
            </button>
          )}
        </form>
        <div className="flex items-center gap-1.5 flex-wrap">
          <span className="text-[11px] text-[#8E8E93] mr-0.5">Жишээ:</span>
          {EXAMPLES.map((ex) => (
            <button
              key={ex}
              type="button"
              onClick={() => setGoal(ex)}
              className="px-2 py-0.5 rounded-full bg-white border border-[#111827]/[0.08] text-[11px] text-[#4B5563] hover:border-[#1764FF]/40 hover:text-[#1764FF] transition"
            >
              {ex}
            </button>
          ))}
        </div>
      </div>

      {error && (
        <div className="rounded-xl px-3 py-2 bg-rose-500/10 border border-rose-500/25 text-xs text-rose-700">{error}</div>
      )}

      {/* Screen & UI state + pipeline */}
      <div className="grid grid-cols-5 gap-3">
        <div className="studio-surface rounded-2xl p-3.5 col-span-2 min-w-0">
          <div className="flex items-center justify-between mb-2">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-[#8E8E93]">Дэлгэц ба UI төлөв</span>
            <Eye className="w-3.5 h-3.5 text-[#1764FF]" />
          </div>
          {inspection ? (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] text-[#8E8E93] shrink-0">Идэвхтэй цонх</span>
                <span className="text-xs font-medium text-[#111827] truncate">
                  {inspection.screen.active_window_title || "Тодорхойгүй"}
                </span>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] text-[#8E8E93]">Интерактив элемент</span>
                <span className="text-xs font-semibold font-mono text-[#111827]">
                  {inspection.interactive_count}
                  <span className="text-[#8E8E93] font-normal"> / {inspection.element_count}</span>
                </span>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] text-[#8E8E93]">Нууцлал</span>
                <span
                  className={
                    "inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium border " +
                    (inspection.screen.redacted
                      ? "bg-amber-500/12 text-amber-700 border-amber-500/30"
                      : "bg-emerald-500/10 text-emerald-700 border-emerald-500/25")
                  }
                >
                  {inspection.screen.redacted ? <ShieldAlert className="w-3 h-3" /> : <ShieldCheck className="w-3 h-3" />}
                  {inspection.privacy_status_mn}
                </span>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] text-[#8E8E93]">Эх сурвалж</span>
                <span className="text-[11px] font-mono text-[#4B5563]">
                  {inspection.ui.source} · {inspection.screen.width}×{inspection.screen.height}
                </span>
              </div>
              {inspection.screen.redacted && inspection.screen.redaction_reason && (
                <p className="text-[11px] text-amber-700 leading-snug">{inspection.screen.redaction_reason}</p>
              )}
            </div>
          ) : (
            <p className="text-xs text-[#8E8E93]">«Дэлгэц шалгах» дарж төлөвийг уншина уу.</p>
          )}
        </div>

        <div className="studio-surface rounded-2xl p-3.5 col-span-3 min-w-0 flex flex-col">
          <div className="flex items-center justify-between mb-2.5">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-[#8E8E93]">Агентын мөчлөг</span>
            <span className="text-[11px] text-[#8E8E93] truncate max-w-[60%]">
              {task?.goal ? "Зорилго: «" + task.goal + "»" : "Даалгавар эхлээгүй"}
            </span>
          </div>
          <div className="flex items-center gap-1">
            {PHASES.map((p) => {
              const reached = shown.some((e) => e.phase === p.id);
              const current = activePhase === p.id && (revealing || busy);
              return (
                <React.Fragment key={p.id}>
                  <div
                    className={
                      "flex-1 min-w-0 px-1 py-1.5 rounded-xl text-center text-[10.5px] font-medium border transition whitespace-nowrap " +
                      (current
                        ? "bg-[#1764FF] text-white border-[#1764FF]"
                        : reached
                        ? "bg-[#1764FF]/10 text-[#1764FF] border-[#1764FF]/20"
                        : "bg-white text-[#8E8E93] border-[#111827]/[0.07]")
                    }
                  >
                    <span className="block">{p.label}</span>
                  </div>
                  
                </React.Fragment>
              );
            })}
          </div>
          <p className="text-[11px] text-[#4B5563] mt-2.5 leading-snug line-clamp-2">
            {state.emergency_stopped
              ? "Яаралтай зогсоолт идэвхтэй — бүх алхам болон хүлээгдэж буй зөвшөөрөл цуцлагдсан."
              : task?.message_mn ?? "Зорилгоо бичээд «Ажиллуулах» дарна уу. Туршилтын горимд үйлдэл зөвхөн загварчлагдана."}
          </p>
        </div>
      </div>

      {/* Risk approval banner */}
      {pending && (
        <div className="rounded-2xl px-4 py-3 bg-amber-500/10 border border-amber-500/30 flex items-center justify-between gap-3">
          <div className="flex items-start gap-2.5 min-w-0">
            <ShieldAlert className="w-4 h-4 text-amber-600 shrink-0 mt-0.5" />
            <div className="min-w-0">
              <div className="text-xs font-semibold text-[#111827]">
                Эрсдэлийн зөвшөөрөл · Алхам #{pending.step_index}: {pending.action_summary}
              </div>
              <div className="text-[11px] text-[#4B5563] leading-snug">{pending.reason} Зөвшөөрөх үү?</div>
            </div>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => void decide(false)}
              disabled={busy}
              className="px-3 py-1.5 rounded-xl text-[11px] font-medium bg-white text-[#111827] border border-[#111827]/10 hover:bg-[#F5F7FA] flex items-center gap-1 transition"
            >
              <X className="w-3 h-3" />
              Татгалзах
            </button>
            <button
              type="button"
              onClick={() => void decide(true)}
              disabled={busy}
              className="px-3 py-1.5 rounded-xl text-[11px] font-semibold bg-[#1764FF] text-white hover:bg-[#1252D6] flex items-center gap-1 transition"
            >
              <Check className="w-3 h-3" />
              Зөвшөөрөх
            </button>
          </div>
        </div>
      )}

      {/* Step timeline */}
      <div className="studio-surface rounded-2xl p-4">
        <div className="flex items-center justify-between mb-2.5">
          <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#8E8E93]">
            Алхам алхмаар явц ({shown.length} үйл явдал)
          </h3>
          <span className="text-[11px] text-[#8E8E93]">Нууц түлхүүр, дэлгэцийн зураг хадгалахгүй</span>
        </div>
        {shown.length === 0 ? (
          <div className="rounded-xl px-3 py-4 bg-[#F5F7FA]/90 border border-dashed border-[#111827]/10 text-center text-xs text-[#8E8E93]">
            Одоогоор ажилласан даалгавар алга. Дээрх жишээнээс сонгоод «Ажиллуулах» дарна уу.
          </div>
        ) : (
          <ol className="relative space-y-1.5">
            {shown.map((ev) => (
              <li
                key={ev.task_id + "-" + ev.seq}
                className="rounded-xl px-3 py-2 bg-[#F5F7FA]/90 border border-[#111827]/[0.06] flex items-center gap-2.5"
              >
                <span className="font-mono text-[11px] font-semibold text-[#1764FF] w-7 shrink-0">
                  {ev.step_index > 0 ? "#" + ev.step_index : "•"}
                </span>
                <span className={"px-2 py-0.5 rounded-full text-[10.5px] font-medium shrink-0 w-[92px] text-center " + phaseTone(ev.phase)}>
                  {ev.phase_mn}
                </span>
                <p className="text-xs text-[#111827] flex-1 min-w-0 truncate" title={ev.summary_mn}>
                  {ev.summary_mn}
                </p>
                {ev.step_index > 0 && (
                  <span className="text-[10.5px] text-[#8E8E93] shrink-0">{RISK_MN[ev.risk_level]}</span>
                )}
                <span className={"px-2 py-0.5 rounded-full text-[10.5px] font-medium border shrink-0 " + statusTone(ev.status)}>
                  {ev.status_mn}
                </span>
              </li>
            ))}
          </ol>
        )}
      </div>

      {/* Recent journal */}
      <div className="studio-surface rounded-2xl px-4 py-3">
        <div className="flex items-center justify-between mb-1.5">
          <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#8E8E93]">Сүүлийн журналын бичлэг</h3>
          <span className="text-[11px] text-[#8E8E93]">Нийт {journal.length}</span>
        </div>
        <div className="space-y-1">
          {recentJournal.map((entry) => (
            <div key={entry.id} className="flex items-center gap-2 text-[11px]">
              <CheckCircle2 className="w-3 h-3 text-[#1764FF] shrink-0" />
              <span className="font-mono text-[#1764FF] shrink-0">#{entry.step_index}</span>
              <span className="text-[#111827] truncate flex-1">{entry.summary_mn}</span>
              <span className="text-[#8E8E93] shrink-0">{entry.outcome}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
