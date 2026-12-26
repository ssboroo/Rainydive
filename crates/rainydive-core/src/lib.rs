pub mod agent;
pub mod apps_catalog;
pub mod chat;
pub mod cloud;
pub mod excel;
pub mod intent;
pub mod license;
pub mod moonshine;
pub mod personal;
pub mod secret;
pub mod speech;
pub mod telegram;
pub mod weather;

pub use agent::{
    AgentEngine, AgentState, CancelToken, EmergencyStop, JournalEntry, PendingApproval, RiskLevel,
    RouteResult, SafetyConfig,
};
pub use agent::{
    AgentStepEvent, GoalPendingApproval, GoalRiskLevel, GoalRunResult, GoalTaskState,
    ObservationContext, ObservedElement, PlannedStep, StepPhase,
};
pub use apps_catalog::{
    all_catalog_apps, catalog_dtos, find_catalog_app, find_catalog_app_by_id, CatalogApp,
    CatalogAppDto, APPS_CATALOG,
};
pub use excel::{
    inspect_excel, merge_excel_files, ExcelError, ExcelInspectSummary, ExcelMergeSummary,
};
pub use intent::{
    eval_math_expression, extract_math_expression, format_math_result, parse_command, AppTarget,
    FileCategory, HotkeyAction, Intent, ScrollDirection, VolumeCommand, WindowCommand,
};
pub use moonshine::{
    greedy_argmax, greedy_decode_tokens, moonshine_pack_complete, moonshine_pack_files,
    moonshine_pack_size_bytes, resolve_moonshine_pack_dir, MoonshineTokenizer,
    MoonshineTokenizerError, MOONSHINE_BOS_ID, MOONSHINE_DECODER_FILE, MOONSHINE_DIR_NAME,
    MOONSHINE_ENCODER_FILE, MOONSHINE_EOS_ID, MOONSHINE_HIDDEN_SIZE, MOONSHINE_MAX_LENGTH,
    MOONSHINE_MODEL_ID, MOONSHINE_ONNX_DIR_ENV, MOONSHINE_PAD_ID, MOONSHINE_SAMPLE_RATE,
    MOONSHINE_SP_OFFSET, MOONSHINE_TOKENIZER_FILE, MOONSHINE_TOKENIZER_SHA256,
    MOONSHINE_TOKENIZER_URL, MOONSHINE_VOCAB_SIZE,
};
pub use personal::{
    AppSettings, CloudLlmProvider, CloudSttProvider, CustomPhrase, OfflineSpeechModel,
    OperatingMode, PersonalStore, VoiceProfile,
};
pub use secret::SecretStore;
pub use speech::{
    build_whisper_multipart, clean_whisper_output, compute_sha256, detect_engine_status,
    detect_engine_status_with, discover_speech_binary, encode_wav_16k_mono,
    resolve_offline_engine_choice, transcribe_wav_cloud, verify_sha256, whisper_cli_args,
    whisper_cli_args_with_output, BinarySource, DiscoveredBinary, DownloadProgress, ModelInfo,
    ModelManager, OfflineEngineChoice, OfflineSpeechRunner, SpeechEngineStatus, SpeechError,
    SpeechTranscript, CUSTOM_MODEL_ID, DEFAULT_MODEL_ID, FAST_MODEL_ID, MONGOLIAN_WHISPER_PROMPT,
    MOONSHINE_CATALOG_ID, SILERO_VAD_FILE, SILERO_VAD_SHA256, SILERO_VAD_URL, SMALL_MODEL_ID,
    TURBO_MODEL_ID,
};
pub use weather::fetch_live_weather_mn;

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
