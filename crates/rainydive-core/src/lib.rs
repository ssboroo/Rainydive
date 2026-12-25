pub mod agent;
pub mod cloud;
pub mod excel;
pub mod intent;
pub mod personal;
pub mod secret;
pub mod speech;

pub use agent::{
    AgentEngine, AgentState, CancelToken, EmergencyStop, JournalEntry, PendingApproval, RiskLevel,
    RouteResult, SafetyConfig,
};
pub use agent::{AgentStepEvent, GoalPendingApproval, GoalRiskLevel, GoalRunResult, GoalTaskState,
    ObservationContext, ObservedElement, PlannedStep, StepPhase};
pub use excel::{inspect_excel, merge_excel_files, ExcelError, ExcelInspectSummary, ExcelMergeSummary};
pub use intent::{parse_command, AppTarget, FileCategory, Intent, VolumeCommand, WindowCommand};
pub use personal::{
    AppSettings, CloudLlmProvider, CloudSttProvider, CustomPhrase, OfflineSpeechModel,
    OperatingMode, PersonalStore, VoiceProfile,
};
pub use secret::SecretStore;
pub use speech::{
    compute_sha256, verify_sha256, DownloadProgress, ModelInfo, ModelManager, OfflineSpeechRunner,
    SpeechError, SpeechTranscript, encode_wav_16k_mono, SpeechEngineStatus, DiscoveredBinary,
    BinarySource, detect_engine_status, detect_engine_status_with, discover_speech_binary,
    clean_whisper_output, whisper_cli_args, build_whisper_multipart, transcribe_wav_cloud,
    MONGOLIAN_WHISPER_PROMPT, DEFAULT_MODEL_ID, SMALL_MODEL_ID, FAST_MODEL_ID, CUSTOM_MODEL_ID,
};
