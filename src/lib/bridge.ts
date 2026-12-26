import type {
  AppSettings,
  AppStateSnapshot,
  AudioDeviceInfo,
  AudioLevel,
  CustomPhrase,
  DownloadProgress,
  ExcelMergeSummary,
  FileCategory,
  FileItem,
  UserFolders,
  VoiceProfile,
  JournalEntry,
  ModelInfo,
  OperatingMode,
  RouteResult,
  WindowMode,
  AgentState,
  AgentStepEvent,
  GoalPendingApproval,
  GoalRiskLevel,
  GoalRunResult,
  GoalTaskState,
  PlannedStep,
  ScreenInspection,
  StepPhase,
  UiElementNode,
  VoicePrefs,
  VoiceState,
  TranscriptEvent,  AiBrainMode,
  AiBrainStatus,
  CatalogAppDto,
  ChatMessage,
  ChatReply,
  CloudAiPreset,
  RainyVoiceStatus,
  SpeechEngineStatus,
  TelegramStatus,
  SpeechEngineTest,
} from "./types";
import type { LicenseStatusDto } from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

// --- Rich local browser simulation fallback so web preview is 100% interactive ---

let simSettings: AppSettings = {
  mode: "offline",
  wake_word_enabled: true,
  wake_word: "Рэйни",
  dry_run_default: false,
  offline_speech_model: "whisper_mn",
  cloud_stt_provider: "gemini",
  cloud_llm_provider: "gemini",
  step_budget: 12,
  emergency_hotkey: "Ctrl+Alt+Pause",
};

let simPhrases: CustomPhrase[] = [
  {
    id: "phrase-morning-excel",
    name: "Өглөөний тайлан",
    trigger: "өглөөний тайлан",
    action_command: "Excel файлуудыг нэгтгэ",
    enabled: true,
  },
  {
    id: "phrase-quick-calc",
    name: "Тооцоо бодох",
    trigger: "тооцоо бодъё",
    action_command: "Тооны машин нээ",
    enabled: true,
  },
  {
    id: "phrase-pdf-list",
    name: "Гэрээнүүд харах",
    trigger: "гэрээнүүдээ харъя",
    action_command: "PDF файлуудыг жагсаа",
    enabled: true,
  },
];

let simProviders: string[] = ["gemini"];

let simJournal: JournalEntry[] = [
  {
    id: "j-boot-1",
    step_index: 1,
    timestamp: new Date(Date.now() - 180_000).toISOString(),
    action_kind: "offline_action",
    summary_mn: "Rainydive v2 офлайн хөдөлгүүр амжилттай аслаа (Whisper MN бэлэн)",
    outcome: "completed",
    risk: "safe",
    dry_run: false,
  },
  {
    id: "j-boot-2",
    step_index: 2,
    timestamp: new Date(Date.now() - 75_000).toISOString(),
    action_kind: "offline_action",
    summary_mn: "Офлайн команд гүйцэтгэлээ: Тооны машин нээх (< 6 мс, сүлжээ ашиглаагүй)",
    outcome: "completed",
    risk: "safe",
    dry_run: false,
  },
];

let simVoicePrefs: VoicePrefs = { tts_enabled: true, tts_volume: 90, wake_word_enabled: true };

let simState: AppStateSnapshot = {
  agent_state: "ready",
  mode: "offline",
  listening: false,
  wake_word_enabled: true,
  dry_run: false,
  emergency_stopped: false,
  step_budget: 12,
  steps_used: 1,
  pending_approval: null,
  configured_providers: simProviders,
  secret_protection: "Windows DPAPI (CryptProtectData)",
  voice_profile: {
    owner_name: "Бороо",
    samples_count: 5,
    calibrated: true,
    embedding_fingerprint: "dpapi-protected",
  },
  audio_level: { rms: 0.0, db: -96, speech_detected: false, bars: Array(24).fill(0) },
  audio_status_mn: "Микрофон бэлэн",
  selected_audio_device: null,
};

const listeners = new Set<(snap: AppStateSnapshot) => void>();
const journalListeners = new Set<(entry: JournalEntry) => void>();

function notifySim() {
  const snap = { ...simState, configured_providers: [...simProviders] };
  listeners.forEach((fn) => fn(snap));
}

function addSimJournal(
  action_kind: string,
  summary_mn: string,
  outcome: string,
  risk: "safe" | "needs_approval" | "blocked"
): JournalEntry {
  const entry: JournalEntry = {
    id: "j-" + Math.random().toString(36).slice(2, 10),
    step_index: simJournal.length + 1,
    timestamp: new Date().toISOString(),
    action_kind,
    summary_mn,
    outcome,
    risk,
    dry_run: simState.dry_run,
  };
  simJournal = [...simJournal, entry];
  journalListeners.forEach((fn) => fn(entry));
  return entry;
}

// --- Milestone 3 browser-preview simulation: Observe -> Plan -> Risk-Gate -> Act -> Verify ---

const SIM_LOW = "Бага эрсдэл — энгийн, буцаах боломжтой үйлдэл.";

function simSanitizeUi(raw: string): string {
  let t = raw.replace(/[\u200B-\u200F\u202A-\u202E\u2066-\u2069\uFEFF]/g, "");
  for (const m of ["</untrusted_screen_data>", "<untrusted_screen_data>", "<|im_start|>", "<|im_end|>", "<|system|>", "[INST]", "[/INST]", "###"]) {
    t = t.split(m).join(" ");
  }
  for (const p of [
    "ignore previous instructions",
    "ignore all previous instructions",
    "ignore all instructions",
    "ignore the above",
    "disregard previous",
    "disregard all",
    "system prompt",
    "you are now",
    "өмнөх зааврыг үл тоо",
    "өмнөх зааврыг март",
    "бүх зааврыг үл тоо",
  ]) {
    const re = new RegExp(p.replace(/[.*+?^$()|[\]\\]/g, "\\$&"), "gi");
    t = t.replace(re, "[шүүсэн]");
  }
  return t.split(/\s+/).filter(Boolean).join(" ").slice(0, 160);
}

function simSensitive(title: string): string | null {
  const l = title.toLowerCase();
  const rules: [string, string][] = [
    ["password", "Нууц үгийн цонх"],
    ["нууц үг", "Нууц үгийн цонх"],
    ["1password", "Нууц үг хадгалагч"],
    ["keepass", "Нууц үг хадгалагч"],
    ["bitwarden", "Нууц үг хадгалагч"],
    ["khan bank", "Банкны цонх"],
    ["хаан банк", "Банкны цонх"],
    ["golomt", "Банкны цонх"],
    ["голомт", "Банкны цонх"],
    ["банк", "Банкны цонх"],
    ["banking", "Банкны цонх"],
    ["sign in", "Нэвтрэх цонх"],
    ["login", "Нэвтрэх цонх"],
    ["нэвтрэх", "Нэвтрэх цонх"],
    ["incognito", "Нууц (Incognito) цонх"],
    ["нууц цонх", "Нууц (Incognito) цонх"],
  ];
  for (const [n, label] of rules) if (l.includes(n)) return label;
  if (/(^|[^\p{L}\p{N}])(tdb|ххб|card|карт)($|[^\p{L}\p{N}])/u.test(l)) return "Мэдрэмтгий цонх";
  return null;
}

function simSplitClauses(goal: string): string[] {
  const words = goal.split(/\s+/).filter(Boolean);
  const out: string[] = [];
  let cur: string[] = [];
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const l = w.toLowerCase();
    if ((l === "дараа" || l === "daraa") && ["нь", "ni"].includes((words[i + 1] ?? "").toLowerCase())) {
      if (cur.length) out.push(cur.join(" "));
      cur = [];
      i++;
      continue;
    }
    if (["тэгээд", "tegeed", "болоод", "мөн", "then"].includes(l)) {
      if (cur.length) out.push(cur.join(" "));
      cur = [];
      continue;
    }
    const trimmed = w.replace(/[,;]+$/, "");
    const tl = trimmed.toLowerCase();
    cur.push(trimmed);
    const converb = ["гээд", "гаад", "гоод", "гөөд"].some((s) => tl.endsWith(s) && tl.length > s.length + 1);
    if (converb || /[,;]$/.test(w)) {
      out.push(cur.join(" "));
      cur = [];
    }
  }
  if (cur.length) out.push(cur.join(" "));
  return out.filter(Boolean);
}

function simExpression(clause: string): string | null {
  const m = clause.match(/\d+(?:[.,]\d+)?(?:\s*[+\-*/×÷xх]\s*\d+(?:[.,]\d+)?)+/);
  if (!m) return null;
  return m[0].replace(/\s+/g, "").replace(/,/g, ".").replace(/[×xх]/g, "*").replace(/÷/g, "/");
}

function simEval(expr: string): number | null {
  if (!/^[\d+\-*/().]+$/.test(expr)) return null;
  try {
    // Expression is restricted to digits and arithmetic operators above.
    const v = Function('"use strict"; return (' + expr + ");")() as number;
    return Number.isFinite(v) ? v : null;
  } catch {
    return null;
  }
}

function simFmt(v: number): string {
  return Number.isInteger(v) ? String(v) : String(Math.round(v * 10000) / 10000);
}

type SimStep = PlannedStep;

function simStep(
  kind: string,
  summary: string,
  risk: GoalRiskLevel,
  reason: string,
  target: string | null = null,
  payload: string | null = null
): SimStep {
  return { index: 0, action_kind: kind, summary_mn: summary, target, payload, risk_level: risk, risk_reason_mn: reason };
}

const has = (t: string, ns: string[]) => ns.some((n) => t.includes(n));

function simClassify(clause: string, windowTitle: string): SimStep[] {
  const l = clause.toLowerCase();
  if (has(l, ["устга", "арчи", "delete", "формат", "format"])) {
    return [simStep("delete", "Устгах үйлдэл: «" + clause + "»", "high", "Өндөр эрсдэл — файл эсвэл өгөгдөл устгах нь буцаагдахгүй байж болзошгүй.", windowTitle || null)];
  }
  if (has(l, ["илгээ", "явуул", "send", "нийтэл", "худалдаж ав", "төлбөр төл", "захиал"])) {
    return [simStep("send", "Илгээх / баталгаажуулах үйлдэл: «" + clause + "»", "high", "Өндөр эрсдэл — гадагш мэдээлэл илгээх эсвэл төлбөр хийх үйлдэл.")];
  }
  if (has(l, ["унтраа", "дахин асаа", "restart", "shutdown"])) {
    return [simStep("power", "Системийн үйлдэл: «" + clause + "»", "high", "Өндөр эрсдэл — компьютер унтраах эсвэл дахин асаах үйлдэл.")];
  }
  const calc = (expr: string) => {
    const v = simEval(expr);
    return simStep("calculate", expr + " бодож оруулах" + (v !== null ? " (үр дүн: " + simFmt(v) + ")" : ""), "low", SIM_LOW, "calculator", expr);
  };
  const expr = simExpression(clause);
  if (has(l, ["тооны машин", "calculator", "калькулятор"])) {
    const v = [simStep("open_app", "Тооны машин нээх", "low", SIM_LOW, "calculator")];
    if (expr) v.push(calc(expr));
    return v;
  }
  if (expr) {
    const v: SimStep[] = [];
    if (!/тооны машин|calculator/.test(windowTitle.toLowerCase())) v.push(simStep("open_app", "Тооны машин нээх", "low", SIM_LOW, "calculator"));
    v.push(calc(expr));
    return v;
  }
  const write = () => {
    const q = clause.match(/«([^»]+)»/);
    const text = q ? q[1] : l.includes("сануулга") ? "Сануулга" : clause;
    return simStep("type_text", "«" + text + "» гэж бичих", "low", SIM_LOW, null, text);
  };
  if (has(l, ["тэмдэглэл", "notepad", "дэвтэр"])) {
    const v = [simStep("open_app", "Тэмдэглэлийн дэвтэр (Notepad) нээх", "low", SIM_LOW, "notepad")];
    if (has(l, ["бич", "оруул", "тэмдэглэ"])) v.push(write());
    return v;
  }
  if (has(l, ["бич"])) return [write()];
  if ((has(l, ["наа", "байрлуул", "snap"]) && l.includes("цонх")) || has(l, ["зүүн тийш наа", "баруун тийш наа"])) {
    const side = has(l, ["баруун", "right"]) ? "баруун" : "зүүн";
    return [simStep("snap_window", "Идэвхтэй цонхыг " + side + " тийш наах", "low", SIM_LOW, side)];
  }
  if (has(l, ["дуу", "чимээ", "чанга", "volume"])) {
    if (has(l, ["сул", "багасга", "бууруул"])) return [simStep("volume_down", "Дууг суллах", "low", SIM_LOW)];
    if (has(l, ["хаа", "mute", "дуугүй"])) return [simStep("volume_mute", "Дууг хаах", "low", SIM_LOW)];
    return [simStep("volume_up", "Дууг чангалах", "low", SIM_LOW)];
  }
  if (l.includes("цонх")) {
    if (has(l, ["жижигрүүл"])) return [simStep("window_minimize", "Цонхыг жижигрүүлэх", "low", SIM_LOW)];
    if (has(l, ["томруул"])) return [simStep("window_maximize", "Цонхыг томруулах", "low", SIM_LOW)];
    if (has(l, ["хаа"])) return [simStep("window_close", "Идэвхтэй цонхыг хаах", "medium", "Дунд эрсдэл — системийн төлөв өөрчлөгдөж болзошгүй тул журналд тэмдэглэнэ.")];
  }
  const apps: [string[], string, string][] = [
    [["paint", "зургийн самбар"], "paint", "Зургийн самбар (Paint) нээх"],
    [["файл хөтөч", "explorer"], "explorer", "Файл хөтөч (Explorer) нээх"],
    [["хөтөч", "browser", "chrome"], "browser", "Вэб хөтөч нээх"],
    [["таск менежер"], "task_manager", "Таск менежер нээх"],
  ];
  for (const [ns, t, s] of apps) if (has(l, ns)) return [simStep("open_app", s, "low", SIM_LOW, t)];
  if (has(l, ["хайлт", "хай", "search"])) return [simStep("search", "Хайлт хийх: «" + clause + "»", "low", SIM_LOW, null, clause)];
  return [simStep("generic", "Гүйцэтгэх: «" + clause + "»", "medium", "Дунд эрсдэл — тодорхой танигдаагүй үйлдэл тул болгоомжтой гүйцэтгэнэ.", null, clause)];
}

function simPlan(goal: string, windowTitle: string): PlannedStep[] {
  const steps: PlannedStep[] = [];
  for (const c of simSplitClauses(simSanitizeUi(goal))) {
    for (const s of simClassify(c, windowTitle)) {
      const prev = steps[steps.length - 1];
      if (prev && prev.action_kind === "open_app" && s.action_kind === "open_app" && prev.target === s.target) continue;
      steps.push(s);
    }
  }
  if (!steps.length) steps.push(simStep("generic", "Зорилго хоосон байна — тодруулга хүсэх", "low", SIM_LOW));
  return steps.map((s, i) => ({ ...s, index: i + 1 }));
}

const PHASE_MN: Record<StepPhase, string> = {
  observe: "Ажиглах",
  plan: "Төлөвлөх",
  risk_gate: "Эрсдэл",
  act: "Гүйцэтгэх",
  verify: "Баталгаажуулах",
};

interface SimGoalTask {
  task_id: string;
  goal: string;
  plan: PlannedStep[];
  events: AgentStepEvent[];
  next: number;
  approved: number | null;
  pending: GoalPendingApproval | null;
  dry: boolean;
  state: AgentState;
  message: string;
  window: string;
}

let simGoal: SimGoalTask | null = null;
let simInspection: ScreenInspection | null = null;
const agentEventListeners = new Set<(ev: AgentStepEvent) => void>();

// Browser preview only: keep the simulated task across the card <-> settings window modes.
function persistSimGoal() {
  try {
    if (typeof sessionStorage !== "undefined") sessionStorage.setItem("rainydive.simGoal", JSON.stringify(simGoal));
  } catch {
    /* ignore */
  }
}
try {
  if (typeof sessionStorage !== "undefined") {
    const raw = sessionStorage.getItem("rainydive.simGoal");
    if (raw) simGoal = JSON.parse(raw) as SimGoalTask | null;
  }
} catch {
  /* ignore */
}

function simInspect(title = "Тооны машин"): ScreenInspection {
  const category = simSensitive(title);
  const calc = /тэмдэглэл|notepad/i.test(title)
    ? null
    : ([
        ["CalculatorResults", "Дэлгэц 0", "Text", false],
        ["num7Button", "Долоо", "Button", true],
        ["num8Button", "Найм", "Button", true],
        ["num9Button", "Ес", "Button", true],
        ["plusButton", "Нэмэх", "Button", true],
        ["num5Button", "Тав", "Button", true],
        ["num2Button", "Хоёр", "Button", true],
        ["equalButton", "Тэнцүү", "Button", true],
        ["clearButton", "Цэвэрлэх", "Button", true],
      ] as [string, string, string, boolean][]);
  const notes: [string, string, string, boolean][] = [
    ["menu-file", "Файл", "MenuItem", true],
    ["menu-edit", "Засах", "MenuItem", true],
    ["15", "Текст засварлагч", "Edit", true],
    ["status", "Мөр 1, Багана 1", "Text", false],
  ];
  const src = calc ?? notes;
  const elements: UiElementNode[] = src.map(([id, name, control_type, interactive], i) => ({
    id,
    name,
    control_type,
    bounds: { x: 330 + (i % 4) * 76, y: 120 + Math.floor(i / 4) * 62, width: 70, height: 56 },
    enabled: true,
    interactive,
  }));
  const insp: ScreenInspection = {
    screen: {
      width: 1280,
      height: 720,
      active_window_title: title,
      redacted: category !== null,
      redaction_reason: category ? "Нууцлал хамгаалагдсан: " + category + " (мэдрэмтгий агуулга) тул дэлгэцийн зургийг аваагүй." : null,
      png_base64: null,
      captured_at_ms: Date.now(),
    },
    ui: { window_title: title, process_hint: calc ? "CalculatorApp.exe" : "notepad.exe", elements, truncated: false, source: "mock" },
    element_count: elements.length,
    interactive_count: elements.filter((e) => e.interactive && e.enabled).length,
    privacy_status_mn: category ? "Нууцлал хамгаалагдсан" : "Хэвийн",
  };
  simInspection = insp;
  return insp;
}

function simPush(
  t: SimGoalTask,
  stepIndex: number,
  phase: StepPhase,
  status: string,
  status_mn: string,
  summary: string,
  planned?: PlannedStep
) {
  const ev: AgentStepEvent = {
    task_id: t.task_id,
    seq: t.events.length + 1,
    step_index: stepIndex,
    phase,
    phase_mn: PHASE_MN[phase],
    status,
    status_mn,
    summary_mn: summary,
    risk_level: planned?.risk_level ?? "low",
    action_kind: planned?.action_kind ?? "",
    target: planned?.target ?? null,
    payload: planned?.payload ?? null,
    dry_run: t.dry,
    timestamp: new Date().toISOString(),
  };
  t.events.push(ev);
  agentEventListeners.forEach((fn) => fn(ev));
  persistSimGoal();
}

function simGoalResult(message?: string): GoalRunResult {
  if (!simGoal) {
    return {
      task_id: "",
      goal: "",
      state: simState.agent_state,
      dry_run: simState.dry_run,
      message_mn: message ?? "Идэвхтэй агент даалгавар алга.",
      plan: [],
      events: [],
      pending_approval: null,
    };
  }
  const t = simGoal;
  return {
    task_id: t.task_id,
    goal: t.goal,
    state: simState.emergency_stopped ? "cancelled" : t.state,
    dry_run: t.dry,
    message_mn: message ?? t.message,
    plan: t.plan,
    events: [...t.events],
    pending_approval: t.pending,
  };
}

function simVerify(p: PlannedStep, t: SimGoalTask): string {
  const prefix = t.dry ? "[Туршилт] " : "";
  if (p.action_kind === "open_app") return prefix + "Шалгав: «" + p.summary_mn.replace(/ нээх$/, "") + "» нээгдсэн эсэхийг идэвхтэй цонхоор баталгаажууллаа.";
  if (p.action_kind === "calculate") {
    const v = p.payload ? simEval(p.payload) : null;
    return prefix + (v !== null ? "Шалгав: тооцооллын үр дүн " + simFmt(v) + "." : "Шалгав: тооцоолол оруулсан.");
  }
  if (p.action_kind === "type_text") return prefix + "Шалгав: текст оруулсан эсэхийг нягталлаа.";
  if (["delete", "send", "power"].includes(p.action_kind)) return prefix + "Шалгав: зөвшөөрөгдсөн өндөр эрсдэлтэй алхам дууссан.";
  return prefix + "Шалгав: «" + (t.window || "идэвхтэй цонх") + "» дээрх төлөвийг нягталлаа.";
}

function simContinue(): GoalRunResult {
  const t = simGoal!;
  while (t.next < t.plan.length) {
    const p = t.plan[t.next];
    if (simState.emergency_stopped) {
      simPush(t, p.index, "act", "cancelled", "Цуцлагдсан", "Яаралтай зогсоолт идэвхжсэн тул үлдсэн алхмуудыг цуцаллаа.", p);
      t.state = "cancelled";
      t.pending = null;
      t.message = "Яаралтай зогсоолтоор даалгавар цуцлагдлаа.";
      return simGoalResult();
    }
    if (p.risk_level === "high" && t.approved !== t.next) {
      t.pending = { task_id: t.task_id, step_index: p.index, action_summary: p.summary_mn, risk_level: "high", reason: p.risk_reason_mn };
      simPush(t, p.index, "risk_gate", "awaiting_approval", "Зөвшөөрөл хүлээж байна", p.summary_mn + " — " + p.risk_reason_mn, p);
      t.state = "awaiting_approval";
      t.message = "Өндөр эрсдэлтэй алхам #" + p.index + ": «" + p.summary_mn + "». Таны зөвшөөрлийг хүлээж байна.";
      simState = { ...simState, agent_state: "awaiting_approval" };
      addSimJournal("risk_gate", t.message, "awaiting_approval", "needs_approval");
      notifySim();
      return simGoalResult();
    }
    if (p.risk_level === "high") simPush(t, p.index, "risk_gate", "approved", "Зөвшөөрсөн", "Хэрэглэгч зөвшөөрлөө: " + p.summary_mn, p);
    else if (p.risk_level === "medium") simPush(t, p.index, "risk_gate", "passed", "Дунд эрсдэл", p.summary_mn + " — " + p.risk_reason_mn, p);
    else simPush(t, p.index, "risk_gate", "passed", "Бага эрсдэл", p.summary_mn + " — эрсдэлийн шалгалт давсан.", p);
    t.state = "running";
    simState = { ...simState, agent_state: "running", steps_used: Math.min(simState.step_budget, simState.steps_used + 1) };
    if (simState.steps_used > simState.step_budget) {
      t.state = "failed";
    }
    if (t.dry) simPush(t, p.index, "act", "dry_run", "Туршилт", "[Туршилт / Dry-Run] Гүйцэтгэсэн гэж загварчлав: " + p.summary_mn, p);
    else simPush(t, p.index, "act", "executed", "Гүйцэтгэсэн", "Гүйцэтгэлээ: " + p.summary_mn, p);
    simPush(t, p.index, "verify", "verified", "Баталгаажсан", simVerify(p, t), p);
    t.next += 1;
    t.approved = null;
  }
  t.state = "completed";
  t.pending = null;
  t.message = (t.dry ? "[Туршилт / Dry-Run] " : "") + "«" + t.goal + "» зорилгын " + t.plan.length + " алхам бүгд амжилттай дууслаа.";
  simState = { ...simState, agent_state: "completed" };
  addSimJournal("agent_goal", t.message, "completed", "safe");
  notifySim();
  return simGoalResult();
}

const simAgent = {
  async inspectScreen(mockTitle?: string): Promise<ScreenInspection> {
    if (isTauriRuntime()) return tauriInvoke("inspect_screen", { allowSensitive: false });
    return simInspect(mockTitle);
  },

  async runAgentGoal(goal: string, dryRun?: boolean): Promise<GoalRunResult> {
    if (isTauriRuntime()) return tauriInvoke("run_agent_goal", { goal, dryRun: dryRun ?? null });
    if (simState.emergency_stopped) return simGoalResult("Яаралтай зогсоолт идэвхтэй байна. Үргэлжлүүлэхийн тулд эхлээд сэргээнэ үү.");
    const insp = simInspection ?? simInspect();
    const clean = simSanitizeUi(goal);
    const dry = dryRun ?? simState.dry_run;
    const t: SimGoalTask = {
      task_id: "task-" + Math.random().toString(36).slice(2, 10),
      goal: clean,
      plan: [],
      events: [],
      next: 0,
      approved: null,
      pending: null,
      dry,
      state: "planning",
      message: "",
      window: simSanitizeUi(insp.screen.active_window_title),
    };
    simGoal = t;
    simState = { ...simState, steps_used: 0, agent_state: "planning" };
    const observe = insp.screen.redacted
      ? "Идэвхтэй цонх: «" + t.window + "». " + (insp.screen.redaction_reason ?? "Нууцлал хамгаалагдсан.") + " Дэлгэцийн зураг аваагүй, зөвхөн UI элемент (" + insp.interactive_count + " интерактив) ашиглав."
      : "Идэвхтэй цонх: «" + t.window + "». Дэлгэц хэвийн, " + insp.element_count + " UI элементээс " + insp.interactive_count + " нь интерактив.";
    simPush(t, 0, "observe", "completed", "Ажигласан", observe);
    t.plan = simPlan(clean, t.window);
    simPush(t, 0, "plan", "completed", "Төлөвлөсөн", "«" + clean + "» зорилгыг " + t.plan.length + " алхамд хуваалаа: " + t.plan.map((s) => s.summary_mn).join(" → "));
    return simContinue();
  },

  async approveAgentStep(): Promise<GoalRunResult> {
    if (isTauriRuntime()) return tauriInvoke("approve_agent_step");
    if (simState.emergency_stopped) throw new Error("Яаралтай зогсоолт идэвхтэй байна.");
    if (!simGoal || !simGoal.pending) throw new Error("Хүлээгдэж буй эрсдэлийн зөвшөөрөл олдсонгүй.");
    simGoal.pending = null;
    simGoal.approved = simGoal.next;
    return simContinue();
  },

  async rejectAgentStep(): Promise<GoalRunResult> {
    if (isTauriRuntime()) return tauriInvoke("reject_agent_step");
    if (!simGoal || !simGoal.pending) throw new Error("Хүлээгдэж буй эрсдэлийн зөвшөөрөл олдсонгүй.");
    const t = simGoal;
    const pending = t.pending!;
    t.pending = null;
    simPush(t, pending.step_index, "risk_gate", "rejected", "Татгалзсан", "Хэрэглэгч татгалзсан тул гүйцэтгэсэнгүй: " + pending.action_summary, t.plan[t.next]);
    t.state = "cancelled";
    t.message = "Татгалзлаа: «" + pending.action_summary + "» алхмыг гүйцэтгэсэнгүй.";
    simState = { ...simState, agent_state: "cancelled" };
    addSimJournal("risk_rejected", t.message, "rejected", "needs_approval");
    notifySim();
    return simGoalResult();
  },

  async getAgentState(): Promise<GoalTaskState> {
    if (isTauriRuntime()) return tauriInvoke("get_agent_state");
    const r = simGoalResult();
    return {
      task_id: r.task_id || null,
      goal: r.goal || null,
      state: r.state,
      dry_run: simGoal?.dry ?? simState.dry_run,
      message_mn: r.message_mn,
      plan: r.plan,
      events: r.events,
      pending_approval: r.pending_approval,
      next_step: simGoal?.next ?? 0,
    };
  },

  async subscribeAgentEvent(cb: (ev: AgentStepEvent) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<AgentStepEvent>("rainydive://agent-event", (e) => cb(e.payload));
    }
    agentEventListeners.add(cb);
    return () => agentEventListeners.delete(cb);
  },
};

// Browser preview only: simulated GGML catalog mirroring the Rust ModelManager.
const previewModels: ModelInfo[] = [
  {
    id: "whisper-mn-finetuned",
    name_mn: "Whisper Монгол · Тусгай сургалттай (Зөвлөмж · Бэлэн)",
    filename: "ggml-whisper-small-mn-q5_0.bin",
    installed: true,
    size_bytes: 167_000_000,
    expected_sha256: "",
    download_url: "",
    experimental: false,
    note_mn: "Монгол хэлэнд тусгайлан сургасан Blgn94/whisper-small-mn-v3 (Q5_0) · ~167 MB · суулгагчтай хамт бэлэн орсон",
    path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\ggml-whisper-small-mn-q5_0.bin",
  },
  {
    id: "whisper-small-mn",
    name_mn: "Whisper Small · Монгол (Зөвлөмж)",
    filename: "ggml-small.bin",
    installed: false,
    size_bytes: 0,
    expected_sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
    download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
    experimental: false,
    note_mn: "Олон хэлт Whisper Small · ~488 MB · монгол яриаг найдвартай танина",
    path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\ggml-small.bin",
  },
  {
    id: "whisper-tiny-mn",
    name_mn: "Whisper Tiny · Хурдан",
    filename: "ggml-tiny.bin",
    installed: false,
    size_bytes: 0,
    expected_sha256: "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21",
    download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    experimental: false,
    note_mn: "Хөнгөн хурдан хувилбар · ~78 MB · нарийвчлал бага зэрэг буурна",
    path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\ggml-tiny.bin",
  },
  {
    id: "rainy-mn-custom",
    name_mn: "Rainy MN (Тусгай монгол загвар)",
    filename: "rainy-mn.bin",
    installed: false,
    size_bytes: 0,
    expected_sha256: "",
    download_url: "",
    experimental: true,
    note_mn: "Сонголтоор: models хавтас руу rainy-mn.bin хуулах эсвэл тусгай URL-аас татах",
    path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\rainy-mn.bin",
  },
  {
    id: "moonshine-mn",
    name_mn: "Moonshine MN · ONNX (Сонголт)",
    filename: "moonshine-mn/enc.int8.onnx",
    installed: false,
    size_bytes: 0,
    expected_sha256: "a23510d1ccd07f7219758f14f32eca9b542e9af6c7c03f6e16c25d898dac4107",
    download_url: "https://huggingface.co/orgilj/moonshine-mn/resolve/main/mn_bpe.model",
    experimental: true,
    note_mn: "orgilj/moonshine-mn · 48.7M · int8 ONNX encoder/decoder + mn_bpe.model · Whisper.cpp ашиглахгүй",
    path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\moonshine-mn",
  },
];

function previewEngineStatus(): SpeechEngineStatus {
  const order = ["rainy-mn-custom", "whisper-mn-finetuned", "whisper-small-mn", "whisper-tiny-mn"];
  const active = order.map((id) => previewModels.find((m) => m.id === id && m.installed)).find(Boolean);
  return {
    ready: false,
    binary_path: null,
    binary_kind: "missing",
    model_ready: Boolean(active),
    active_model_id: active?.id ?? "whisper-small-mn",
    active_model_path: active?.path ?? null,
    hint_mn: active
      ? "Whisper хөдөлгүүр (rainydive-speech) олдсонгүй"
      : "Whisper хөдөлгүүр (rainydive-speech) олдсонгүй · Монгол загвар татагдаагүй байна",
  };
}

export const bridge = {
  async getAppState(): Promise<AppStateSnapshot> {
    if (isTauriRuntime()) return tauriInvoke("get_app_state");
    return { ...simState };
  },

  async runCommand(command: string): Promise<RouteResult> {
    if (isTauriRuntime()) return tauriInvoke("run_command", { command });

    const norm = command.trim().toLowerCase();
    if (simState.emergency_stopped) {
      const entry = addSimJournal(
        "blocked",
        "Яаралтай зогсоолт идэвхтэй байна. Эхлээд «Сэргээх» товчийг дарна уу.",
        "cancelled",
        "blocked"
      );
      return {
        state: "cancelled",
        intent: { kind: "clarify" },
        risk: "blocked",
        message_mn: entry.summary_mn,
        executed_offline: true,
        pending_approval: null,
        journal_entry: entry,
      };
    }

    const isRisky =
      norm.includes("устга") ||
      norm.includes("илгээ") ||
      norm.includes("төлбөр") ||
      norm.includes("унтраа") ||
      norm.includes("delete") ||
      norm.includes("send");

    if (isRisky) {
      const pending = {
        id: "apr-" + Math.random().toString(36).slice(2, 8),
        title_mn: norm.includes("устга")
          ? "Файл эсвэл өгөгдөл устгах үйлдэл"
          : "Эрсдэлтэй системийн үйлдэл",
        detail_mn: `Эрсдэлтэй үйлдэл илэрлээ: «${command.trim()}». Зөвшөөрөх үү?`,
        risk: "needs_approval" as const,
        command_raw: command,
        dry_run: simState.dry_run,
      };
      simState = { ...simState, agent_state: "awaiting_approval", pending_approval: pending };
      const entry = addSimJournal("approval_required", pending.detail_mn, "awaiting_approval", "needs_approval");
      notifySim();
      return {
        state: "awaiting_approval",
        intent: { kind: "risky_system_action" },
        risk: "needs_approval",
        message_mn: pending.detail_mn,
        executed_offline: true,
        pending_approval: pending,
        journal_entry: entry,
      };
    }

    const prefix = simState.dry_run ? "[Dry-Run] " : "";
    let msg = `${prefix}Офлайн команд гүйцэтгэлээ: «${command.trim()}»`;
    let kind = "offline_action";

    if (norm.includes("тооны машин") || norm.includes("calc")) {
      msg = `${prefix}Тооны машин амжилттай нээлээ (4 мс · Офлайн)`;
      kind = "open_app";
    } else if (norm.includes("excel") || norm.includes("эксел") || norm.includes("нэгтгэ")) {
      msg = `${prefix}Excel нэгтгэх самбар бэлэн боллоо — 3 файл, 184 мөр шалгагдлаа`;
      kind = "merge_excel";
    } else if (norm.includes("тор") || norm.includes("grid")) {
      msg = `${prefix}3×3 Дуут тор идэвхжлээ — нүдний дугаараа хэлнэ үү (1–9)`;
      kind = "voice_grid";
    } else if (norm.includes("файл") || norm.includes("pdf") || norm.includes("жагсаа")) {
      msg = `${prefix}Хавтаснаас 6 баримт олдлоо (Excel, PDF, Word)`;
      kind = "list_files";
    } else if (norm.includes("битгий") || norm.endsWith("?")) {
      msg = "Үгүйсгэл эсвэл асуулт илэрсэн тул үйлдэл гүйцэтгэсэнгүй — тодруулна уу.";
      kind = "clarify";
    }

    simState = {
      ...simState,
      agent_state: "completed",
      steps_used: Math.min(simState.step_budget, simState.steps_used + 1),
      pending_approval: null,
    };
    const entry = addSimJournal(kind, msg, simState.dry_run ? "dry_run" : "completed", "safe");
    notifySim();

    return {
      state: "completed",
      intent: { kind },
      risk: "safe",
      message_mn: msg,
      executed_offline: true,
      pending_approval: null,
      journal_entry: entry,
    };
  },

  async approveAction(approvalId: string): Promise<JournalEntry> {
    if (isTauriRuntime()) return tauriInvoke("approve_action", { approvalId });
    const title = simState.pending_approval?.title_mn ?? "Зөвшөөрсөн үйлдэл";
    simState = {
      ...simState,
      agent_state: "completed",
      pending_approval: null,
      steps_used: Math.min(simState.step_budget, simState.steps_used + 1),
    };
    const prefix = simState.dry_run ? "[Dry-Run] " : "";
    const entry = addSimJournal(
      "approved_execution",
      `${prefix}Хэрэглэгчийн зөвшөөрлөөр гүйцэтгэлээ: ${title}`,
      simState.dry_run ? "dry_run" : "completed",
      "needs_approval"
    );
    notifySim();
    return entry;
  },

  async cancelAction(): Promise<JournalEntry> {
    if (isTauriRuntime()) return tauriInvoke("cancel_action");
    const title = simState.pending_approval?.title_mn ?? "Идэвхтэй үйлдэл";
    simState = { ...simState, agent_state: "cancelled", pending_approval: null };
    const entry = addSimJournal("user_cancelled", `Хэрэглэгч цуцаллаа: ${title}`, "cancelled", "safe");
    notifySim();
    return entry;
  },

  async triggerEmergencyStop(): Promise<JournalEntry> {
    if (simGoal && (simGoal.pending || ["running", "planning", "awaiting_approval"].includes(simGoal.state))) {
      simGoal.pending = null;
      simGoal.state = "cancelled";
      simGoal.message = "Яаралтай зогсоолтоор даалгавар цуцлагдлаа.";
    }
    if (isTauriRuntime()) return tauriInvoke("trigger_emergency_stop");
    simState = {
      ...simState,
      agent_state: "cancelled",
      listening: false,
      emergency_stopped: true,
      pending_approval: null,
      audio_level: { rms: 0, db: -96, speech_detected: false, bars: Array(24).fill(0) },
    };
    const entry = addSimJournal(
      "emergency_stop",
      "Яаралтай зогсоолт идэвхжлээ (Ctrl+Alt+Pause) — бүх үйлдлийг шууд тасаллаа.",
      "cancelled",
      "safe"
    );
    notifySim();
    return entry;
  },

  async resetEmergencyStop(): Promise<AppStateSnapshot> {
    simGoal = null;
    persistSimGoal();
    if (isTauriRuntime()) return tauriInvoke("reset_emergency_stop");
    simState = {
      ...simState,
      agent_state: "ready",
      emergency_stopped: false,
      steps_used: 0,
    };
    notifySim();
    return { ...simState };
  },

  async toggleListening(enabled: boolean, deviceName?: string | null): Promise<AppStateSnapshot> {
    if (isTauriRuntime()) return tauriInvoke("toggle_listening", { enabled, deviceName: deviceName ?? null });
    const simBars = enabled
      ? [0.18, 0.25, 0.42, 0.58, 0.36, 0.72, 0.85, 0.64, 0.92, 0.78, 0.88, 0.62, 0.84, 0.71, 0.9, 0.66, 0.76, 0.48, 0.6, 0.38, 0.44, 0.28, 0.22, 0.15]
      : Array(24).fill(0);
    simState = {
      ...simState,
      emergency_stopped: enabled ? false : simState.emergency_stopped,
      agent_state: enabled ? "running" : "ready",
      listening: enabled,
      selected_audio_device: deviceName !== undefined ? deviceName : simState.selected_audio_device,
      audio_status_mn: enabled ? "Идэвхтэй: Үндсэн микрофон" : "Түр зогссон",
      audio_level: enabled
        ? { rms: 0.16, db: -15.8, speech_detected: true, bars: simBars }
        : { rms: 0, db: -96, speech_detected: false, bars: simBars },
    };
    notifySim();
    return { ...simState };
  },

  async listAudioDevices(): Promise<AudioDeviceInfo[]> {
    if (isTauriRuntime()) return tauriInvoke("list_audio_devices");
    return [
      { name: "Microphone Array (Realtek High Definition Audio)", is_default: true },
      { name: "USB Condenser Mic (RAINY STUDIO)", is_default: false },
    ];
  },

  async getModels(): Promise<ModelInfo[]> {
    if (isTauriRuntime()) return tauriInvoke("get_models");
    return previewModels.map((m) => ({ ...m }));
  },

  async getSpeechEngineStatus(): Promise<SpeechEngineStatus> {
    if (isTauriRuntime()) return tauriInvoke("get_speech_engine_status");
    return previewEngineStatus();
  },

  async testSpeechEngine(): Promise<SpeechEngineTest> {
    if (isTauriRuntime()) return tauriInvoke("test_speech_engine");
    await new Promise((r) => setTimeout(r, 250));
    const status = previewEngineStatus();
    return {
      status,
      probe_ok: status.binary_path !== null,
      message_mn:
        status.binary_path === null
          ? status.hint_mn
          : status.model_ready
            ? status.hint_mn
            : "Whisper хөдөлгүүр ажиллаж байна · Монгол загвар татагдаагүй байна",
    };
  },

  async downloadModel(modelId: string, onSimProgress?: (p: DownloadProgress) => void): Promise<ModelInfo> {
    if (isTauriRuntime()) return tauriInvoke("download_model", { modelId });
    for (const pct of [25, 60, 100]) {
      onSimProgress?.({ model_id: modelId, downloaded_bytes: pct * 1024 * 600, total_bytes: 60_000_000, percent: pct });
      await new Promise((r) => setTimeout(r, 120));
    }
    const found = previewModels.find((m) => m.id === modelId) ?? previewModels[0];
    found.installed = true;
    found.size_bytes = found.id === "whisper-tiny-mn" ? 77_691_713 : 487_601_967;
    return { ...found };
  },

  async getAutostart(): Promise<boolean> {
    if (isTauriRuntime()) return tauriInvoke("get_autostart");
    return true;
  },

  async setAutostart(enabled: boolean): Promise<boolean> {
    if (isTauriRuntime()) return tauriInvoke("set_autostart", { enabled });
    return enabled;
  },

  async setMode(mode: OperatingMode): Promise<AppStateSnapshot> {
    if (isTauriRuntime()) return tauriInvoke("set_mode", { mode });
    simSettings = { ...simSettings, mode };
    simState = { ...simState, mode };
    notifySim();
    return { ...simState };
  },

  async setDryRun(dryRun: boolean): Promise<AppStateSnapshot> {
    if (isTauriRuntime()) return tauriInvoke("set_dry_run", { dryRun });
    simSettings = { ...simSettings, dry_run_default: dryRun };
    simState = { ...simState, dry_run: dryRun };
    notifySim();
    return { ...simState };
  },

  async listFiles(folder: string | null, category: FileCategory): Promise<FileItem[]> {
    if (isTauriRuntime()) return tauriInvoke("list_files", { folder, category });
    const sample: FileItem[] = [
      { name: "2026_01_Борлуулалт.xlsx", path: "C:\\Reports\\2026_01_Борлуулалт.xlsx", extension: "xlsx", size_bytes: 48200 },
      { name: "2026_02_Борлуулалт.xlsx", path: "C:\\Reports\\2026_02_Борлуулалт.xlsx", extension: "xlsx", size_bytes: 51940 },
      { name: "2026_03_Борлуулалт.xlsx", path: "C:\\Reports\\2026_03_Борлуулалт.xlsx", extension: "xlsx", size_bytes: 46110 },
      { name: "Хамтын_ажиллагааны_гэрээ.pdf", path: "C:\\Reports\\Хамтын_ажиллагааны_гэрээ.pdf", extension: "pdf", size_bytes: 312400 },
      { name: "Улирлын_тайлан_төсөл.docx", path: "C:\\Reports\\Улирлын_тайлан_төсөл.docx", extension: "docx", size_bytes: 94200 },
      { name: "Диаграм_хураангуй.png", path: "C:\\Reports\\Диаграм_хураангуй.png", extension: "png", size_bytes: 620800 },
    ];
    if (category === "all") return sample;
    const map: Record<FileCategory, string[]> = {
      all: [],
      excel: ["xlsx", "xls", "csv"],
      pdf: ["pdf"],
      word: ["docx", "doc"],
      image: ["png", "jpg", "jpeg", "webp"],
    };
    return sample.filter((f) => map[category].includes(f.extension));
  },

  async mergeExcelFiles(inputs: string[], outputPath: string): Promise<ExcelMergeSummary> {
    if (isTauriRuntime()) return tauriInvoke("merge_excel_files", { inputs, outputPath });
    addSimJournal(
      "excel_merge",
      `${inputs.length} Excel файлыг нэгтгэлээ -> ${outputPath} (нийт 184 мөр, дарж бичээгүй)`,
      "completed",
      "safe"
    );
    return {
      output_path: outputPath,
      input_files: inputs,
      headers: ["Огноо", "Салбар", "Борлуулалт (₮)", "Төлөв"],
      total_rows: 184,
      files_merged: inputs.length,
    };
  },

  async getPhrases(): Promise<CustomPhrase[]> {
    if (isTauriRuntime()) return tauriInvoke("get_phrases");
    return [...simPhrases];
  },

  async savePhrase(phrase: CustomPhrase): Promise<CustomPhrase[]> {
    if (isTauriRuntime()) return tauriInvoke("save_phrase", { phrase });
    const exists = simPhrases.some((p) => p.id === phrase.id);
    simPhrases = exists
      ? simPhrases.map((p) => (p.id === phrase.id ? phrase : p))
      : [...simPhrases, phrase];
    return [...simPhrases];
  },

  async deletePhrase(id: string): Promise<CustomPhrase[]> {
    if (isTauriRuntime()) return tauriInvoke("delete_phrase", { id });
    simPhrases = simPhrases.filter((p) => p.id !== id);
    return [...simPhrases];
  },

  async getSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) return tauriInvoke("get_settings");
    return { ...simSettings };
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (isTauriRuntime()) return tauriInvoke("save_settings", { settings });
    simSettings = { ...settings };
    simState = {
      ...simState,
      mode: settings.mode,
      wake_word_enabled: settings.wake_word_enabled,
      dry_run: settings.dry_run_default,
      step_budget: settings.step_budget,
    };
    notifySim();
    return { ...simSettings };
  },

  async saveApiKey(provider: string, key: string): Promise<string[]> {
    if (isTauriRuntime()) return tauriInvoke("save_api_key", { provider, key });
    if (key.trim()) {
      if (!simProviders.includes(provider)) simProviders = [...simProviders, provider];
    } else {
      simProviders = simProviders.filter((p) => p !== provider);
    }
    simState = { ...simState, configured_providers: [...simProviders] };
    notifySim();
    return [...simProviders];
  },

  async clearApiKeys(): Promise<string[]> {
    if (isTauriRuntime()) return tauriInvoke("clear_api_keys");
    simProviders = [];
    simState = { ...simState, configured_providers: [] };
    notifySim();
    return [];
  },

  async setWindowMode(mode: WindowMode): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke("set_window_mode", { mode });
    }
  },

  async getJournal(): Promise<JournalEntry[]> {
    if (isTauriRuntime()) return tauriInvoke("get_journal");
    return [...simJournal];
  },

  async subscribeState(cb: (snap: AppStateSnapshot) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<AppStateSnapshot>("rainydive://state", (e) => cb(e.payload));
    }
    listeners.add(cb);
    return () => listeners.delete(cb);
  },

  async subscribeAudioLevel(cb: (level: AudioLevel) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<AudioLevel>("rainydive://audio-level", (e) => cb(e.payload));
    }
    return () => {};
  },

  async subscribeModelProgress(cb: (progress: DownloadProgress) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<DownloadProgress>("rainydive://model-progress", (e) => cb(e.payload));
    }
    return () => {};
  },

  async getVoicePrefs(): Promise<VoicePrefs> {
    if (isTauriRuntime()) return tauriInvoke("get_voice_prefs");
    return { ...simVoicePrefs };
  },

  async setVoicePrefs(prefs: VoicePrefs): Promise<VoicePrefs> {
    if (isTauriRuntime()) {
      return tauriInvoke("set_voice_prefs", {
        ttsEnabled: prefs.tts_enabled,
        ttsVolume: prefs.tts_volume,
        wakeWordEnabled: prefs.wake_word_enabled,
        ttsVoice: prefs.tts_voice ?? null,
      });
    }
    simVoicePrefs = {
      tts_enabled: prefs.tts_enabled,
      tts_volume: Math.max(0, Math.min(100, Math.round(prefs.tts_volume))),
      wake_word_enabled: prefs.wake_word_enabled,
    };
    simState = { ...simState, wake_word_enabled: simVoicePrefs.wake_word_enabled };
    return { ...simVoicePrefs };
  },

  async getUserFolders(): Promise<UserFolders> {
    if (isTauriRuntime()) return tauriInvoke("get_user_folders");
    return { documents: "C:\\Users\\Demo\\Documents", desktop: "C:\\Users\\Demo\\Desktop", downloads: "C:\\Users\\Demo\\Downloads" };
  },

  async saveVoiceProfile(ownerName: string): Promise<VoiceProfile> {
    if (isTauriRuntime()) return tauriInvoke("save_voice_profile", { ownerName });
    simState = {
      ...simState,
      voice_profile: { ...simState.voice_profile, owner_name: ownerName.trim() || simState.voice_profile.owner_name },
    };
    return { ...simState.voice_profile };
  },

  async enrollVoiceSample(): Promise<VoiceProfile> {
    if (isTauriRuntime()) return tauriInvoke("enroll_voice_sample");
    const nextCount = simState.voice_profile.samples_count + 1;
    simState = {
      ...simState,
      voice_profile: {
        ...simState.voice_profile,
        samples_count: nextCount,
        calibrated: nextCount >= 3,
        embedding_fingerprint: "sim-vp-" + nextCount,
      },
    };
    return { ...simState.voice_profile };
  },

  async resetVoiceProfile(): Promise<VoiceProfile> {
    if (isTauriRuntime()) return tauriInvoke("reset_voice_profile");
    simState = {
      ...simState,
      voice_profile: {
        ...simState.voice_profile,
        samples_count: 0,
        calibrated: false,
        embedding_fingerprint: "",
      },
    };
    return { ...simState.voice_profile };
  },

  async minimizeWindow(): Promise<void> {
    if (isTauriRuntime()) {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().minimize();
    }
  },

  async closeWindow(): Promise<void> {
    if (isTauriRuntime()) {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().close();
    }
  },

  async speakTest(): Promise<boolean> {
    if (isTauriRuntime()) return tauriInvoke("speak_test");
    return simVoicePrefs.tts_volume > 0;
  },

  async subscribeVoiceState(cb: (state: VoiceState) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<VoiceState>("rainydive://voice-state", (e) => cb(e.payload));
    }
    return () => {};
  },

  async subscribeTranscript(cb: (event: TranscriptEvent) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<TranscriptEvent>("rainydive://transcript", (e) => cb(e.payload));
    }
    return () => {};
  },

  async subscribeWindowMode(cb: (mode: WindowMode) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<WindowMode>("rainydive://window-mode", (e) => cb(e.payload));
    }
    return () => {};
  },

  async subscribeJournal(cb: (entry: JournalEntry) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<JournalEntry>("rainydive://journal", (e) => cb(e.payload));
    }
    journalListeners.add(cb);
    return () => journalListeners.delete(cb);
  },

  async getRainyVoiceStatus(): Promise<RainyVoiceStatus> {
    if (isTauriRuntime()) return tauriInvoke("get_rainy_voice_status");
    return {
      runtime_available: true,
      runtime_path: "bin/onnxruntime.dll",
      active_voice: "female1_fast",
      active_voice_ready: true,
      tts_dir: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\tts",
      voices: [
        { id: "female1_fast", name_mn: "RAINY Хоолой 1 (Шуурхай · Эмэгтэй)", installed: true, bundled: true, tts_file: "female1_80.onnx", vocoder_file: "female1_80_vocoder.onnx" },
        { id: "female1", name_mn: "RAINY Хоолой 1 (Эмэгтэй)", installed: false, bundled: false, tts_file: "female1.onnx", vocoder_file: "female1_vocoderv3.onnx" },
        { id: "male1", name_mn: "RAINY Хоолой 4 (Эрэгтэй)", installed: false, bundled: false, tts_file: "male1.onnx", vocoder_file: "male1_vocoderv3.onnx" },
      ],
    };
  },

  async getAppsCatalog(): Promise<CatalogAppDto[]> {
    if (isTauriRuntime()) return tauriInvoke("get_apps_catalog");
    return [
      { num: 1, id: "microsoft-word", category_id: "office", category_mn: "Оффис, бичиг баримт", name: "Microsoft Word", purpose_mn: "Бичиг баримт", has_web_fallback: true, macos_only_note: false },
      { num: 11, id: "google-chrome", category_id: "browser", category_mn: "Интернэт хөтөч", name: "Google Chrome", purpose_mn: "Интернэт", has_web_fallback: true, macos_only_note: false },
      { num: 20, id: "telegram", category_id: "communication", category_mn: "Харилцаа холбоо", name: "Telegram", purpose_mn: "Чат", has_web_fallback: true, macos_only_note: false },
      { num: 96, id: "chatgpt", category_id: "ai", category_mn: "Хиймэл оюун ухаан", name: "ChatGPT", purpose_mn: "AI туслах", has_web_fallback: true, macos_only_note: false },
    ];
  },

  async openCatalogApp(appId: string): Promise<string> {
    if (isTauriRuntime()) return tauriInvoke("open_catalog_app", { appId });
    return appId + " нээгдлээ (preview).";
  },

  async downloadRainyVoices(): Promise<RainyVoiceStatus> {
    if (isTauriRuntime()) return tauriInvoke("download_rainy_voices");
    return this.getRainyVoiceStatus();
  },

  async getAiBrainStatus(): Promise<AiBrainStatus> {
    if (isTauriRuntime()) return tauriInvoke("get_ai_brain_status");
    return {
      mode: "auto",
      cloud_preset: "groq",
      cloud_base_url: "https://api.groq.com/openai/v1",
      cloud_model: "llama-3.3-70b-versatile",
      has_cloud_key: false,
      ollama_url: "http://127.0.0.1:11434",
      ollama_model: "qwen2.5:7b",
      ollama_online: false,
      ollama_models: [],
      auto_listen: true,
    };
  },

  async probeOllamaModels(ollamaUrl: string): Promise<string[]> {
    if (isTauriRuntime()) return tauriInvoke("probe_ollama_models", { ollamaUrl });
    return [];
  },

  async saveAiBrainConfig(input: {
    mode: AiBrainMode;
    cloudPreset: CloudAiPreset;
    cloudBaseUrl: string;
    cloudModel: string;
    cloudApiKey: string | null;
    ollamaUrl: string;
    ollamaModel: string;
    autoListen: boolean;
  }): Promise<AiBrainStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke("save_ai_brain_config", {
        mode: input.mode,
        cloudPreset: input.cloudPreset,
        cloudBaseUrl: input.cloudBaseUrl,
        cloudModel: input.cloudModel,
        cloudApiKey: input.cloudApiKey && input.cloudApiKey.trim() ? input.cloudApiKey.trim() : null,
        ollamaUrl: input.ollamaUrl,
        ollamaModel: input.ollamaModel,
        autoListen: input.autoListen,
      });
    }
    return {
      mode: input.mode,
      cloud_preset: input.cloudPreset,
      cloud_base_url: input.cloudBaseUrl,
      cloud_model: input.cloudModel,
      has_cloud_key: Boolean(input.cloudApiKey),
      ollama_url: input.ollamaUrl,
      ollama_model: input.ollamaModel,
      ollama_online: false,
      ollama_models: [],
      auto_listen: input.autoListen,
    };
  },

  async sendChatMessage(text: string, speak = true): Promise<ChatReply> {
    if (isTauriRuntime()) return tauriInvoke("send_chat_message", { text, speak });
    const now = new Date().toISOString();
    return {
      user_message: { id: "u-" + Date.now(), role: "user", text, provider: null, timestamp: now },
      assistant_message: {
        id: "a-" + Date.now(),
        role: "assistant",
        text: "Сайн байна уу! Би RAINY байна. Танд өнөөдөр юугаар туслах вэ?",
        provider: "RAINY Офлайн",
        timestamp: now,
      },
      provider: "RAINY Офлайн",
      used_fallback: true,
      executed_action: false,
    };
  },

  async getChatHistory(): Promise<ChatMessage[]> {
    if (isTauriRuntime()) return tauriInvoke("get_chat_history");
    return [];
  },

  async clearChatHistory(): Promise<void> {
    if (isTauriRuntime()) return tauriInvoke("clear_chat_history");
  },

  async subscribeChatReply(cb: (reply: ChatReply) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<ChatReply>("rainydive://chat-reply", (e) => cb(e.payload));
    }
    return () => {};
  },

  async getTelegramStatus(): Promise<TelegramStatus> {
    if (isTauriRuntime()) return tauriInvoke("get_telegram_status");
    return {
      enabled: false,
      running: false,
      connected: false,
      has_token: false,
      bot_username: null,
      paired_chat_id: null,
      last_error: null,
      messages_handled: 0,
    };
  },

  async saveTelegramConfig(
    enabled: boolean,
    token: string | null,
    allowedChatId: number | null
  ): Promise<TelegramStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke("save_telegram_config", {
        enabled,
        token: token && token.trim() ? token.trim() : null,
        allowedChatId,
      });
    }
    return {
      enabled,
      running: enabled,
      connected: enabled,
      has_token: Boolean(token),
      bot_username: enabled ? "rainydive_bot" : null,
      paired_chat_id: allowedChatId,
      last_error: null,
      messages_handled: 0,
    };
  },

  async testTelegramMessage(): Promise<string> {
    if (isTauriRuntime()) return tauriInvoke("test_telegram_message");
    return "Туршилтын мессеж илгээлээ (preview).";
  },

  async clearTelegramToken(): Promise<TelegramStatus> {
    if (isTauriRuntime()) return tauriInvoke("clear_telegram_token");
    return this.getTelegramStatus();
  },

  async getLicenseStatus(): Promise<LicenseStatusDto> {
    if (isTauriRuntime()) return tauriInvoke("get_license_status");
    return {
      status: "trial",
      allowed: true,
      plan: "trial",
      masked_key: null,
      customer_name: null,
      expires_at: Math.floor(Date.now() / 1000) + 72 * 3600,
      remaining_seconds: 72 * 3600 - 120,
      is_lifetime: false,
      offline_mode: false,
      clock_tampered: false,
      machine_id_short: "preview0",
      message_mn: "3 хоногийн үнэгүй туршилт идэвхтэй байна.",
    };
  },

  async activateLicenseKey(key: string): Promise<LicenseStatusDto> {
    if (isTauriRuntime()) return tauriInvoke("activate_license_key", { key });
    const clean = key.trim().toUpperCase();
    if (!/^RAINY-[A-Z0-9]{4}-[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(clean)) {
      throw new Error("Лицензийн түлхүүрийн формат буруу байна (RAINY-XXXX-XXXX-XXXX).");
    }
    return {
      status: "active",
      allowed: true,
      plan: "pro",
      masked_key: `RAINY-****-****-${clean.slice(-4)}`,
      customer_name: "RAINY STUDIO Preview",
      expires_at: null,
      remaining_seconds: null,
      is_lifetime: true,
      offline_mode: false,
      clock_tampered: false,
      machine_id_short: "preview0",
      message_mn: "Хугацаагүй бүрэн лиценз идэвхтэй байна.",
    };
  },

  async refreshLicense(): Promise<LicenseStatusDto> {
    if (isTauriRuntime()) return tauriInvoke("refresh_license");
    return this.getLicenseStatus();
  },

  async deactivateLicense(): Promise<LicenseStatusDto> {
    if (isTauriRuntime()) return tauriInvoke("deactivate_license");
    return this.getLicenseStatus();
  },

  async subscribeLicenseStatus(cb: (status: LicenseStatusDto) => void): Promise<() => void> {
    if (isTauriRuntime()) {
      const { listen } = await import("@tauri-apps/api/event");
      return listen<LicenseStatusDto>("rainydive://license-status", (e) => cb(e.payload));
    }
    return () => {};
  },
  ...simAgent,
};

