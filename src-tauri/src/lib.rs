mod office;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rainydive_core::{
    merge_excel_files as core_merge_excel_files, AgentEngine, AgentState, AppSettings,
    CustomPhrase, EmergencyStop, ExcelMergeSummary, FileCategory, Intent, JournalEntry, WindowCommand, ModelInfo,
    ModelManager, OperatingMode, PendingApproval, PersonalStore, RouteResult, SafetyConfig,
    AppTarget, CancelToken, GoalRunResult, VolumeCommand, GoalTaskState, ObservationContext, ObservedElement, StepPhase,
    LicenseManager, LicenseStatusDto, SecretStore, VoiceProfile, OfflineSpeechRunner, OfflineSpeechModel, encode_wav_16k_mono, SpeechEngineStatus,
    detect_engine_status, transcribe_wav_cloud, CloudSttProvider, FAST_MODEL_ID,
    authorize_or_pair, get_updates, send_message, telegram_help_text, verify_bot_token,
    AuthDecision, TelegramStatus,
    list_ollama_models, AiBrainConfig, AiBrainMode, AiBrainStatus,
    CloudAiPreset, CloudChatTarget,
    catalog_dtos, fetch_live_weather_mn, find_catalog_app, find_catalog_app_by_id,
    CatalogAppDto, HotkeyAction,
};
use rainydive_windows::{
    audio::{list_input_devices, AudioCaptureHandle, AudioDeviceInfo, AudioLevel, VadConfig},
    autostart::{is_autostart_enabled, set_autostart_enabled},
    control::{
        adjust_system_volume, click_at, dictate_unicode, launch_app, open_url,
        close_app_window, execute_hotkey_action, launch_catalog_app, launch_dynamic_app,
        scroll_mouse, send_calculator_expression, send_ctrl_shortcut, switch_to_app,
        wait_for_window_focus, VolumeAction,
    },
    grid::cell_center,
    hotkey::HotkeyListener,
    single_instance::SingleInstanceGuard,
    window::{apply_window_command, snap_foreground_window, SnapSide},
    sonur_tts::{default_tts_dir, download_sonur_voice_pack, get_sonur_status, SonurStatus as RainyVoiceStatus},
    tts::{TtsConfig, TtsSpeaker},
};
use std::sync::mpsc;
use serde::{Deserialize, Serialize};
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Size, State, WebviewWindow};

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
    pub audio_status_mn: String,
    pub selected_audio_device: Option<String>,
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
    samples: rainydive_core::samples::Bank,
    repetitions: Mutex<rainydive_core::simple::Repetition>,
    pub secrets: SecretStore,
    pub license: LicenseManager,
    pub models: ModelManager,
    pub listening: Mutex<bool>,
    pub audio_level: Mutex<AudioLevel>,
    pub audio_status_mn: Mutex<String>,
    pub selected_audio_device: Mutex<Option<String>>,
    pub capture: Mutex<Option<AudioCaptureHandle>>,
    pub tts: TtsSpeaker,
    voice_epoch: AtomicUsize,
    office: Mutex<office::Session>,
    calibrating: AtomicBool,
    pub telegram_status: Mutex<TelegramStatus>,
    pub telegram_stop: Mutex<Option<Arc<AtomicBool>>>,
    _hotkey: Mutex<Option<HotkeyListener>>,
    _single_instance: Mutex<Option<SingleInstanceGuard>>,
}

impl SharedState {
    pub fn new(data_dir: PathBuf) -> Self {
        let personal = PersonalStore::new(data_dir.join("personal"));
        let secrets = SecretStore::new(data_dir.join("vault.dat"));
        let license = LicenseManager::new(data_dir.join("license.dat"), env!("CARGO_PKG_VERSION"));
        let models = ModelManager::new(ModelManager::default_dir());
        let settings = personal.load_settings();
        let stop = EmergencyStop::new();
        let config = SafetyConfig {
            step_budget: settings.step_budget,
            dry_run: settings.dry_run_default,
            ..Default::default()
        };
        let engine = AgentEngine::new(stop.clone(), config);
        let tts = TtsSpeaker::new(TtsConfig {
            enabled: settings.tts_enabled,
            rate: settings.tts_rate,
            volume: settings.tts_volume,
            voice: settings.tts_voice.clone(),
        });
        let has_tg_token = secrets
            .get_secret("telegram_bot_token")
            .ok()
            .flatten()
            .map(|t| !t.trim().is_empty())
            .unwrap_or(false);
        let initial_tg = TelegramStatus {
            enabled: settings.telegram_enabled,
            has_token: has_tg_token,
            paired_chat_id: settings.telegram_allowed_chat_id,
            ..Default::default()
        };

        Self {
            engine: Mutex::new(engine),
            stop,
            repetitions: Mutex::default(),
            samples: rainydive_core::samples::Bank::new(data_dir.join("samples-v1")),
            personal,
            secrets,
            license,
            models,
            listening: Mutex::new(false),
            audio_level: Mutex::new(AudioLevel::default()),
            audio_status_mn: Mutex::new("Микрофон бэлэн".to_string()),
            selected_audio_device: Mutex::new(None),
            capture: Mutex::new(None),
            tts,
            voice_epoch: AtomicUsize::new(0),
            office: Mutex::default(),
            calibrating: AtomicBool::new(false),
            telegram_status: Mutex::new(initial_tg),
            telegram_stop: Mutex::new(None),
            _hotkey: Mutex::new(None),
            _single_instance: Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let settings = self.personal.load_settings();
        let engine = self.engine.lock().unwrap();
        let listening = *self.listening.lock().unwrap();
        let audio_level = self.audio_level.lock().unwrap().clone();
        let audio_status_mn = self.audio_status_mn.lock().unwrap().clone();
        let selected_audio_device = self.selected_audio_device.lock().unwrap().clone();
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
            audio_status_mn,
            selected_audio_device,
        }
    }
}

fn emit_state(app: &AppHandle, state: &SharedState) {
    let _ = app.emit("rainydive://state", state.snapshot());
}

fn emit_journal(app: &AppHandle, entry: &JournalEntry) {
    let _ = app.emit("rainydive://journal", entry);
}

fn focus_window_in_mode(app: &AppHandle, mode: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let size = match mode {
            "pill" => LogicalSize::new(320.0, 60.0),
            "settings" => LogicalSize::new(960.0, 640.0),
            _ => LogicalSize::new(380.0, 420.0),
        };
        let _ = window.set_min_size(Some(if mode == "pill" {
            LogicalSize::new(320.0, 60.0)
        } else {
            LogicalSize::new(320.0, 360.0)
        }));
        let _ = window.set_size(Size::Logical(size));
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("rainydive://window-mode", mode);
    }
}


#[tauri::command]
async fn sample_bank(
    action: String,
    state: State<'_, Arc<SharedState>>,
) -> Result<(rainydive_core::samples::Info, Option<String>), String> {
    let state = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut exported = None;
        match action.as_str() {
            "info" => {}
            "enable" => state.samples.configure(true, false)?,
            "disable" => state.samples.configure(false, false)?,
            "clear" => state.samples.configure(false, true)?,
            "export" => {
                let path = resolve_user_home().join("Downloads");
                if !path.is_dir() { return Err("Downloads хавтас олдсонгүй.".to_owned()); }
                exported = Some(state.samples.export(&path)?);
            }
            _ => return Err("Дэмжээгүй үйлдэл.".into()),
        }
        Ok((state.samples.info()?, exported))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_apps_catalog() -> Vec<CatalogAppDto> {
    catalog_dtos()
}

#[tauri::command]
fn open_catalog_app(
    app_id: String,
    state: State<'_, Arc<SharedState>>,
) -> Result<String, String> {
    state.license.ensure_allowed()?;
    if state.stop.is_stopped() {
        return Err("Яаралтай зогсоолт идэвхтэй байна.".to_string());
    }
    let Some(app) = find_catalog_app_by_id(&app_id) else {
        return Err(format!("«{}» программ жагсаалтаас олдсонгүй.", app_id));
    };
    let dry_run = state.engine.lock().unwrap().config().dry_run;
    let token = state.stop.token();
    launch_catalog_app(app, dry_run, &token)
        .map(|o| o.detail_mn)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn get_app_state(state: State<'_, Arc<SharedState>>) -> AppStateSnapshot {
    state.snapshot()
}

#[tauri::command]
async fn run_command(
    command: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<RouteResult, String> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || execute_command(&command, &app, &shared))
        .await.map_err(|e| e.to_string())?
}

/// Shared intent/agent command handler used by typed commands and the live voice loop.
fn execute_command(
    command: &str,
    app: &AppHandle,
    state: &SharedState,
) -> Result<RouteResult, String> {
    state.license.ensure_allowed()?;
    let settings = state.personal.load_settings();
    let phrases = state.personal.load_phrases();
    let resolved = rainydive_core::intent::resolve_desktop(command, &phrases).ok_or_else(String::new)?;
    let command = resolved.as_str();
    if !rainydive_core::intent::desktop_command(command, &phrases) {
        return Err(String::new());
    }
    let mut result = {
        let mut engine = state.engine.lock().unwrap();
        engine.submit_command(command, &settings.mode, &phrases)
    };

    let mut action_error = None;
    if result.executed_offline && result.pending_approval.is_none()
        && result.journal_entry.outcome != "cancelled" && result.journal_entry.outcome != "clarify" {
        let token = state.stop.token();
        let dry_run = state.engine.lock().unwrap().config().dry_run;
        match &result.intent {
            Intent::OpenApp { app: target } => {
                match launch_app(target, dry_run, &token) {
                    Ok(outcome) => result.message_mn = outcome.detail_mn,
                    Err(e) => action_error = Some(e.to_string()),
                }
            }
            Intent::OpenCatalogApp { app_id, name } => {
                if let Some(app) = find_catalog_app_by_id(app_id) {
                    match launch_catalog_app(app, dry_run, &token) {
                        Ok(o) => result.message_mn = o.detail_mn,
                        Err(e) => action_error = Some(e.to_string()),
                    }
                } else {
                    action_error = Some(format!("«{}» программ жагсаалтаас олдсонгүй.", name));
                }
            }
            Intent::OpenDynamicApp { query } => {
                match launch_dynamic_app(query, dry_run, &token) {
                    Ok(o) => result.message_mn = o.detail_mn,
                    Err(e) => result.message_mn = e.to_string(),
                }
            }
            Intent::SwitchApp { target } => {
                let hints: Vec<&str> = find_catalog_app(target)
                    .map(|a| a.window_hints.to_vec())
                    .unwrap_or_else(|| vec![target.as_str()]);
                match switch_to_app(&hints, target, dry_run, &token) {
                    Ok(o) => result.message_mn = o.detail_mn,
                    Err(e) => result.message_mn = e.to_string(),
                }
            }
            Intent::CloseApp { target } => {
                let hints: Vec<&str> = find_catalog_app(target)
                    .map(|a| a.window_hints.to_vec())
                    .unwrap_or_else(|| vec![target.as_str()]);
                match close_app_window(&hints, target, dry_run, &token) {
                    Ok(o) => result.message_mn = o.detail_mn,
                    Err(e) => result.message_mn = e.to_string(),
                }
            }
            Intent::Hotkey { action, label_mn } => {
                match execute_hotkey_action(*action, dry_run, &token) {
                    Ok(o) => {
                        result.message_mn = if o.dry_run {
                            o.detail_mn
                        } else {
                            format!("{} гүйцэтгэлээ.", label_mn)
                        };
                    }
                    Err(e) => result.message_mn = e.to_string(),
                }
            }
            Intent::Scroll { direction, clicks } => {
                match scroll_mouse(*direction, *clicks, dry_run, &token) {
                    Ok(o) => result.message_mn = o.detail_mn,
                    Err(e) => result.message_mn = e.to_string(),
                }
            }
            Intent::PlayMusic { query, platform } => {
                match query.as_deref() {
                    Some(q) if platform == "spotify" => {
                        let enc = rainydive_core::intent::percent_encode_query(q);
                        let url = format!("https://open.spotify.com/search/{}", enc);
                        let _ = open_url(&url, dry_run, &token);
                        result.message_mn = format!("Spotify дээр «{}» хайж нээлээ.", q);
                    }
                    Some(q) => {
                        let enc = rainydive_core::intent::percent_encode_query(q);
                        let url = format!("https://www.youtube.com/results?search_query={}", enc);
                        let _ = open_url(&url, dry_run, &token);
                        result.message_mn = format!("YouTube дээр «{}» дуу хайж нээлээ.", q);
                    }
                    None if platform == "spotify" => {
                        let _ = open_url("https://open.spotify.com", dry_run, &token);
                        result.message_mn = "Spotify нээлээ.".to_string();
                    }
                    None if platform == "youtube" => {
                        let _ = open_url("https://music.youtube.com", dry_run, &token);
                        result.message_mn = "YouTube Music нээлээ.".to_string();
                    }
                    None => {
                        let _ = execute_hotkey_action(HotkeyAction::MediaPlayPause, dry_run, &token);
                        result.message_mn = "Хөгжим тоглуулах / түр зогсоох команд өглөө.".to_string();
                    }
                }
            }
            Intent::OpenUrl { label, url } => {
                match open_url(url, dry_run, &token) {
                    Ok(o) => {
                        result.message_mn = if o.dry_run {
                            o.detail_mn
                        } else {
                            format!("{} нээлээ.", label)
                        };
                    }
                    Err(e) => action_error = Some(e.to_string()),
                }
            }
            Intent::OfficeOpen { .. } | Intent::OfficeFind { .. } | Intent::OfficePick { .. } | Intent::OfficeNext => {
                if dry_run { result.message_mn = "Туршилтын горимд баримтад хүрсэнгүй.".into(); }
                else if let Ok(mut session) = state.office.try_lock() {
                    match session.run(&result.intent,&token) {
                        Ok(msg) => result.message_mn=msg,
                        Err(msg) => action_error=Some(msg),
                    }
                } else { action_error=Some("Өмнөх үйлдэл үргэлжилж байна.".into()); }
            }
            Intent::ListFiles { category, .. } => {
                let home = resolve_user_home();
                let uri = rainydive_core::documents::search_uri(command, category, &home.to_string_lossy());
                match rainydive_windows::control::show_documents(&uri, dry_run, &token) {
                    Ok(()) if dry_run => result.message_mn = "Файлын хайлт нээх байсан.".into(),
                    Ok(()) => result.message_mn = "Файл хөтөч дээр хайлт эхэллээ.".into(),
                    Err(e) => action_error = Some(e),
                }
            }
            Intent::OpenFolder { folder } => {
                let dirs = resolve_user_folders();
                let path = match folder.as_str() {
                    "downloads" => Some(dirs.downloads),
                    "documents" => Some(dirs.documents),
                    "desktop" => Some(dirs.desktop),
                    _ => None,
                };
                if let Some(path) = path {
                    match rainydive_windows::control::show_documents(&path, dry_run, &token) {
                        Ok(()) if dry_run => result.message_mn = "Хавтас нээх байсан.".into(),
                        Ok(()) => result.message_mn = "Хавтас нээх хүсэлт илгээлээ.".into(),
                        Err(e) => action_error = Some(e),
                    }
                } else {
                    action_error = Some("Хавтасны нэрийг тодруулна уу.".into());
                }
            }
            Intent::CheckWeather { city } => {
                match fetch_live_weather_mn(city) {
                    Ok(summary) => result.message_mn = summary,
                    Err(_) => {
                        let enc = rainydive_core::intent::percent_encode_query(city);
                        let url = format!("https://wttr.in/{}", enc);
                        let _ = open_url(&url, dry_run, &token);
                        result.message_mn = format!("{} цаг агаарыг хөтчөөр нээлээ.", city);
                    }
                }
            }
            Intent::ComposeEmail { to, subject, body } => {
                let mailto = format!(
                    "mailto:{}?subject={}&body={}",
                    to,
                    rainydive_core::intent::percent_encode_query(subject),
                    rainydive_core::intent::percent_encode_query(body)
                );
                let _ = open_url(&mailto, dry_run, &token);
                result.message_mn = if to.is_empty() {
                    "Шинэ имэйл бичих цонхыг нээлээ. Шалгаад илгээгээрэй.".to_string()
                } else {
                    format!("{} руу имэйл бичих цонхыг бэлдлээ. Шалгаад илгээгээрэй.", to)
                };
            }
            Intent::CheckTimeDate => {
                use chrono::Datelike;
                use chrono::Timelike;
                let now = chrono::Local::now();
                result.message_mn = format!(
                    "Одоо {} цаг {:02} минут, өнөөдөр {} оны {} сарын {}-ны өдөр байна.",
                    now.hour(),
                    now.minute(),
                    now.year(),
                    now.month(),
                    now.day()
                );
            }
            Intent::Calculate {
                expression,
                open_app,
                computed_result,
            } => {
                if *open_app {
                    let _ = launch_app(&AppTarget::Calculator, dry_run, &token);
                    if !dry_run {
                        let _ = wait_for_window_focus(
                            &["calculator", "тооны машин", "calc"],
                            3500,
                            &token,
                        );
                    }
                }
                let calc_res = send_calculator_expression(expression, dry_run, &token);
                result.message_mn = match (computed_result.as_deref(), calc_res) {
                    (Some(ans), Ok(_)) if dry_run => {
                        format!("[Dry-Run] Тооны машинд {} = {} бодох байсан", expression, ans)
                    }
                    (Some(ans), Ok(_)) => {
                        format!("{} = {} (Тооны машинд бодлоо)", expression, ans)
                    }
                    (Some(ans), Err(_)) => {
                        format!("{} = {}", expression, ans)
                    }
                    (None, Ok(outcome)) => outcome.detail_mn,
                    (None, Err(err)) => format!("Тооцоолол амжилтгүй: {}", err),
                };
            }
            Intent::OpenAndType { app: target, text, save } => {
                let _ = launch_app(target, dry_run, &token);
                if !dry_run {
                    let hints: &[&str] = match target {
                        AppTarget::Notepad => &["notepad", "тэмдэглэл", "untitled"],
                        _ => &[target.display_mn()],
                    };
                    let _ = wait_for_window_focus(hints, 3000, &token);
                }
                match dictate_unicode(text, dry_run, false, &token) {
                    Ok(_) if dry_run => {
                        result.message_mn = format!(
                            "[Dry-Run] {} нээгээд «{}» бичих байсан",
                            target.display_mn(),
                            text
                        );
                    }
                    Ok(_) => {
                        if *save {
                            let _ = send_ctrl_shortcut(0x53, dry_run, &token);
                            result.message_mn = format!(
                                "{} нээгээд «{}» бичиж хадгалах цонх нээлээ",
                                target.display_mn(),
                                text
                            );
                        } else {
                            result.message_mn = format!(
                                "{} нээгээд «{}» бичлээ",
                                target.display_mn(),
                                text
                            );
                        }
                    }
                    Err(err) => {
                        result.message_mn = format!("Бичих үед алдаа гарлаа: {}", err);
                    }
                }
            }
            Intent::WebSearch { engine, query, url } => {
                match open_url(url, dry_run, &token) {
                    Ok(_) if dry_run => {
                        result.message_mn = format!("[Dry-Run] {} дээр «{}» хайх байсан", engine, query);
                    }
                    Ok(_) => {
                        result.message_mn = format!("{} дээр «{}» хайж нээлээ", engine, query);
                    }
                    Err(err) => {
                        result.message_mn = format!("Хөтөч нээж чадсангүй: {}", err);
                    }
                }
            }
            Intent::AgentPlan { steps_hint, .. } if steps_hint.len() >= 2 => {
                let mut completed_steps = Vec::new();
                let mut last_app: Option<AppTarget> = None;
                for sub in steps_hint {
                    if token.is_cancelled() {
                        break;
                    }
                    let sub_intent = rainydive_core::parse_command(sub, &phrases);
                    match sub_intent {
                        Intent::OpenApp { app: target } => {
                            if let Ok(o) = launch_app(&target, dry_run, &token) {
                                last_app = Some(target);
                                completed_steps.push(o.detail_mn);
                            }
                        }
                        Intent::OpenCatalogApp { app_id, .. } => {
                            if let Some(app) = find_catalog_app_by_id(&app_id) {
                                if let Ok(o) = launch_catalog_app(app, dry_run, &token) {
                                    if !dry_run {
                                        let _ = wait_for_window_focus(app.window_hints, 3500, &token);
                                    }
                                    completed_steps.push(o.detail_mn);
                                }
                            }
                        }
                        Intent::OpenDynamicApp { query } => {
                            if let Ok(o) = launch_dynamic_app(&query, dry_run, &token) {
                                completed_steps.push(o.detail_mn);
                            }
                        }
                        Intent::Hotkey { action, label_mn } => {
                            if execute_hotkey_action(action, dry_run, &token).is_ok() {
                                completed_steps.push(label_mn);
                            }
                        }
                        Intent::Scroll { direction, clicks } => {
                            if let Ok(o) = scroll_mouse(direction, clicks, dry_run, &token) {
                                completed_steps.push(o.detail_mn);
                            }
                        }
                        Intent::OpenUrl { label, url } => {
                            if open_url(&url, dry_run, &token).is_ok() {
                                completed_steps.push(format!("{} нээлээ", label));
                            }
                        }
                        Intent::CloseApp { target } => {
                            let hints: Vec<&str> = find_catalog_app(&target)
                                .map(|a| a.window_hints.to_vec())
                                .unwrap_or_else(|| vec![target.as_str()]);
                            if let Ok(o) = close_app_window(&hints, &target, dry_run, &token) {
                                completed_steps.push(o.detail_mn);
                            }
                        }
                        Intent::Calculate { expression, open_app, computed_result } => {
                            if open_app && !matches!(last_app, Some(AppTarget::Calculator)) {
                                let _ = launch_app(&AppTarget::Calculator, dry_run, &token);
                            }
                            if !dry_run {
                                let _ = wait_for_window_focus(&["calculator", "тооны машин", "calc"], 3500, &token);
                            }
                            let _ = send_calculator_expression(&expression, dry_run, &token);
                            completed_steps.push(match computed_result {
                                Some(ans) => format!("{} = {}", expression, ans),
                                None => format!("{} бодлоо", expression),
                            });
                        }
                        Intent::Dictate { text } => {
                            if !dry_run {
                                if let Some(AppTarget::Notepad) = last_app {
                                    let _ = wait_for_window_focus(&["notepad", "тэмдэглэл", "untitled"], 3000, &token);
                                }
                            }
                            if let Ok(o) = dictate_unicode(&text, dry_run, false, &token) {
                                completed_steps.push(o.detail_mn);
                            }
                        }
                        Intent::WebSearch { engine, query, url } => {
                            if open_url(&url, dry_run, &token).is_ok() {
                                completed_steps.push(format!("{} дээр «{}» хайлаа", engine, query));
                            }
                        }
                        Intent::Volume { action } => {
                            let vol = match action {
                                VolumeCommand::Up { steps } => VolumeAction::Up(steps),
                                VolumeCommand::Down { steps } => VolumeAction::Down(steps),
                                VolumeCommand::MuteToggle => VolumeAction::MuteToggle,
                            };
                            if let Ok(msg) = volume_with_dry_run(vol, dry_run, &token) {
                                completed_steps.push(msg);
                            }
                        }
                        Intent::Window { command: wcmd } => {
                            if let Ok(msg) = apply_window_command(&wcmd, dry_run, &token) {
                                completed_steps.push(msg);
                            }
                        }
                        _ => {}
                    }
                }
                if !completed_steps.is_empty() {
                    result.message_mn = completed_steps.join(" → ");
                }
            }
            Intent::Dictate { text } => {
                if let Ok(outcome) = dictate_unicode(text, dry_run, false, &token) {
                    result.message_mn = outcome.detail_mn;
                }
            }
            Intent::Window {
                command: wcmd @ (WindowCommand::SnapLeft | WindowCommand::SnapRight),
            } => {
                let side = if *wcmd == WindowCommand::SnapRight {
                    SnapSide::Right
                } else {
                    SnapSide::Left
                };
                match snap_with_dry_run(side, dry_run, &token) {
                    Ok(msg) => result.message_mn = msg,
                    Err(err) => result.message_mn = err,
                }
            }
            Intent::Window { command: wcmd } => {
                if let Ok(msg) = apply_window_command(wcmd, dry_run, &token) {
                    result.message_mn = msg;
                }
            }
            Intent::Volume { action } => {
                let volume = match action {
                    VolumeCommand::Up { steps } => VolumeAction::Up(*steps),
                    VolumeCommand::Down { steps } => VolumeAction::Down(*steps),
                    VolumeCommand::MuteToggle => VolumeAction::MuteToggle,
                };
                match volume_with_dry_run(volume, dry_run, &token) {
                    Ok(msg) => result.message_mn = msg,
                    Err(err) => action_error = Some(err),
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

        if !dry_run && action_error.is_none() && !token.is_cancelled() {
            if let Intent::OpenCatalogApp { app_id, .. } = &result.intent {
                state.office.lock().unwrap().start(app_id,&token);
            }
        }
    }
    if matches!(result.intent, Intent::OfficeOpen { .. } | Intent::OfficeFind { .. } | Intent::OfficePick { .. } | Intent::OfficeNext | Intent::OpenApp { .. } | Intent::Volume { .. } | Intent::OpenCatalogApp { .. }
        | Intent::OpenUrl { .. } | Intent::ListFiles { .. } | Intent::OpenFolder { .. }) {
        state.engine.lock().unwrap().record_desktop_result(&mut result, action_error);
    }
    emit_journal(app, &result.journal_entry);
    emit_state(app, state);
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
    if let Ok(mut office) = state.office.try_lock() { *office=office::Session::default(); }
    state.voice_epoch.fetch_add(1, Ordering::SeqCst);
    *state.capture.lock().unwrap() = None;
    *state.listening.lock().unwrap() = false;
    *state.audio_level.lock().unwrap() = AudioLevel::default();
    let entry = state.engine.lock().unwrap().trigger_emergency_stop();
    emit_journal(&app, &entry);
    emit_state(&app, &state);
    entry
}

#[tauri::command]
fn reset_emergency_stop(app: AppHandle, state: State<'_, Arc<SharedState>>) -> AppStateSnapshot {
    state.engine.lock().unwrap().reset_emergency_stop();
    if let Ok(mut guard) = state.audio_status_mn.lock() {
        *guard = "Бэлэн байна".to_string();
    }
    let snap = state.snapshot();
    emit_state(&app, &state);
    snap
}


#[derive(Debug, Clone, Serialize)]
struct VoiceTranscriptEvent {
    text: String,
    wake_matched: bool,
    command: Option<String>,
    source: String,
}

fn emit_voice_state(app: &AppHandle, state: &str) {
    let _ = app.emit("rainydive://voice-state", state);
}

fn set_audio_status(app: &AppHandle, state: &SharedState, message: &str) {
    if let Ok(mut guard) = state.audio_status_mn.lock() {
        *guard = message.to_string();
    }
    emit_state(app, state);
}

/// Resolve the installed GGML model file for the offline whisper.cpp engine.
/// Whisper (default) prefers the custom rainy-mn.bin, then ggml-small.bin, then ggml-tiny.bin.
/// The experimental Moonshine choice maps to the fast ggml-tiny.bin when installed.
fn resolve_model_filename(models: &ModelManager, model: &OfflineSpeechModel) -> Option<String> {
    let preferred = match model {
        OfflineSpeechModel::MoonshineMnExperimental => Some(FAST_MODEL_ID),
        OfflineSpeechModel::WhisperMn => None,
    };
    models.resolve_active_model(preferred).map(|m| m.filename)
}

// Each capture owns its sender. Closing the microphone disconnects the worker.
// A rendezvous channel avoids replaying stale commands after long inference.
fn voice_worker(app: &AppHandle, state: &Arc<SharedState>) -> mpsc::SyncSender<Vec<f32>> {
    let epoch = state.voice_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(0);
    let app = app.clone();
    let weak = Arc::downgrade(state);
    std::thread::spawn(move || {
        while let Ok(pcm) = rx.recv() {
            let Some(state) = weak.upgrade() else { break };
            if state.voice_epoch.load(Ordering::SeqCst) != epoch {
                break;
            }
            process_speech_segment(&app, &state, pcm, epoch);
        }
    });
    tx
}

fn finish_voice_turn(app: &AppHandle, state: &SharedState) {
    let listening = *state.listening.lock().unwrap();
    emit_voice_state(app, if listening { "listening" } else { "idle" });
}

/// End-to-end live voice loop for one completed 16 kHz mono speech segment.
fn process_speech_segment(app: &AppHandle, state: &Arc<SharedState>, pcm: Vec<f32>, epoch: usize) {
    if !*state.listening.lock().unwrap() || state.stop.is_stopped() || pcm.len() < 3_200 {
        return;
    }
    if let Err(msg) = state.license.ensure_allowed() {
        set_audio_status(app, state, &msg);
        finish_voice_turn(app, state);
        return;
    }
    emit_voice_state(app, "transcribing");

    let owner_verified = match rainydive_windows::owner::accept(state.personal.root(), &pcm) {
        Ok(None) => false,
        Ok(Some(true)) => true,
        Ok(Some(false)) => {
            finish_voice_turn(app, state);
            return;
        }
        Err(e) => {
            set_audio_status(app, state, &e);
            finish_voice_turn(app, state);
            return;
        }
    };
    if state.voice_epoch.load(Ordering::SeqCst) != epoch || state.stop.is_stopped() {
        return;
    }
    let generation = state.samples.generation();
    let settings = state.personal.load_settings();
    let token = state.stop.token();
    let wav_bytes = encode_wav_16k_mono(&pcm);

    // 1. Optional Cloud Mongolian Whisper API (Groq / OpenAI) when enabled & key is saved
    let mut cloud_raw_text: Option<String> = None;
    if settings.cloud_stt_enabled {
        let provider_id = match settings.cloud_stt_provider {
            CloudSttProvider::OpenAi => "openai",
            _ => "groq",
        };
        let api_key = state
            .secrets
            .get_secret("stt_api_key")
            .ok()
            .flatten()
            .or_else(|| state.secrets.get_secret(provider_id).ok().flatten());
        if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
            match transcribe_wav_cloud(&wav_bytes, provider_id, &key) {
                Ok(text) if !text.trim().is_empty() => {
                    cloud_raw_text = Some(text);
                }
                Ok(_) => {}
                Err(err) => {
                    set_audio_status(
                        app,
                        state,
                        &format!("Cloud STT амжилтгүй, офлайн горим руу шилжлээ: {}", err),
                    );
                }
            }
        }
    }

    let (raw_text, source) = if let Some(text) = cloud_raw_text {
        (text, "cloud".to_string())
    } else {
        let runner = OfflineSpeechRunner::discover(state.models.models_dir().to_path_buf());
        let resolved = resolve_model_filename(&state.models, &settings.offline_speech_model);
        let model_installed = resolved.is_some();
        let filename = resolved.unwrap_or_else(|| "ggml-whisper-small-mn-q5_0.bin".to_string());

        if !runner.sidecar_available() {
            set_audio_status(
                app,
                state,
                "Офлайн яриа танигч (rainydive-speech) суугаагүй байна. Текстээр команд өгөх боломжтой.",
            );
            finish_voice_turn(app, state);
            return;
        }
        if !model_installed {
            set_audio_status(
                app,
                state,
                &format!(
                    "Офлайн монгол загвар ({}) суугаагүй байна. Тохиргооноос 1 товшилтоор татна уу.",
                    filename
                ),
            );
            finish_voice_turn(app, state);
            return;
        }

        let wav_path = std::env::temp_dir().join(format!(
            "rainydive-voice-{}-{}.wav",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        if fs::write(&wav_path, &wav_bytes).is_err() {
            set_audio_status(app, state, "Ярианы түр файлыг бичиж чадсангүй.");
            finish_voice_turn(app, state);
            return;
        }

        let transcript = runner.transcribe_wav(&wav_path, &filename, false, &token);
        let _ = fs::remove_file(&wav_path);

        match transcript {
            Ok(t) => (t.raw_text, "offline".to_string()),
            Err(err) => {
                set_audio_status(app, state, &err.to_string());
                finish_voice_turn(app, state);
                return;
            }
        }
    };

    if token.is_cancelled() {
        finish_voice_turn(app, state);
        return;
    }

    if state.voice_epoch.load(Ordering::SeqCst) != epoch || !*state.listening.lock().unwrap() {
        return;
    }
    let gated = OfflineSpeechRunner::gate_with_name(&raw_text, settings.wake_word_enabled, &settings.wake_word);
    let Some(command) = gated.command_text else {
        finish_voice_turn(app, state);
        return;
    };
    let phrases = state.personal.load_phrases();
    let Some(resolved) = rainydive_core::intent::resolve_desktop(&command, &phrases) else {
        finish_voice_turn(app, state);
        return;
    };
    if !rainydive_core::intent::desktop_command(&resolved, &phrases) {
        finish_voice_turn(app, state);
        return;
    }
    if state.voice_epoch.load(Ordering::SeqCst) != epoch || token.is_cancelled() {
        return;
    }
    let _ = app.emit(
        "rainydive://transcript",
        VoiceTranscriptEvent {
            text: if resolved != command {
                format!("{} → {}", raw_text, resolved)
            } else {
                raw_text
            },
            wake_matched: gated.wake_word_matched,
            command: Some(command.clone()),
            source,
        },
    );
    emit_voice_state(app, "thinking");
    match execute_command(&command, app, state) {
        Ok(result) => {
            set_audio_status(app, state, &result.message_mn);
            if owner_verified && result.executed_offline && result.pending_approval.is_none()
                && result.journal_entry.outcome == "completed" && !result.journal_entry.dry_run
                && !token.is_cancelled() && state.voice_epoch.load(Ordering::SeqCst) == epoch {
                let learned = state.repetitions.lock().unwrap().observe(&command, &resolved, &result.intent);
                if let Some(p) = learned {
                    let existing = state.personal.load_phrases();
                    if existing.len() < 256 && !existing.iter().any(|e| e.trigger == p.trigger) {
                        let _ = state.personal.upsert_phrase(p);
                    }
                }
            }
            if result.executed_offline && result.pending_approval.is_none()
                && result.journal_entry.outcome == "completed" && !result.journal_entry.dry_run
                && !token.is_cancelled() && state.voice_epoch.load(Ordering::SeqCst) == epoch
                && !gated.wake_word_matched {
                state.samples.offer(generation, &command, &result.intent, pcm);
            }
            if settings.tts_enabled && !token.is_cancelled() && result.executed_offline
                && state.voice_epoch.load(Ordering::SeqCst) == epoch {
                emit_voice_state(app, "speaking");
                state.tts.speak(&result.message_mn, &token);
            }
        }
        Err(err) if !err.is_empty() => set_audio_status(app, state, &err),
        Err(_) => {}
    }
    finish_voice_turn(app, state);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoicePrefs {
    pub tts_enabled: bool,
    pub tts_volume: u8,
    pub wake_word_enabled: bool,
    pub tts_voice: String,
}

fn voice_prefs_of(state: &SharedState) -> VoicePrefs {
    let settings = state.personal.load_settings();
    VoicePrefs {
        tts_enabled: settings.tts_enabled,
        tts_volume: settings.tts_volume.min(100),
        wake_word_enabled: settings.wake_word_enabled,
        tts_voice: settings.tts_voice,
    }
}

#[tauri::command]
fn get_voice_prefs(state: State<'_, Arc<SharedState>>) -> VoicePrefs {
    voice_prefs_of(&state)
}

#[tauri::command]
fn set_voice_prefs(
    tts_enabled: bool,
    tts_volume: u8,
    wake_word_enabled: bool,
    tts_voice: Option<String>,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<VoicePrefs, String> {
    let mut settings = state.personal.load_settings();
    settings.tts_enabled = tts_enabled;
    settings.tts_volume = tts_volume.min(100);
    settings.wake_word_enabled = wake_word_enabled;
    if let Some(v) = tts_voice.filter(|s| !s.trim().is_empty()) {
        settings.tts_voice = v;
    }
    state
        .personal
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    state.tts.set_config(TtsConfig {
        enabled: settings.tts_enabled,
        rate: settings.tts_rate,
        volume: settings.tts_volume,
        voice: settings.tts_voice.clone(),
    });
    emit_state(&app, &state);
    Ok(voice_prefs_of(&state))
}

#[tauri::command]
fn get_rainy_voice_status(state: State<'_, Arc<SharedState>>) -> RainyVoiceStatus {
    let settings = state.personal.load_settings();
    get_sonur_status(&settings.tts_voice)
}

#[tauri::command]
async fn download_rainy_voices(state: State<'_, Arc<SharedState>>) -> Result<RainyVoiceStatus, String> {
    let st = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let token = st.stop.token();
        let dest = default_tts_dir();
        let _ = download_sonur_voice_pack(&dest, &token)?;
        let settings = st.personal.load_settings();
        Ok(get_sonur_status(&settings.tts_voice))
    })
    .await
    .map_err(|e| format!("RAINY Хоолой татах процесс алдаа: {e}"))?
}

// ============================================================================
// RAINY Dual-Brain Conversational AI (Cloud AI API + Offline Ollama)
// ============================================================================

fn vault_secret(state: &SharedState, provider: &str) -> Option<String> {
    state
        .secrets
        .get_secret(provider)
        .ok()
        .flatten()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

fn preset_vault_id(preset: CloudAiPreset) -> &'static str {
    match preset {
        CloudAiPreset::OpenAi => "openai",
        CloudAiPreset::Groq => "groq",
        CloudAiPreset::Gemini => "gemini",
        CloudAiPreset::Custom => "openai",
    }
}

fn cloud_target_for_preset(
    preset: CloudAiPreset,
    api_key: String,
    configured: &AiBrainConfig,
) -> CloudChatTarget {
    if preset == configured.cloud_preset {
        CloudChatTarget {
            preset,
            base_url: configured.cloud_base_url.clone(),
            model: configured.cloud_model.clone(),
            api_key,
        }
    } else {
        CloudChatTarget {
            preset,
            base_url: preset.default_base_url().to_string(),
            model: preset.default_model().to_string(),
            api_key,
        }
    }
}

/// Collect Cloud AI keys Auto mode can try. Prefer the dedicated chat key and
/// the selected preset, then any other saved Groq / OpenAI / Gemini vault key.
fn resolve_ai_chat_targets(state: &SharedState, config: &AiBrainConfig) -> Vec<CloudChatTarget> {
    let mut targets = Vec::new();
    if let Some(key) = vault_secret(state, "ai_chat_api_key") {
        targets.push(cloud_target_for_preset(config.cloud_preset, key, config));
        if config.mode != AiBrainMode::Auto {
            return targets;
        }
    } else if let Some(key) = vault_secret(state, preset_vault_id(config.cloud_preset)) {
        targets.push(cloud_target_for_preset(config.cloud_preset, key, config));
        if config.mode != AiBrainMode::Auto {
            return targets;
        }
    }

    if config.mode != AiBrainMode::Auto {
        return targets;
    }

    for preset in [CloudAiPreset::Groq, CloudAiPreset::OpenAi, CloudAiPreset::Gemini] {
        if targets.iter().any(|t| t.preset == preset) {
            continue;
        }
        if let Some(key) = vault_secret(state, preset_vault_id(preset)) {
            if targets.iter().any(|t| t.api_key == key) {
                continue;
            }
            targets.push(cloud_target_for_preset(preset, key, config));
        }
    }
    targets
}

fn cli_requests_hands_free() -> bool {
    std::env::args().any(|arg| arg == "--hands-free" || arg == "--auto-listen")
}

fn should_auto_listen(state: &SharedState) -> bool {
    state.personal.load_settings().ai_brain.auto_listen || cli_requests_hands_free()
}

#[tauri::command]
async fn get_ai_brain_status(state: State<'_, Arc<SharedState>>) -> Result<AiBrainStatus, String> {
    let st = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let settings = st.personal.load_settings();
        let cfg = settings.ai_brain;
        let has_cloud_key = !resolve_ai_chat_targets(&st, &cfg).is_empty();
        let (ollama_online, ollama_models) = match list_ollama_models(&cfg.ollama_url) {
            Ok(mods) => (true, mods),
            Err(_) => (false, Vec::new()),
        };
        Ok(AiBrainStatus {
            mode: cfg.mode,
            cloud_preset: cfg.cloud_preset,
            cloud_base_url: cfg.cloud_base_url,
            cloud_model: cfg.cloud_model,
            has_cloud_key,
            ollama_url: cfg.ollama_url,
            ollama_model: cfg.ollama_model,
            ollama_online,
            ollama_models,
            auto_listen: cfg.auto_listen,
        })
    })
    .await
    .map_err(|e| format!("AI статус шалгах алдаа: {e}"))?
}

#[tauri::command]
async fn probe_ollama_models(ollama_url: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || list_ollama_models(&ollama_url))
        .await
        .map_err(|e| format!("Ollama шалгах алдаа: {e}"))?
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn save_ai_brain_config(
    mode: AiBrainMode,
    cloud_preset: CloudAiPreset,
    cloud_base_url: String,
    cloud_model: String,
    cloud_api_key: Option<String>,
    ollama_url: String,
    ollama_model: String,
    auto_listen: bool,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<AiBrainStatus, String> {
    let st = Arc::clone(&state);
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(key) = cloud_api_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            st.secrets
                .set_secret("ai_chat_api_key", &key)
                .map_err(|e| format!("AI түлхүүр шифрлэн хадгалж чадсангүй: {e}"))?;
        }
        let mut settings = st.personal.load_settings();
        settings.ai_brain = AiBrainConfig {
            mode,
            cloud_preset,
            cloud_base_url: if cloud_base_url.trim().is_empty() {
                cloud_preset.default_base_url().to_string()
            } else {
                cloud_base_url.trim().to_string()
            },
            cloud_model: if cloud_model.trim().is_empty() {
                cloud_preset.default_model().to_string()
            } else {
                cloud_model.trim().to_string()
            },
            ollama_url: if ollama_url.trim().is_empty() {
                "http://127.0.0.1:11434".to_string()
            } else {
                ollama_url.trim().to_string()
            },
            ollama_model: if ollama_model.trim().is_empty() {
                "qwen2.5:7b".to_string()
            } else {
                ollama_model.trim().to_string()
            },
            auto_listen,
        };
        st.personal
            .save_settings(&settings)
            .map_err(|e| e.to_string())?;
        if auto_listen {
            let _ = apply_listening(true, None, &app_clone, &st);
        }
        emit_state(&app_clone, &st);

        let cfg = settings.ai_brain;
        let has_cloud_key = !resolve_ai_chat_targets(&st, &cfg).is_empty();
        let (ollama_online, ollama_models) = match list_ollama_models(&cfg.ollama_url) {
            Ok(mods) => (true, mods),
            Err(_) => (false, Vec::new()),
        };
        Ok(AiBrainStatus {
            mode: cfg.mode,
            cloud_preset: cfg.cloud_preset,
            cloud_base_url: cfg.cloud_base_url,
            cloud_model: cfg.cloud_model,
            has_cloud_key,
            ollama_url: cfg.ollama_url,
            ollama_model: cfg.ollama_model,
            ollama_online,
            ollama_models,
            auto_listen: cfg.auto_listen,
        })
    })
    .await
    .map_err(|e| format!("AI тохиргоо хадгалах алдаа: {e}"))?
}

// ============================================================================
// Telegram Bot Remote Control Worker (DPAPI-encrypted token, owner auto-pair)
// ============================================================================

#[derive(Debug, Clone, Serialize)]
struct TelegramCommandEvent {
    chat_id: i64,
    from: Option<String>,
    command: String,
    reply: String,
}

fn stop_telegram_worker(state: &SharedState) {
    if let Ok(mut slot) = state.telegram_stop.lock() {
        if let Some(flag) = slot.take() {
            flag.store(true, Ordering::SeqCst);
        }
    }
    if let Ok(mut st) = state.telegram_status.lock() {
        st.running = false;
        st.connected = false;
    }
}

fn start_telegram_worker(app: AppHandle, state: Arc<SharedState>) {
    stop_telegram_worker(&state);

    let settings = state.personal.load_settings();
    let token_opt = state
        .secrets
        .get_secret("telegram_bot_token")
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    {
        if let Ok(mut st) = state.telegram_status.lock() {
            st.enabled = settings.telegram_enabled;
            st.has_token = token_opt.is_some();
            st.paired_chat_id = settings.telegram_allowed_chat_id;
            st.last_error = None;
        }
    }

    if !settings.telegram_enabled {
        return;
    }
    let Some(bot_token) = token_opt else {
        return;
    };

    let stop_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = state.telegram_stop.lock() {
        *slot = Some(Arc::clone(&stop_flag));
    }
    if let Ok(mut st) = state.telegram_status.lock() {
        st.running = true;
    }

    let _ = std::thread::Builder::new()
        .name("rainydive-telegram".into())
        .spawn(move || {
            let mut offset: i64 = 0;
            let mut backoff_secs: u64 = 2;

            // Verify token first
            match verify_bot_token(&bot_token) {
                Ok(info) => {
                    if let Ok(mut st) = state.telegram_status.lock() {
                        st.connected = true;
                        st.bot_username = Some(info.username);
                        st.last_error = None;
                    }
                    let _ = app.emit("rainydive://telegram-status", state.telegram_status.lock().unwrap().clone());
                }
                Err(err) => {
                    if let Ok(mut st) = state.telegram_status.lock() {
                        st.connected = false;
                        st.running = false;
                        st.last_error = Some(err);
                    }
                    let _ = app.emit("rainydive://telegram-status", state.telegram_status.lock().unwrap().clone());
                    return;
                }
            }

            while !stop_flag.load(Ordering::SeqCst) {
                match get_updates(&bot_token, offset, 25) {
                    Ok(updates) => {
                        backoff_secs = 2;
                        if let Ok(mut st) = state.telegram_status.lock() {
                            st.connected = true;
                            st.last_error = None;
                        }
                        for upd in updates {
                            offset = upd.update_id + 1;
                            if stop_flag.load(Ordering::SeqCst) {
                                break;
                            }
                            let mut cur_settings = state.personal.load_settings();
                            match authorize_or_pair(cur_settings.telegram_allowed_chat_id, upd.chat_id) {
                                AuthDecision::Rejected => {
                                    let _ = send_message(
                                        &bot_token,
                                        upd.chat_id,
                                        "Зөвшөөрөлгүй хэрэглэгч. Энэ Rainydive бот өөр эзэмшигчтэй холбогдсон байна.",
                                    );
                                    continue;
                                }
                                AuthDecision::Paired(cid) => {
                                    cur_settings.telegram_allowed_chat_id = Some(cid);
                                    let _ = state.personal.save_settings(&cur_settings);
                                    if let Ok(mut st) = state.telegram_status.lock() {
                                        st.paired_chat_id = Some(cid);
                                    }
                                    let _ = send_message(
                                        &bot_token,
                                        cid,
                                        &format!(
                                            "Таны утас (Chat ID: {}) RAINYDIVE-тэй амжилттай холбогдлоо!

{}",
                                            cid,
                                            telegram_help_text()
                                        ),
                                    );
                                    if upd.text.as_deref().map(|t| t.starts_with("/start")).unwrap_or(false) {
                                        continue;
                                    }
                                }
                                AuthDecision::Authorized => {}
                            }

                            if upd.is_voice && upd.text.is_none() {
                                let _ = send_message(
                                    &bot_token,
                                    upd.chat_id,
                                    "Дуут мессеж хүлээн авлаа. Одоогоор командыг бичгээр илгээнэ үү (жишээ: «Тооны машин нээгээд 25+75 бод»).",
                                );
                                continue;
                            }

                            let Some(text) = upd.text else {
                                continue;
                            };

                            let reply = if text.starts_with("/start") || text.starts_with("/help") {
                                telegram_help_text().to_string()
                            } else if text.starts_with("/status") {
                                let snap = state.snapshot();
                                format!(
                                    "RAINYDIVE v2.4.0 төлөв:
• Горим: {:?}
• Төлөв: {:?}
• Яаралтай зогсоолт: {}
• Алхам: {}/{}",
                                    snap.mode,
                                    snap.agent_state,
                                    if snap.emergency_stopped { "Тийм" } else { "Үгүй" },
                                    snap.steps_used,
                                    snap.step_budget
                                )
                            } else {
                                match execute_command(&text, &app, &state) {
                                    Ok(res) => {
                                        if cur_settings.tts_enabled {
                                            let tok = state.stop.token();
                                            state.tts.speak(&res.message_mn, &tok);
                                        }
                                        format!("Гүйцэтгэлээ:
{}", res.message_mn)
                                    }
                                    Err(err) => format!("Алдаа гарлаа: {}", err),
                                }
                            };

                            let _ = send_message(&bot_token, upd.chat_id, &reply);
                            if let Ok(mut st) = state.telegram_status.lock() {
                                st.messages_handled += 1;
                            }
                            let _ = app.emit(
                                "rainydive://telegram-command",
                                TelegramCommandEvent {
                                    chat_id: upd.chat_id,
                                    from: upd.from_username,
                                    command: text,
                                    reply,
                                },
                            );
                        }
                    }
                    Err(err) => {
                        if let Ok(mut st) = state.telegram_status.lock() {
                            st.connected = false;
                            st.last_error = Some(err);
                        }
                        for _ in 0..(backoff_secs * 5) {
                            if stop_flag.load(Ordering::SeqCst) {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(200));
                        }
                        backoff_secs = (backoff_secs * 2).min(30);
                    }
                }
            }
            if let Ok(mut st) = state.telegram_status.lock() {
                st.running = false;
                st.connected = false;
            }
        });
}

#[tauri::command]
fn get_telegram_status(state: State<'_, Arc<SharedState>>) -> TelegramStatus {
    let settings = state.personal.load_settings();
    let has_token = state
        .secrets
        .get_secret("telegram_bot_token")
        .ok()
        .flatten()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let mut st = state.telegram_status.lock().unwrap().clone();
    st.enabled = settings.telegram_enabled;
    st.has_token = has_token;
    st.paired_chat_id = settings.telegram_allowed_chat_id;
    st
}

#[tauri::command]
async fn save_telegram_config(
    enabled: bool,
    token: Option<String>,
    allowed_chat_id: Option<i64>,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<TelegramStatus, String> {
    let st = Arc::clone(&state);
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = st.personal.load_settings();
        if let Some(new_tok) = token.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            let info = verify_bot_token(&new_tok)?;
            st.secrets
                .set_secret("telegram_bot_token", &new_tok)
                .map_err(|e| format!("Токен шифрлэн хадгалж чадсангүй: {e}"))?;
            if let Ok(mut guard) = st.telegram_status.lock() {
                guard.bot_username = Some(info.username);
                guard.last_error = None;
            }
        }
        settings.telegram_enabled = enabled;
        settings.telegram_allowed_chat_id = allowed_chat_id;
        st.personal
            .save_settings(&settings)
            .map_err(|e| e.to_string())?;

        if enabled {
            start_telegram_worker(app_clone.clone(), Arc::clone(&st));
        } else {
            stop_telegram_worker(&st);
        }
        emit_state(&app_clone, &st);

        let has_token = st
            .secrets
            .get_secret("telegram_bot_token")
            .ok()
            .flatten()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let mut out = st.telegram_status.lock().unwrap().clone();
        out.enabled = settings.telegram_enabled;
        out.has_token = has_token;
        out.paired_chat_id = settings.telegram_allowed_chat_id;
        Ok(out)
    })
    .await
    .map_err(|e| format!("Telegram тохиргоо хадгалах алдаа: {e}"))?
}

#[tauri::command]
async fn test_telegram_message(state: State<'_, Arc<SharedState>>) -> Result<String, String> {
    let st = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let settings = st.personal.load_settings();
        let token = st
            .secrets
            .get_secret("telegram_bot_token")
            .map_err(|e| e.to_string())?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Telegram Bot токен хадгалагдаагүй байна.".to_string())?;
        let chat_id = settings
            .telegram_allowed_chat_id
            .ok_or_else(|| "Chat ID холбогдоогүй байна. Эхлээд бот руугаа /start илгээнэ үү.".to_string())?;
        send_message(
            &token,
            chat_id,
            "RAINYDIVE v2.2.0: Telegram алсын удирдлага амжилттай холбогдлоо!",
        )?;
        Ok(format!("Туршилтын мессеж Chat ID {} руу илгээлээ.", chat_id))
    })
    .await
    .map_err(|e| format!("Telegram тест алдаа: {e}"))?
}

#[tauri::command]
fn clear_telegram_token(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<TelegramStatus, String> {
    stop_telegram_worker(&state);
    let _ = state.secrets.set_secret("telegram_bot_token", "");
    let mut settings = state.personal.load_settings();
    settings.telegram_enabled = false;
    settings.telegram_allowed_chat_id = None;
    state
        .personal
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.telegram_status.lock() {
        *guard = TelegramStatus::default();
    }
    emit_state(&app, &state);
    Ok(TelegramStatus::default())
}

#[tauri::command]
fn speak_test(state: State<'_, Arc<SharedState>>) -> Result<bool, String> {
    if state.stop.is_stopped() {
        return Err("Яаралтай зогсоолт идэвхтэй байна.".to_string());
    }
    Ok(state
        .tts
        .speak_preview("Сайн байна уу, би Рэйни байна.", &state.stop.token()))
}

fn apply_listening(
    enabled: bool,
    device_name: Option<String>,
    app: &AppHandle,
    state: &Arc<SharedState>,
) -> AppStateSnapshot {
    if state.stop.is_stopped() && enabled {
        state.engine.lock().unwrap().reset_emergency_stop();
    }
    if let Some(ref dev) = device_name {
        *state.selected_audio_device.lock().unwrap() = Some(dev.clone());
    }

    if enabled {
        if state.calibrating.load(Ordering::SeqCst) {
            return state.snapshot();
        }
        if *state.listening.lock().unwrap() && state.capture.lock().unwrap().is_some() {
            let snap = state.snapshot();
            emit_state(app, state);
            return snap;
        }
        if let Err(msg) = state.license.ensure_allowed() {
            *state.audio_status_mn.lock().unwrap() = msg;
            *state.listening.lock().unwrap() = false;
            emit_state(app, state);
            return state.snapshot();
        }
        let preferred = state.selected_audio_device.lock().unwrap().clone();
        let app_for_lvl = app.clone();
        let state_for_lvl = Arc::clone(state);
        let voice_tx = voice_worker(app, state);
        let mut vad = VadConfig::default();
        let profile = state.personal.load_voice_profile().unwrap_or_default();
        if profile.calibrated {
            if let Some(value) = profile.mic_threshold() {
                vad.speech_threshold_rms = value;
            }
        }

        match AudioCaptureHandle::start(
            preferred.as_deref(),
            vad,
            move |level| {
                if let Ok(mut guard) = state_for_lvl.audio_level.lock() {
                    *guard = level.clone();
                }
                let _ = app_for_lvl.emit("rainydive://audio-level", level);
            },
            move |pcm_16k| {
                // Hand the completed VAD segment to the voice worker; never block the audio thread.
                let _ = voice_tx.try_send(pcm_16k);
            },
        ) {
            Ok(handle) => {
                *state.audio_status_mn.lock().unwrap() =
                    format!("Идэвхтэй: {}", handle.device_name);
                *state.capture.lock().unwrap() = Some(handle);
                *state.listening.lock().unwrap() = true;
                emit_voice_state(app, "listening");
            }
            Err(err) => {
                *state.audio_status_mn.lock().unwrap() = err.to_string();
                state.voice_epoch.fetch_add(1, Ordering::SeqCst);
                *state.capture.lock().unwrap() = None;
                *state.listening.lock().unwrap() = false;
            }
        }
    } else {
        state.voice_epoch.fetch_add(1, Ordering::SeqCst);
        *state.capture.lock().unwrap() = None;
        *state.listening.lock().unwrap() = false;
        *state.audio_level.lock().unwrap() = AudioLevel::default();
        *state.audio_status_mn.lock().unwrap() = "Түр зогссон".to_string();
        emit_voice_state(app, "idle");
        let _ = app.emit("rainydive://audio-level", AudioLevel::default());
    }

    let snap = state.snapshot();
    emit_state(app, state);
    snap
}

#[tauri::command]
fn toggle_listening(
    enabled: bool,
    device_name: Option<String>,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> AppStateSnapshot {
    apply_listening(enabled, device_name, &app, &state)
}

#[tauri::command]
fn list_audio_devices() -> Vec<AudioDeviceInfo> {
    list_input_devices()
}

#[tauri::command]
fn get_models(state: State<'_, Arc<SharedState>>) -> Vec<ModelInfo> {
    state.models.list_models()
}

#[tauri::command]
fn download_model(
    model_id: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<ModelInfo, String> {
    let model = state
        .models
        .list_models()
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Загвар олдсонгүй: {}", model_id))?;

    let token = state.stop.token();
    let app_clone = app.clone();
    state
        .models
        .install_model_from_url(
            &model.id,
            &model.filename,
            &model.download_url,
            &model.expected_sha256,
            &token,
            move |progress| {
                let _ = app_clone.emit("rainydive://model-progress", progress);
            },
        )
        .map_err(|e| e.to_string())?;

    state
        .models
        .list_models()
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| "Загвар суусан ч мэдээлэл олдсонгүй".to_string())
}

#[derive(Debug, Clone, Serialize)]
struct SpeechEngineTest {
    status: SpeechEngineStatus,
    probe_ok: bool,
    message_mn: String,
}

#[tauri::command]
fn get_speech_engine_status(state: State<'_, Arc<SharedState>>) -> SpeechEngineStatus {
    detect_engine_status(&state.models, None)
}

#[tauri::command]
fn test_speech_engine(state: State<'_, Arc<SharedState>>) -> SpeechEngineTest {
    let status = detect_engine_status(&state.models, None);
    if status.binary_path.is_none() {
        return SpeechEngineTest {
            message_mn: status.hint_mn.clone(),
            status,
            probe_ok: false,
        };
    }
    let runner = OfflineSpeechRunner::discover(state.models.models_dir().to_path_buf());
    let token = state.stop.token();
    match runner.probe(&token) {
        Ok(_) => SpeechEngineTest {
            message_mn: if status.model_ready {
                status.hint_mn.clone()
            } else {
                "Whisper хөдөлгүүр ажиллаж байна · Монгол загвар татагдаагүй байна".to_string()
            },
            status,
            probe_ok: true,
        },
        Err(err) => SpeechEngineTest {
            message_mn: format!("Whisper хөдөлгүүр ажиллуулж чадсангүй: {}", err),
            status,
            probe_ok: false,
        },
    }
}

#[tauri::command]
fn get_autostart() -> Result<bool, String> {
    is_autostart_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    set_autostart_enabled(enabled).map_err(|e| e.to_string())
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserFolders {
    pub documents: String,
    pub desktop: String,
    pub downloads: String,
}

fn resolve_user_home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

fn resolve_user_folders() -> UserFolders {
    let home = resolve_user_home();
    let pick = |sub: &str| {
        let candidate = home.join(sub);
        if candidate.is_dir() {
            candidate
        } else {
            home.clone()
        }
    };
    UserFolders {
        documents: pick("Documents").display().to_string(),
        desktop: pick("Desktop").display().to_string(),
        downloads: pick("Downloads").display().to_string(),
    }
}

#[tauri::command]
fn get_user_folders() -> UserFolders {
    resolve_user_folders()
}

#[tauri::command]
fn save_voice_profile(
    owner_name: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<VoiceProfile, String> {
    let mut profile = state.personal.load_voice_profile().unwrap_or_default();
    let trimmed = owner_name.trim();
    if !trimmed.is_empty() {
        profile.owner_name = trimmed.to_string();
    }
    state
        .personal
        .save_voice_profile(&profile)
        .map_err(|e| e.to_string())?;
    emit_state(&app, &state);
    Ok(profile)
}

#[tauri::command]
async fn owner_voice(action: String, state: State<'_, Arc<SharedState>>) -> Result<(bool, usize), String> {
    let st = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        use rainydive_windows::owner;
        let root = st.personal.root();
        if action == "info" { return owner::status(root); }
        if st.calibrating.swap(true, Ordering::SeqCst) {
            return Err("Өмнөх үйлдэл дуусаагүй байна.".into());
        }
        let change = || -> Result<(), String> {
            if *st.listening.lock().unwrap() {
                return Err("Эхлээд микрофон сонсох горимыг түр унтраана уу.".into());
            }
            if action == "erase" {
                owner::erase(root)?;
                *st.repetitions.lock().unwrap() = Default::default();
                let mut phrases = st.personal.load_phrases();
                phrases.retain(|p| !p.id.starts_with("heard-local-"));
                return st.personal.save_phrases(&phrases).map_err(|e| e.to_string());
            }
            if st.stop.is_stopped() { return Err("Яаралтай зогсолт идэвхтэй.".into()); }
            if action == "download" { return owner::download(root, &st.stop.token()); }
            if action != "enroll" { return Err("Үйлдэл олдсонгүй.".into()); }
            let epoch = st.voice_epoch.load(Ordering::SeqCst);
            let device = st.selected_audio_device.lock().unwrap().clone();
            let (tx, rx) = mpsc::sync_channel(1);
            let vad = VadConfig { speech_threshold_rms: 0.008, silence_hangover_ms: 650 };
            let mic = AudioCaptureHandle::start(device.as_deref(), vad, |_| {},
                move |pcm| { let _ = tx.try_send(pcm); }).map_err(|e| e.to_string())?;
            for _ in 0..160 {
                if st.stop.is_stopped() || st.voice_epoch.load(Ordering::SeqCst) != epoch {
                    return Err("Дээж авахыг цуцаллаа.".into());
                }
                if let Ok(pcm) = rx.recv_timeout(std::time::Duration::from_millis(50)) {
                    drop(mic);
                    return owner::enroll(root, &pcm);
                }
            }
            Err("Яриа сонсогдсонгүй. Өгүүлбэрээ хэлсний дараа түр завсарлана уу.".into())
        };
        let result = change();
        st.calibrating.store(false, Ordering::SeqCst);
        result?;
        owner::status(root)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn enroll_voice_sample(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<VoiceProfile, String> {
    let state = Arc::clone(state.inner());
    if state.calibrating.swap(true, Ordering::SeqCst) {
        return Err("Дээж авч байна.".into());
    }
    let worker = Arc::clone(&state);
    let result = tauri::async_runtime::spawn_blocking(move || {
        if *worker.listening.lock().unwrap() || worker.stop.is_stopped() {
            return Err("Сонсох горимыг унтрааж, яаралтай зогсолтыг цуцална уу.".to_string());
        }
        let epoch = worker.voice_epoch.load(Ordering::SeqCst);
        let device = worker.selected_audio_device.lock().unwrap().clone();
        let (send, receive) = mpsc::sync_channel(80);
        let capture = AudioCaptureHandle::start(
            device.as_deref(), VadConfig::default(),
            move |level| { let _ = send.try_send(level.rms); },
            |_| {},
        ).map_err(|e| e.to_string())?;
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if worker.stop.is_stopped() || worker.voice_epoch.load(Ordering::SeqCst) != epoch {
                return Err("Дээж авахыг зогсоолоо.".to_string());
            }
        }
        drop(capture);
        rainydive_windows::audio::calibration_threshold(receive.try_iter().collect())
    }).await;
    state.calibrating.store(false, Ordering::SeqCst);
    let threshold = result.map_err(|e| e.to_string())??;
    let mut profile = state.personal.load_voice_profile().map_err(|e| e.to_string())?;
    profile.add_mic_threshold(threshold);
    state
        .personal
        .save_voice_profile(&profile)
        .map_err(|e| e.to_string())?;
    emit_state(&app, &state);
    Ok(profile)
}

#[tauri::command]
fn reset_voice_profile(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<VoiceProfile, String> {
    let prev = state.personal.load_voice_profile().unwrap_or_default();
    let profile = VoiceProfile {
        owner_name: prev.owner_name,
        samples_count: 0,
        calibrated: false,
        embedding_fingerprint: String::new(),
    };
    state
        .personal
        .save_voice_profile(&profile)
        .map_err(|e| e.to_string())?;
    emit_state(&app, &state);
    Ok(profile)
}

#[tauri::command]
fn list_files(folder: Option<String>, category: FileCategory) -> Result<Vec<FileItem>, String> {
    let dir = folder
        .filter(|f| !f.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(resolve_user_folders().documents));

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
    settings: serde_json::Value,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<AppSettings, String> {
    let settings = state
        .personal
        .merge_settings_payload(settings)
        .map_err(|e| e.to_string())?;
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
    let minimum = if mode == "pill" { 60.0 } else { 360.0 };
    window.set_min_size(Some(LogicalSize::new(320.0, minimum))).map_err(|e| e.to_string())?;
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

// ---------------------------------------------------------------------------
// Milestone 3: screen inspection + multi-step smart agent
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenInspection {
    pub screen: rainydive_windows::vision::ScreenSnapshot,
    pub ui: rainydive_windows::uia::UiTreeSnapshot,
    pub element_count: usize,
    pub interactive_count: usize,
    pub privacy_status_mn: String,
}

fn build_observation(insp: &ScreenInspection) -> ObservationContext {
    ObservationContext {
        active_window: insp.screen.active_window_title.clone(),
        screen_redacted: insp.screen.redacted,
        redaction_reason: insp.screen.redaction_reason.clone(),
        ui_elements: insp
            .ui
            .elements
            .iter()
            .map(|e| ObservedElement {
                id: e.id.clone(),
                name: e.name.clone(),
                control_type: e.control_type.clone(),
                interactive: e.interactive,
                enabled: e.enabled,
            })
            .collect(),
    }
}

fn inspect_now(allow_sensitive: bool) -> ScreenInspection {
    let screen = rainydive_windows::vision::capture_screen(allow_sensitive);
    let ui = rainydive_windows::uia::inspect_ui_tree();
    let interactive_count = ui.interactive_count();
    let privacy_status_mn = if screen.redacted {
        "Нууцлал хамгаалагдсан".to_string()
    } else {
        "Хэвийн".to_string()
    };
    ScreenInspection {
        element_count: ui.elements.len(),
        interactive_count,
        privacy_status_mn,
        screen,
        ui,
    }
}

#[tauri::command]
fn inspect_screen(
    allow_sensitive: Option<bool>,
    state: State<'_, Arc<SharedState>>,
) -> Result<ScreenInspection, String> {
    if state.stop.is_stopped() {
        return Err("Яаралтай зогсоолт идэвхтэй байна.".into());
    }
    Ok(inspect_now(allow_sensitive.unwrap_or(false)))
}

/// Snap the foreground window unless Dry-Run is active (then only describe it).
/// Step count from an optional numeric payload (defaults to 5, clamped later to 1..=25).
fn payload_steps(payload: Option<&str>) -> u8 {
    payload
        .and_then(|p| {
            p.split(|c: char| !c.is_ascii_digit())
                .find(|t| !t.is_empty())
                .and_then(|t| t.parse::<u32>().ok())
        })
        .map(|n| n.min(25) as u8)
        .unwrap_or(rainydive_windows::control::VOLUME_DEFAULT_STEPS)
}

fn snap_with_dry_run(side: SnapSide, dry_run: bool, token: &CancelToken) -> Result<String, String> {
    if token.is_cancelled() {
        return Err("Яаралтай зогсоолт идэвхжсэн тул цонхны үйлдлийг цуцаллаа".into());
    }
    if dry_run {
        let what = match side {
            SnapSide::Left => "зүүн тал руу наах",
            SnapSide::Right => "баруун тал руу наах",
            SnapSide::Maximize => "томруулах",
            SnapSide::Minimize => "жижигрүүлэх",
            SnapSide::Restore => "сэргээх",
        };
        return Ok(format!("[Dry-Run] Идэвхтэй цонхыг {} байсан", what));
    }
    snap_foreground_window(side, token)
}

/// Adjust system volume unless Dry-Run is active (then only describe it).
fn volume_with_dry_run(
    action: VolumeAction,
    dry_run: bool,
    token: &CancelToken,
) -> Result<String, String> {
    if token.is_cancelled() {
        return Err("Яаралтай зогсоолт идэвхжсэн тул дууны үйлдлийг цуцаллаа".into());
    }
    if dry_run {
        let what = match action.clamped() {
            VolumeAction::Up(n) => format!("{} шат чангалах", n),
            VolumeAction::Down(n) => format!("{} шат суллах", n),
            VolumeAction::MuteToggle => "хаах/нээх төлөвийг солих".to_string(),
        };
        return Ok(format!("[Dry-Run] Системийн дууг {} байсан", what));
    }
    adjust_system_volume(action, token)
}

fn app_target_from_key(key: &str) -> Option<AppTarget> {
    match key {
        "calculator" => Some(AppTarget::Calculator),
        "notepad" => Some(AppTarget::Notepad),
        "paint" => Some(AppTarget::Paint),
        "explorer" => Some(AppTarget::Explorer),
        "task_manager" => Some(AppTarget::TaskManager),
        "browser" => Some(AppTarget::Browser),
        _ => None,
    }
}

/// Perform OS side effects for steps the pipeline marked as executed.
/// High-risk steps (delete / send / power) are never automated here: after
/// explicit approval they are recorded only, so nothing destructive happens
/// without a dedicated, separately reviewed implementation.
fn perform_executed_steps(
    state: &SharedState,
    result: &GoalRunResult,
    already_emitted: usize,
) {
    if result.dry_run {
        return;
    }
    let token = state.stop.token();
    let mut last_opened: Option<AppTarget> = None;

    for ev in result.events.iter().skip(already_emitted) {
        if ev.phase != StepPhase::Act || ev.status != "executed" || token.is_cancelled() {
            continue;
        }
        match ev.action_kind.as_str() {
            "open_app" => {
                if let Some(target) = ev.target.as_deref().and_then(app_target_from_key) {
                    if launch_app(&target, false, &token).is_ok() {
                        last_opened = Some(target);
                    }
                }
            }
            "type_text" => {
                if let Some(text) = ev.payload.as_deref() {
                    if matches!(last_opened, Some(AppTarget::Notepad)) {
                        let _ = wait_for_window_focus(
                            &["notepad", "тэмдэглэл", "untitled"],
                            2500,
                            &token,
                        );
                    } else if last_opened.is_some() {
                        std::thread::sleep(std::time::Duration::from_millis(350));
                    }
                    let _ = dictate_unicode(text, false, false, &token);
                    last_opened = None;
                }
            }
            "snap_window" => {
                let side = ev
                    .target
                    .as_deref()
                    .map(SnapSide::from_label)
                    .unwrap_or(SnapSide::Left);
                let _ = snap_foreground_window(side, &token);
            }
            "window_maximize" => {
                let _ = snap_foreground_window(SnapSide::Maximize, &token);
            }
            "window_minimize" => {
                let _ = snap_foreground_window(SnapSide::Minimize, &token);
            }
            "volume_up" => {
                let steps = payload_steps(ev.payload.as_deref());
                let _ = adjust_system_volume(VolumeAction::Up(steps), &token);
            }
            "volume_down" => {
                let steps = payload_steps(ev.payload.as_deref());
                let _ = adjust_system_volume(VolumeAction::Down(steps), &token);
            }
            "volume_mute" => {
                let _ = adjust_system_volume(VolumeAction::MuteToggle, &token);
            }
            "calculate" => {
                if let Some(expr) = ev.payload.as_deref() {
                    let _ = wait_for_window_focus(
                        &["calculator", "тооны машин", "calc"],
                        2500,
                        &token,
                    );
                    let _ = send_calculator_expression(expr, false, &token);
                    last_opened = None;
                }
            }
            _ => {}
        }
    }
}

fn emit_goal_events(app: &AppHandle, result: &GoalRunResult, already_emitted: usize) {
    for ev in result.events.iter().skip(already_emitted) {
        let _ = app.emit("rainydive://agent-event", ev);
    }
}

#[tauri::command]
async fn run_agent_goal(
    goal: String,
    dry_run: Option<bool>,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<GoalRunResult, String> {
    state.license.ensure_allowed()?;
    let goal = goal.trim().to_string();
    if goal.is_empty() {
        return Err("Зорилгоо бичнэ үү.".into());
    }
    let insp = inspect_now(false);
    let obs = build_observation(&insp);
    let result = {
        let mut engine = state.engine.lock().unwrap();
        engine.run_agent_goal(&goal, &obs, dry_run)
    };
    let st_bg = Arc::clone(&state);
    let res_bg = result.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        perform_executed_steps(&st_bg, &res_bg, 0);
    })
    .await;
    emit_goal_events(&app, &result, 0);
    emit_state(&app, &state);
    Ok(result)
}

#[tauri::command]
async fn approve_agent_step(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<GoalRunResult, String> {
    let (before, result) = {
        let mut engine = state.engine.lock().unwrap();
        let before = engine.goal_state().events.len();
        let result = engine.approve_pending_goal()?;
        (before, result)
    };
    let st_bg = Arc::clone(&state);
    let res_bg = result.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        perform_executed_steps(&st_bg, &res_bg, before);
    })
    .await;
    emit_goal_events(&app, &result, before);
    emit_state(&app, &state);
    Ok(result)
}

#[tauri::command]
fn reject_agent_step(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<GoalRunResult, String> {
    let (before, result) = {
        let mut engine = state.engine.lock().unwrap();
        let before = engine.goal_state().events.len();
        let result = engine.reject_pending_goal()?;
        (before, result)
    };
    emit_goal_events(&app, &result, before);
    emit_state(&app, &state);
    Ok(result)
}

#[tauri::command]
fn get_agent_state(state: State<'_, Arc<SharedState>>) -> GoalTaskState {
    state.engine.lock().unwrap().goal_state()
}



#[tauri::command]
fn get_license_status(state: State<'_, Arc<SharedState>>) -> LicenseStatusDto {
    state.license.current_status()
}

#[tauri::command]
async fn activate_license_key(
    key: String,
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<LicenseStatusDto, String> {
    let st = Arc::clone(&state);
    let dto = tauri::async_runtime::spawn_blocking(move || st.license.activate_key(&key))
        .await
        .map_err(|e| format!("Лиценз идэвхжүүлэх алдаа: {e}"))??;
    let _ = app.emit("rainydive://license-status", &dto);
    Ok(dto)
}

#[tauri::command]
async fn refresh_license(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<LicenseStatusDto, String> {
    let st = Arc::clone(&state);
    let dto = tauri::async_runtime::spawn_blocking(move || st.license.sync_with_server())
        .await
        .map_err(|e| format!("Лиценз шалгах алдаа: {e}"))?;
    let _ = app.emit("rainydive://license-status", &dto);
    Ok(dto)
}

#[tauri::command]
async fn deactivate_license(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<LicenseStatusDto, String> {
    let st = Arc::clone(&state);
    let dto = tauri::async_runtime::spawn_blocking(move || st.license.deactivate_local())
        .await
        .map_err(|e| format!("Лиценз салгах алдаа: {e}"))??;
    let _ = app.emit("rainydive://license-status", &dto);
    Ok(dto)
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
            // 1. Build System Tray with Mongolian menu
            let menu = MenuBuilder::new(app)
                .text("tray_card", "Нээх (Минимал карт)")
                .text("tray_pill", "Жижигрүүлэх (Рэйни капсул)")
                .text("tray_settings", "Тохиргоо")
                .separator()
                .text("tray_stop", "Яаралтай зогсоох (Ctrl+Alt+Pause)")
                .separator()
                .text("tray_quit", "Гарах")
                .build()?;

            let st_menu = Arc::clone(&shared_for_setup);
            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("RAINYDIVE — Монгол дуут туслах")
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "tray_card" => focus_window_in_mode(app, "card"),
                    "tray_pill" => focus_window_in_mode(app, "pill"),
                    "tray_settings" => focus_window_in_mode(app, "settings"),
                    "tray_stop" => {
                        st_menu.voice_epoch.fetch_add(1, Ordering::SeqCst);
                        *st_menu.capture.lock().unwrap() = None;
                        *st_menu.listening.lock().unwrap() = false;
                        let entry = st_menu.engine.lock().unwrap().trigger_emergency_stop();
                        let _ = app.emit("rainydive://journal", entry);
                        let _ = app.emit("rainydive://state", st_menu.snapshot());
                    }
                    "tray_quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        focus_window_in_mode(tray.app_handle(), "card");
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            // 2. Start global hotkeys: Ctrl+Alt+Pause (Emergency Stop) + Alt+Space (Summon)
            let handle_stop = app.handle().clone();
            let handle_summon = app.handle().clone();
            let st_stop = Arc::clone(&shared_for_setup);
            let listener = HotkeyListener::start(
                st_stop.stop.clone(),
                Arc::new(move || {
                    st_stop.voice_epoch.fetch_add(1, Ordering::SeqCst);
                    *st_stop.capture.lock().unwrap() = None;
                    *st_stop.listening.lock().unwrap() = false;
                    let entry = st_stop.engine.lock().unwrap().trigger_emergency_stop();
                    let _ = handle_stop.emit("rainydive://journal", entry);
                    let _ = handle_stop.emit("rainydive://state", st_stop.snapshot());
                }),
                Arc::new(move || {
                    focus_window_in_mode(&handle_summon, "card");
                }),
            );
            *shared_for_setup._hotkey.lock().unwrap() = Some(listener);

            // 3. Auto-start Telegram Bot remote control worker if enabled
            start_telegram_worker(app.handle().clone(), Arc::clone(&shared_for_setup));

            // 4. Hands-free / Auto listen: start the microphone when configured
            // or when the installer launched the app with --hands-free.
            if should_auto_listen(&shared_for_setup) {
                let listen_app = app.handle().clone();
                let listen_state = Arc::clone(&shared_for_setup);
                let _ = std::thread::Builder::new()
                    .name("rainydive-auto-listen".into())
                    .spawn(move || {
                        let _ = apply_listening(true, None, &listen_app, &listen_state);
                    });
            }

            // 5. Sync 3-day trial / license status with Cloudflare Worker in background
            let lic_app = app.handle().clone();
            let lic_state = Arc::clone(&shared_for_setup);
            let _ = std::thread::Builder::new()
                .name("rainydive-license-sync".into())
                .spawn(move || {
                    let dto = lic_state.license.sync_with_server();
                    let _ = lic_app.emit("rainydive://license-status", &dto);
                });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sample_bank,
            owner_voice,
            get_app_state,
            get_apps_catalog,
            open_catalog_app,
            run_command,
            approve_action,
            cancel_action,
            trigger_emergency_stop,
            reset_emergency_stop,
            toggle_listening,
            list_audio_devices,
            get_models,
            download_model,
            get_autostart,
            set_autostart,
            set_mode,
            set_dry_run,
            get_user_folders,
            save_voice_profile,
            enroll_voice_sample,
            reset_voice_profile,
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
            inspect_screen,
            run_agent_goal,
            approve_agent_step,
            reject_agent_step,
            get_agent_state,
            get_voice_prefs,
            set_voice_prefs,
            speak_test,
            get_speech_engine_status,
            test_speech_engine,
            get_rainy_voice_status,
            download_rainy_voices,
            get_ai_brain_status,
            probe_ollama_models,
            save_ai_brain_config,
            get_telegram_status,
            save_telegram_config,
            test_telegram_message,
            clear_telegram_token,
            get_license_status,
            activate_license_key,
            refresh_license,
            deactivate_license,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rainydive v2");
}
