export type OperatingMode = "offline" | "cloud_agent";

export type AgentState =
  | "ready"
  | "planning"
  | "awaiting_approval"
  | "running"
  | "paused"
  | "completed"
  | "cancelled"
  | "failed";

export type RiskLevel = "safe" | "needs_approval" | "blocked";

export type OfflineSpeechModel = "whisper_mn" | "moonshine_mn_experimental";
export type CloudSttProvider = "groq" | "gemini" | "open_ai" | "chirp3_experimental";
export type CloudLlmProvider = "gemini" | "open_ai" | "claude";
export type FileCategory = "all" | "excel" | "pdf" | "word" | "image";

export type WindowMode = "pill" | "card" | "settings";
export type ExpandedTab = "settings" | "personal" | "tools" | "apps" | "agent";
export type NavTab = "hub" | "agent" | "tools" | "personal" | "settings";

export interface PendingApproval {
  id: string;
  title_mn: string;
  detail_mn: string;
  risk: RiskLevel;
  command_raw: string;
  dry_run: boolean;
}

export interface JournalEntry {
  id: string;
  step_index: number;
  timestamp: string;
  action_kind: string;
  summary_mn: string;
  outcome: string;
  risk: RiskLevel;
  dry_run: boolean;
}

export interface VoiceProfile {
  owner_name: string;
  samples_count: number;
  calibrated: boolean;
  embedding_fingerprint: string;
}

export interface AudioLevel {
  rms: number;
  db: number;
  speech_detected: boolean;
  bars: number[];
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
}

export interface ModelInfo {
  id: string;
  name_mn: string;
  filename: string;
  installed: boolean;
  size_bytes: number;
  expected_sha256: string;
  download_url: string;
  experimental: boolean;
  note_mn: string;
  path: string;
}

export interface SpeechEngineStatus {
  ready: boolean;
  binary_path: string | null;
  binary_kind: string;
  model_ready: boolean;
  active_model_id: string;
  active_model_path: string | null;
  hint_mn: string;
}

export interface SpeechEngineTest {
  status: SpeechEngineStatus;
  probe_ok: boolean;
  message_mn: string;
}

export interface DownloadProgress {
  model_id: string;
  downloaded_bytes: number;
  total_bytes: number | null;
  percent: number;
}

export interface AppStateSnapshot {
  agent_state: AgentState;
  mode: OperatingMode;
  listening: boolean;
  wake_word_enabled: boolean;
  dry_run: boolean;
  emergency_stopped: boolean;
  step_budget: number;
  steps_used: number;
  pending_approval: PendingApproval | null;
  configured_providers: string[];
  secret_protection: string;
  voice_profile: VoiceProfile;
  audio_level: AudioLevel;
  audio_status_mn: string;
  selected_audio_device: string | null;
}

export interface AppSettings {
  mode: OperatingMode;
  wake_word_enabled: boolean;
  wake_word: string;
  dry_run_default: boolean;
  offline_speech_model: OfflineSpeechModel;
  cloud_stt_enabled?: boolean;
  cloud_stt_provider: CloudSttProvider;
  cloud_llm_provider: CloudLlmProvider;
  step_budget: number;
  emergency_hotkey: string;
  tts_enabled?: boolean;
  tts_volume?: number;
  tts_rate?: number;
  tts_voice?: string;
  telegram_enabled?: boolean;
  telegram_allowed_chat_id?: number | null;
  ai_brain?: {
    mode: "auto" | "cloud_only" | "ollama_only";
    cloud_preset: "open_ai" | "groq" | "gemini" | "custom";
    cloud_base_url: string;
    cloud_model: string;
    ollama_url: string;
    ollama_model: string;
    auto_listen: boolean;
  };
  settings_version?: number;
}

export interface VoicePrefs {
  tts_enabled: boolean;
  tts_volume: number;
  wake_word_enabled: boolean;
  tts_voice?: string;
}

export interface RainyVoiceInfo {
  id: string;
  name_mn: string;
  installed: boolean;
  bundled: boolean;
  tts_file: string;
  vocoder_file: string;
}

export interface RainyVoiceStatus {
  runtime_available: boolean;
  runtime_path: string | null;
  active_voice: string;
  active_voice_ready: boolean;
  voices: RainyVoiceInfo[];
  tts_dir: string;
}

export type AiBrainMode = "auto" | "cloud_only" | "ollama_only";
export type CloudAiPreset = "open_ai" | "groq" | "gemini" | "custom";

export interface AiBrainStatus {
  mode: AiBrainMode;
  cloud_preset: CloudAiPreset;
  cloud_base_url: string;
  cloud_model: string;
  has_cloud_key: boolean;
  ollama_url: string;
  ollama_model: string;
  ollama_online: boolean;
  ollama_models: string[];
  auto_listen: boolean;
}

export interface ChatMessage {
  id: string;
  role: "user" | "assistant" | string;
  text: string;
  provider: string | null;
  timestamp: string;
}

export interface ChatReply {
  user_message: ChatMessage;
  assistant_message: ChatMessage;
  provider: string;
  used_fallback: boolean;
  executed_action: boolean;
}

export interface TelegramStatus {
  enabled: boolean;
  running: boolean;
  connected: boolean;
  has_token: boolean;
  bot_username: string | null;
  paired_chat_id: number | null;
  last_error: string | null;
  messages_handled: number;
}

export type VoiceState = "idle" | "listening" | "transcribing" | "thinking" | "speaking";

export interface TranscriptEvent {
  command?: string | null;
  text: string;
  wake_matched: boolean;
  source: string;
}

export interface CustomPhrase {
  id: string;
  name: string;
  trigger: string;
  action_command: string;
  enabled: boolean;
}

export interface RouteResult {
  state: AgentState;
  intent: { kind: string; [key: string]: unknown };
  risk: RiskLevel;
  message_mn: string;
  executed_offline: boolean;
  pending_approval: PendingApproval | null;
  journal_entry: JournalEntry;
}

export interface UserFolders {
  documents: string;
  desktop: string;
  downloads: string;
}

export interface FileItem {
  name: string;
  path: string;
  extension: string;
  size_bytes: number;
}

export interface ExcelMergeSummary {
  output_path: string;
  input_files: string[];
  headers: string[];
  total_rows: number;
  files_merged: number;
}

// --- Milestone 3: screen inspection + multi-step smart agent ---

export interface ScreenSnapshot {
  width: number;
  height: number;
  active_window_title: string;
  redacted: boolean;
  redaction_reason: string | null;
  png_base64: string | null;
  captured_at_ms: number;
}

export interface UiRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface UiElementNode {
  id: string;
  name: string;
  control_type: string;
  bounds: UiRect;
  enabled: boolean;
  interactive: boolean;
}

export interface UiTreeSnapshot {
  window_title: string;
  process_hint: string;
  elements: UiElementNode[];
  truncated: boolean;
  source: string;
}

export interface ScreenInspection {
  screen: ScreenSnapshot;
  ui: UiTreeSnapshot;
  element_count: number;
  interactive_count: number;
  privacy_status_mn: string;
}

export type StepPhase = "observe" | "plan" | "risk_gate" | "act" | "verify";
export type GoalRiskLevel = "low" | "medium" | "high";

export interface GoalPendingApproval {
  task_id: string;
  step_index: number;
  action_summary: string;
  risk_level: GoalRiskLevel;
  reason: string;
}

export interface PlannedStep {
  index: number;
  action_kind: string;
  summary_mn: string;
  target: string | null;
  payload: string | null;
  risk_level: GoalRiskLevel;
  risk_reason_mn: string;
}

export interface AgentStepEvent {
  task_id: string;
  seq: number;
  step_index: number;
  phase: StepPhase;
  phase_mn: string;
  status: string;
  status_mn: string;
  summary_mn: string;
  risk_level: GoalRiskLevel;
  action_kind: string;
  target: string | null;
  payload: string | null;
  dry_run: boolean;
  timestamp: string;
}

export interface GoalRunResult {
  task_id: string;
  goal: string;
  state: AgentState;
  dry_run: boolean;
  message_mn: string;
  plan: PlannedStep[];
  events: AgentStepEvent[];
  pending_approval: GoalPendingApproval | null;
}

export interface GoalTaskState {
  task_id: string | null;
  goal: string | null;
  state: AgentState;
  dry_run: boolean;
  message_mn: string;
  plan: PlannedStep[];
  events: AgentStepEvent[];
  pending_approval: GoalPendingApproval | null;
  next_step: number;
}


export interface CatalogAppDto {
  num: number;
  id: string;
  category_id: string;
  category_mn: string;
  name: string;
  purpose_mn: string;
  has_web_fallback: boolean;
  macos_only_note: boolean;
}

export type LicenseAccessState = "trial" | "active" | "expired" | "revoked";

export interface LicenseStatusDto {
  status: LicenseAccessState;
  allowed: boolean;
  plan: string;
  masked_key: string | null;
  customer_name: string | null;
  expires_at: number | null;
  remaining_seconds: number | null;
  is_lifetime: boolean;
  offline_mode: boolean;
  clock_tampered: boolean;
  machine_id_short: string;
  message_mn: string;
}
