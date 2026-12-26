// Small, deterministic vocabulary shared by the command router and opt-in corpus.
use crate::{AppTarget, Intent, VolumeCommand};

#[derive(Clone, Copy)]
pub struct Task {
    pub id: &'static str,
    pub forms: &'static [&'static str],
}

pub const TASKS: &[Task] = &[
    Task { id: "calculator", forms: &["тооны машин нээ", "тооны машинаа нээ", "тооны машин нээгээд өг", "тооны машин гаргаад ир", "калькулятор асаач", "тооны машинаа нээгээдэх"] },
    Task { id: "notepad", forms: &["тэмдэглэл нээ", "тэмдэглэлээ нээ", "тэмдэглэлийн дэвтэр нээ", "нотпад нээ"] },
    Task { id: "paint", forms: &["зургийн самбар нээ", "пэйнт нээ", "paint нээ"] },
    Task { id: "explorer", forms: &["файл хөтөч нээ", "файлын хөтөч нээ", "файлын цонх нээ", "explorer нээ"] },
    Task { id: "manager", forms: &["таск менежер нээ", "ажлын менежер нээ", "даалгаврын менежер нээ"] },
    Task { id: "louder", forms: &["дуу чангал", "дуугаа чангал", "дууг чангал", "дуу нэм", "дууг нь жаахан нэмчих"] },
    Task { id: "quieter", forms: &["дуу багасга", "дуугаа багасга", "дууг багасга", "дуу сулла", "дууг нь жаахан багасгачих"] },
    Task { id: "mute_toggle", forms: &["дуу хаах горим соль", "дууны горим соль", "mute"] },
    Task { id: "microsoft-word", forms: &["ворд нээ", "word нээ", "вордоо нээ", "майкрософт ворд нээ", "вөрд нээ", "word nee"] },
    Task { id: "microsoft-excel", forms: &["эксел нээ", "excel нээ", "эксэл нээ", "эксель нээ", "экселээ нээ", "excel nee"] },
    Task { id: "microsoft-powerpoint", forms: &["пауэрпойнт нээ", "powerpoint нээ", "танилцуулга нээ", "паверпойнт нээ"] },
    Task { id: "google-chrome", forms: &["хром нээ", "chrome нээ", "кром нээ", "гугл кром нээ", "кроомоо нээгээрэй"] },
    Task { id: "youtube", forms: &["ютуб нээ", "ютүб нээ", "юүтүб нээ", "youtube нээ", "youtube nee", "юүтүүб нээ", "ютуб руу ор"] },
    Task { id: "gmail", forms: &["жимэйл нээ", "gmail нээ", "шуудан нээ"] },
    Task { id: "google", forms: &["гугл нээ", "гүүгл нээ", "google нээ", "хөтөч нээ"] },
    Task { id: "facebook", forms: &["фэйсбүүк нээ", "фейсбүүк нээ", "facebook нээ"] },
]; 

pub fn lookup(text: &str) -> Option<Task> {
    TASKS.iter().copied().find(|t| t.forms.contains(&text))
}

impl Task {
    pub fn intent(self) -> Intent {
        let app = match self.id {
            "calculator" => AppTarget::Calculator,
            "notepad" => AppTarget::Notepad,
            "paint" => AppTarget::Paint,
            "explorer" => AppTarget::Explorer,
            "manager" => AppTarget::TaskManager,
            "louder" => return Intent::Volume { action: VolumeCommand::Up { steps: 5 } },
            "quieter" => return Intent::Volume { action: VolumeCommand::Down { steps: 5 } },
            "mute_toggle" => return Intent::Volume { action: VolumeCommand::MuteToggle },
            "microsoft-word" | "microsoft-excel" | "microsoft-powerpoint" | "google-chrome" => {
                let app = crate::find_catalog_app_by_id(self.id).expect("bundled desktop application");
                return Intent::OpenCatalogApp { app_id: self.id.into(), name: app.name.into() };
            }
            "youtube" => return site("YouTube", "https://www.youtube.com"),
            "gmail" => return site("Gmail", "https://mail.google.com"),
            "google" => return site("Google", "https://www.google.com"),
            "facebook" => return site("Facebook", "https://www.facebook.com"),
            _ => unreachable!("internal task list"),
        };
        Intent::OpenApp { app }
    }
}

fn site(label: &str, url: &str) -> Intent {
    Intent::OpenUrl { label: label.into(), url: url.into() }
}

#[test]
fn all_starter_phrases_reach_the_expected_action() {
    use crate::intent::{desktop_command, parse_command, resolve_desktop};
    let mut unique = std::collections::HashSet::new();
    for task in TASKS {
        for form in task.forms {
            assert!(unique.insert(form));
            let cmd = resolve_desktop(form, &[]).unwrap();
            assert!(desktop_command(&cmd, &[]), "{form}");
            assert_eq!(parse_command(&cmd, &[]), task.intent(), "{form}");
        }
    }
}
