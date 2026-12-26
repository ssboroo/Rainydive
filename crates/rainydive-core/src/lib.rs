pub mod follow;
pub mod documents;
pub mod simple;
pub mod samples;
pub mod agent;
pub mod apps_catalog;
pub mod chat;
pub mod cloud;
pub mod excel;
pub mod intent;
pub mod personal;
pub mod license;
pub mod secret;
pub mod speech;
pub mod telegram;
pub mod weather;

pub use agent::{
    AgentEngine, AgentState, CancelToken, EmergencyStop, JournalEntry, PendingApproval, RiskLevel,
    RouteResult, SafetyConfig,
};
pub use agent::{AgentStepEvent, GoalPendingApproval, GoalRiskLevel, GoalRunResult, GoalTaskState,
    ObservationContext, ObservedElement, PlannedStep, StepPhase};
pub use excel::{inspect_excel, merge_excel_files, ExcelError, ExcelInspectSummary, ExcelMergeSummary};
pub use apps_catalog::{all_catalog_apps, catalog_dtos, find_catalog_app, find_catalog_app_by_id, CatalogApp, CatalogAppDto, APPS_CATALOG};
pub use intent::{eval_math_expression, extract_math_expression, format_math_result, parse_command, AppTarget, FileCategory, HotkeyAction, Intent, ScrollDirection, VolumeCommand, WindowCommand};
pub use weather::fetch_live_weather_mn;
pub use personal::{
    AppSettings, CloudLlmProvider, CloudSttProvider, CustomPhrase, OfflineSpeechModel,
    OperatingMode, PersonalStore, VoiceProfile,
};
pub use secret::SecretStore;
pub use speech::{
    compute_sha256, verify_sha256, DownloadProgress, ModelInfo, ModelManager, OfflineSpeechRunner,
    SpeechError, SpeechTranscript, encode_wav_16k_mono, SpeechEngineStatus, DiscoveredBinary,
    BinarySource, detect_engine_status, detect_engine_status_with, discover_speech_binary,
    clean_whisper_output, whisper_cli_args, whisper_cli_args_with_output, build_whisper_multipart, transcribe_wav_cloud,
    MONGOLIAN_WHISPER_PROMPT, DEFAULT_MODEL_ID, TURBO_MODEL_ID, SMALL_MODEL_ID, FAST_MODEL_ID, CUSTOM_MODEL_ID,
};

pub use telegram::{
    authorize_or_pair, get_updates, parse_updates_json, send_message, telegram_help_text,
    verify_bot_token, AuthDecision, TelegramBotInfo, TelegramStatus, TelegramUpdate,
};

pub use chat::{
    call_cloud_chat, call_ollama_chat, generate_brain_reply, generate_brain_reply_with_targets,
    list_ollama_models, local_mongolian_fallback, resolve_ollama_model, sanitize_for_speech,
    AiBrainConfig, AiBrainMode, AiBrainStatus, ChatMessage, ChatReply, CloudAiPreset,
    CloudChatTarget, ConversationHistory, RAINY_SYSTEM_PROMPT_MN,
};


pub use license::{
    LicenseAccessState, LicenseCache, LicenseManager, LicenseStatusDto, SignedLicensePayload,
    DEFAULT_LICENSE_SERVER_URL, EMBEDDED_PUBLIC_KEY_HEX, EXPIRED_BLOCK_MESSAGE_MN,
    TRIAL_DURATION_SECONDS,
};
