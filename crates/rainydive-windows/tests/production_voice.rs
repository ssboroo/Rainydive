// Use the real bundled binaries with synthetic Mongolian speech. No desktop action is dispatched.
use rainydive_core::{encode_wav_16k_mono, intent, simple, EmergencyStop, OfflineSpeechRunner};
use rainydive_windows::{audio::to_16khz_mono, sonur_tts::synthesize_sonur_wav};
use std::{fs, path::PathBuf};

#[test]
fn bundled_speech_smoke() {
    let Some(path) = std::env::var_os("RAINYDIVE_TEST_BUNDLE") else { return };
    let dir = PathBuf::from(path);
    let tts = dir.join("tts");
    let asr = OfflineSpeechRunner::discover(dir.join("models"));
    let token = EmergencyStop::new().token();
    let mut correct = 0;
    let mut wrong = 0;
    let prompts = ["тооны машин нээ", "тэмдэглэл нээ", "ворд нээ", "эксел нээ", "ютуб нээ",
        "дуу чангал", "дуу багасга", "файл хөтөч нээ", "зургийн самбар нээ", "хром нээ"];
    for text in prompts {
        let wav = synthesize_sonur_wav(text, &tts.join("female1_80.onnx"),
            &tts.join("female1_80_vocoder.onnx"), 1.0).unwrap();
        let raw: Vec<_> = wav[44..].as_chunks::<2>().0.iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0).collect();
        let mut pcm = vec![0.0; 6400];
        pcm.extend(to_16khz_mono(&raw, 1, 22050));
        pcm.extend(vec![0.0; 15200]);
        let path = dir.join("smoke.wav");
        fs::write(&path, encode_wav_16k_mono(&pcm)).unwrap();
        let transcript = asr.transcribe_wav(&path, "ggml-whisper-small-mn-q5_0.bin", false, &token);
        fs::remove_file(path).unwrap();
        let heard = transcript.unwrap().raw_text;
        let resolved = intent::resolve_desktop(&heard, &[]).unwrap_or_default();
        let allowed = intent::desktop_command(&resolved, &[]);
        let expected = simple::lookup(text).unwrap().intent();
        let ok = allowed && intent::parse_command(&resolved, &[]) == expected;
        correct += usize::from(ok);
        wrong += usize::from(allowed && !ok);
        println!("MN-SMOKE {text} | {heard} | {resolved} | accepted={allowed} correct={ok}");
    }
    println!("MN-SMOKE total={correct}/{} wrong_action={wrong}", prompts.len());
    assert_eq!(wrong, 0, "Misrouted command in bundled ASR regression set");
    assert!(correct >= 5, "Bundled speech recognition regressed");
}
