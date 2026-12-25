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
  JournalEntry,
  ModelInfo,
  OperatingMode,
  RouteResult,
  WindowMode,
} from "./types";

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
    return [
      {
        id: "whisper_mn",
        name_mn: "Whisper MN (Үндсэн офлайн)",
        filename: "rainy-mn.bin",
        installed: true,
        size_bytes: 148_200_000,
        expected_sha256: "",
        download_url: "https://github.com/ssboroo/Rainydive/releases/latest/download/rainy-mn.bin",
        experimental: false,
        note_mn: "Офлайн монгол яриаг тогтвортой танина · Шууд горим дэмжинэ",
        path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\rainy-mn.bin",
      },
      {
        id: "moonshine_mn",
        name_mn: "Moonshine MN (Туршилтын)",
        filename: "moonshine-mn.onnx",
        installed: false,
        size_bytes: 0,
        expected_sha256: "",
        download_url: "https://github.com/ssboroo/Rainydive/releases/latest/download/moonshine-mn.onnx",
        experimental: true,
        note_mn: "Туршилтын хөнгөн загвар — шууд урсгал түр унтарна",
        path: "%LOCALAPPDATA%\\RainyStudio\\Rainydive\\models\\moonshine-mn.onnx",
      },
    ];
  },

  async downloadModel(modelId: string, onSimProgress?: (p: DownloadProgress) => void): Promise<ModelInfo> {
    if (isTauriRuntime()) return tauriInvoke("download_model", { modelId });
    for (const pct of [25, 60, 100]) {
      onSimProgress?.({ model_id: modelId, downloaded_bytes: pct * 1024 * 600, total_bytes: 60_000_000, percent: pct });
      await new Promise((r) => setTimeout(r, 120));
    }
    const list = await bridge.getModels();
    const found = list.find((m) => m.id === modelId) ?? list[0];
    return { ...found, installed: true, size_bytes: 62_400_000 };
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
};
