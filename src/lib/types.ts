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
export type CloudSttProvider = "gemini" | "open_ai" | "chirp3_experimental";
export type CloudLlmProvider = "gemini" | "open_ai" | "claude";
export type FileCategory = "all" | "excel" | "pdf" | "word" | "image";

export type WindowMode = "pill" | "card" | "settings";
export type ExpandedTab = "settings" | "personal" | "tools" | "agent";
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
  cloud_stt_provider: CloudSttProvider;
  cloud_llm_provider: CloudLlmProvider;
  step_budget: number;
  emergency_hotkey: string;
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
