use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rainydive_core::{
    merge_excel_files as core_merge_excel_files, AgentEngine, AgentState, AppSettings, CustomPhrase, EmergencyStop,
    ExcelMergeSummary, FileCategory, Intent, JournalEntry, OperatingMode, PendingApproval,
    PersonalStore, RouteResult, SafetyConfig, SecretStore, VoiceProfile,
};
use rainydive_windows::{
    audio::AudioLevel,
    control::{click_at, dictate_unicode, launch_app},
    grid::cell_center,
    hotkey::HotkeyListener,
    single_instance::SingleInstanceGuard,
    window::apply_window_command,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, LogicalSize, Size, State, WebviewWindow};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppStateSnapshot {
    pub agent_state: AgentState,
    pub mode: OperatingMode,
    pub listening: bool,
    pub wake_word_enabled: bool,
    pub dry_run: bool,
    pub emergency_stopped: bool,
    pub step_budget: usize,
    pub steps_used: usize,
    pub pending_approval: Option<PendingApproval>,
    pub configured_providers: Vec<String>,
    pub secret_protection: String,
    pub voice_profile: VoiceProfile,
    pub audio_level: AudioLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileItem {
    pub name: String,
    pub path: String,
    pub extension: String,
    pub size_bytes: u64,
}

pub struct SharedState {
    pub engine: Mutex<AgentEngine>,
    pub stop: EmergencyStop,
    pub personal: PersonalStore,
    pub secrets: SecretStore,
    pub listening: Mutex<bool>,
    pub audio_level: Mutex<AudioLevel>,
    _hotkey: Mutex<Option<HotkeyListener>>,
    _single_instance: Mutex<Option<SingleInstanceGuard>>,
}

impl SharedState {
    pub fn new(data_dir: PathBuf) -> Self {
        let personal = PersonalStore::new(data_dir.join("personal"));
        let secrets = SecretStore::new(data_dir.join("vault.dat"));
        let settings = personal.load_settings();
        let stop = EmergencyStop::new();
        let config = SafetyConfig {
            step_budget: settings.step_budget,
            dry_run: settings.dry_run_default,
            ..Default::default()
        };
        let engine = AgentEngine::new(stop.clone(), config);

        Self {
            engine: Mutex::new(engine),
            stop,
            personal,
            secrets,
            listening: Mutex::new(false),
            audio_level: Mutex::new(AudioLevel {
                rms: 0.0,
                db: -96.0,
                speech_detected: false,
            }),
            _hotkey: Mutex::new(None),
            _single_instance: Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let settings = self.personal.load_settings();
        let engine = self.engine.lock().unwrap();
        let listening = *self.listening.lock().unwrap();
        let audio_level = self.audio_level.lock().unwrap().clone();
        let configured_providers = self.secrets.configured_providers().unwrap_or_default();
        let voice_profile = self.personal.load_voice_profile().unwrap_or_default();

        AppStateSnapshot {
            agent_state: engine.state(),
            mode: settings.mode,
            listening,
            wake_word_enabled: settings.wake_word_enabled,
            dry_run: engine.config().dry_run,
            emergency_stopped: self.stop.is_stopped(),
            step_budget: engine.config().step_budget,
            steps_used: engine.steps_used(),
            pending_approval: engine.pending_approval().cloned(),
            configured_providers,
            secret_protection: SecretStore::protection_label().to_string(),
            voice_profile,
            audio_level,
        }
    }
}

fn emit_state(app: &AppHandle, state: &SharedState) {
    let _ = app.emit("rainydive://state", state.snapshot());
}

fn emit_journal(app: &AppHandle, entry: &JournalEntry) {
    let _ = app.emit("rainydive://journal", entry);
}

#[tauri::command]
fn get_app_state(state: State<'_, Arc<SharedState>>) -> AppStateSnapshot {
    state.snapshot()
}

#[tauri::command]
fn run_command(
    command: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<RouteResult, String> {
    let settings = state.personal.load_settings();
    let phrases = state.personal.load_phrases();
    let mut result = {
        let mut engine = state.engine.lock().unwrap();
        engine.submit_command(&command, &settings.mode, &phrases)
    };

    // Execute safe deterministic offline OS actions when not in pending approval / clarify state.
    if result.executed_offline && result.pending_approval.is_none() {
        let token = state.stop.token();
        let dry_run = state.engine.lock().unwrap().config().dry_run;
        match &result.intent {
            Intent::OpenApp { app: target } => {
                if let Ok(outcome) = launch_app(target, dry_run, &token) {
                    result.message_mn = outcome.detail_mn;
                }
            }
            Intent::Dictate { text } => {
                if let Ok(outcome) = dictate_unicode(text, dry_run, false, &token) {
                    result.message_mn = outcome.detail_mn;
                }
            }
            Intent::Window { command: wcmd } => {
                if let Ok(msg) = apply_window_command(wcmd, dry_run, &token) {
                    result.message_mn = msg;
                }
            }
            Intent::VoiceGrid { cell: Some(c) } => {
                if let Some((x, y)) = cell_center(1920, 1080, *c) {
                    if let Ok(outcome) = click_at(x, y, dry_run, &token) {
                        result.message_mn = format!("3×3 Тор #{}: {}", c, outcome.detail_mn);
                    }
                }
            }
            _ => {}
        }
    }

    emit_journal(&app, &result.journal_entry);
    emit_state(&app, &state);
    Ok(result)
}

#[tauri::command]
fn approve_action(
    approval_id: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<JournalEntry, String> {
    let entry = state.engine.lock().unwrap().approve_pending(&approval_id)?;
    emit_journal(&app, &entry);
    emit_state(&app, &state);
    Ok(entry)
}

#[tauri::command]
fn cancel_action(app: AppHandle, state: State<'_, Arc<SharedState>>) -> JournalEntry {
    let entry = state.engine.lock().unwrap().cancel_pending();
    emit_journal(&app, &entry);
    emit_state(&app, &state);
    entry
}

#[tauri::command]
fn trigger_emergency_stop(app: AppHandle, state: State<'_, Arc<SharedState>>) -> JournalEntry {
    *state.listening.lock().unwrap() = false;
    let entry = state.engine.lock().unwrap().trigger_emergency_stop();
    emit_journal(&app, &entry);
    emit_state(&app, &state);
    entry
}

#[tauri::command]
fn reset_emergency_stop(app: AppHandle, state: State<'_, Arc<SharedState>>) -> AppStateSnapshot {
    state.engine.lock().unwrap().reset_emergency_stop();
    let snap = state.snapshot();
    emit_state(&app, &state);
    snap
}

#[tauri::command]
fn toggle_listening(
    enabled: bool,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> AppStateSnapshot {
    if state.stop.is_stopped() && enabled {
        state.engine.lock().unwrap().reset_emergency_stop();
    }
    *state.listening.lock().unwrap() = enabled;
    let level = AudioLevel {
        rms: if enabled { 0.14 } else { 0.0 },
        db: if enabled { -17.0 } else { -96.0 },
        speech_detected: enabled,
    };
    *state.audio_level.lock().unwrap() = level.clone();
    let _ = app.emit("rainydive://audio-level", level);
    let snap = state.snapshot();
    emit_state(&app, &state);
    snap
}

#[tauri::command]
fn set_mode(
    mode: OperatingMode,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<AppStateSnapshot, String> {
    let mut settings = state.personal.load_settings();
    settings.mode = mode;
    state
        .personal
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    let snap = state.snapshot();
    emit_state(&app, &state);
    Ok(snap)
}

#[tauri::command]
fn set_dry_run(
    dry_run: bool,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<AppStateSnapshot, String> {
    state.engine.lock().unwrap().set_dry_run(dry_run);
    let mut settings = state.personal.load_settings();
    settings.dry_run_default = dry_run;
    state
        .personal
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    let snap = state.snapshot();
    emit_state(&app, &state);
    Ok(snap)
}

#[tauri::command]
fn list_files(folder: Option<String>, category: FileCategory) -> Result<Vec<FileItem>, String> {
    let dir = folder
        .filter(|f| !f.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let exts = category.extensions();
    let mut items = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| format!("Хавтас уншиж чадсангүй: {}", e))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !exts.is_empty() && !exts.contains(&ext.as_str()) {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        items.push(FileItem {
            name,
            path: path.display().to_string(),
            extension: ext,
            size_bytes,
        });
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

#[tauri::command]
fn merge_excel_files(
    inputs: Vec<String>,
    output_path: String,
) -> Result<ExcelMergeSummary, String> {
    let paths: Vec<PathBuf> = inputs.into_iter().map(PathBuf::from).collect();
    core_merge_excel_files(&paths, PathBuf::from(output_path).as_path()).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_phrases(state: State<'_, Arc<SharedState>>) -> Vec<CustomPhrase> {
    state.personal.load_phrases()
}

#[tauri::command]
fn save_phrase(
    phrase: CustomPhrase,
    state: State<'_, Arc<SharedState>>,
) -> Result<Vec<CustomPhrase>, String> {
    state
        .personal
        .upsert_phrase(phrase)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_phrase(
    id: String,
    state: State<'_, Arc<SharedState>>,
) -> Result<Vec<CustomPhrase>, String> {
    state.personal.delete_phrase(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<SharedState>>) -> AppSettings {
    state.personal.load_settings()
}

#[tauri::command]
fn save_settings(
    settings: AppSettings,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<AppSettings, String> {
    {
        let mut engine = state.engine.lock().unwrap();
        engine.set_dry_run(settings.dry_run_default);
        engine.set_step_budget(settings.step_budget);
    }
    state
        .personal
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    emit_state(&app, &state);
    Ok(settings)
}

#[tauri::command]
fn save_api_key(
    provider: String,
    key: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<Vec<String>, String> {
    state
        .secrets
        .set_secret(&provider, &key)
        .map_err(|e| e.to_string())?;
    let providers = state
        .secrets
        .configured_providers()
        .map_err(|e| e.to_string())?;
    emit_state(&app, &state);
    Ok(providers)
}

#[tauri::command]
fn clear_api_keys(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<Vec<String>, String> {
    state.secrets.clear_all().map_err(|e| e.to_string())?;
    emit_state(&app, &state);
    Ok(Vec::new())
}

#[tauri::command]
fn set_window_mode(window: WebviewWindow, mode: String) -> Result<(), String> {
    let size = match mode.as_str() {
        "pill" => LogicalSize::new(320.0, 60.0),
        "card" => LogicalSize::new(380.0, 420.0),
        "settings" => LogicalSize::new(960.0, 640.0),
        other => return Err(format!("Тодорхойгүй цонхны горим: {}", other)),
    };
    window
        .set_size(Size::Logical(size))
        .map_err(|e| e.to_string())?;
    if mode == "settings" || mode == "card" {
        let _ = window.center();
    }
    Ok(())
}

#[tauri::command]
fn get_journal(state: State<'_, Arc<SharedState>>) -> Vec<JournalEntry> {
    state.engine.lock().unwrap().journal().to_vec()
}

pub fn run() {
    let single_guard = match SingleInstanceGuard::acquire() {
        Ok(guard) => Some(guard),
        Err(_) => return,
    };

    let data_dir = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("rainydive-v2"))
        .join("RainydiveV2");

    let shared = Arc::new(SharedState::new(data_dir));
    *shared._single_instance.lock().unwrap() = single_guard;

    let shared_for_setup = Arc::clone(&shared);

    tauri::Builder::default()
        .manage(shared)
        .setup(move |app| {
            let handle = app.handle().clone();
            let st = Arc::clone(&shared_for_setup);
            let listener = HotkeyListener::start(
                st.stop.clone(),
                Arc::new(move || {
                    let entry = st.engine.lock().unwrap().trigger_emergency_stop();
                    let _ = handle.emit("rainydive://journal", entry);
                    let _ = handle.emit("rainydive://state", st.snapshot());
                }),
            );
            *shared_for_setup._hotkey.lock().unwrap() = Some(listener);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            run_command,
            approve_action,
            cancel_action,
            trigger_emergency_stop,
            reset_emergency_stop,
            toggle_listening,
            set_mode,
            set_dry_run,
            list_files,
            merge_excel_files,
            get_phrases,
            save_phrase,
            delete_phrase,
            get_settings,
            save_settings,
            save_api_key,
            clear_api_keys,
            set_window_mode,
            get_journal,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rainydive v2");
}
