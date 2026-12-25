# RAINYDIVE 1.0 — Engineering roadmap

Status: planning; no integration claimed yet. Windows x64 first. Preserve the existing main branch and working Mongolian commands.

## 0. Baseline and provenance
- Inventory Rainydive source, tests, installer, models and existing integrations. Build and test baseline on Windows.
- Audit https://github.com/ThinkFlowLab/openSkydive, pin a reviewed commit, verify Apache-2.0 LICENSE, NOTICE and dependency/model licenses. Record upstream paths and changes. Never remove required attribution.
- Identify actual upstream runtime interfaces before choosing embedded runtime vs porting. Do not assume Rust compatibility.

## 1. Core boundaries
- Separate UI, speech, command router, task planner, desktop adapter, model providers, permissions, and task journal.
- Preserve deterministic offline commands as the default fast path; route complex tasks to an explicitly enabled agent.
- Define versioned task/event interfaces, cancellation, timeouts and structured errors. No unrestricted shell execution by default.

## 2. Desktop integration
- Integrate reviewed upstream desktop runtime behind an adapter. One product installer; no separate user-managed application.
- Screenshot and accessibility observation, keyboard/mouse actions, task verification, pause/resume/cancel, dry-run. Treat screen content as untrusted data, not instructions.
- Confirm destructive actions, external messages, purchases and sensitive operations. Emergency stop must work independently of model requests.

## 3. Mongolian and models
- Preserve local Whisper MN; evaluate existing alternatives with a consented Mongolian command corpus. Add dictation, multilingual routing and optional TTS after benchmarking.
- Local model provider first; optional cloud providers with explicit consent before transmitting screen/audio. Store credentials in OS-protected storage. Never log secrets or screenshots by default.
- Offline mode must fail closed rather than silently use cloud. Clearly distinguish local speech from local agent inference.

## 4. UI and packaging
- Unified Mongolian-first UI: command bar, floating panel, task timeline, permissions, model settings and diagnostics.
- Bundle required runtime components and licensed model assets or verified optional downloads. One Windows installer, clean uninstall, upgrade migration and rollback.

## 5. Release gates
- Baseline regression tests, unit and integration tests, Windows clean VM install, offline network-denied smoke test, cancellation and confirmation tests, accessibility and performance measurements.
- Real task suite: Calculator 12*7=84; Notepad Mongolian dictation; Excel fixture merge; file listing; multi-step UI task; emergency stop; cloud disabled.
- Document observed pass/fail, hardware, model, latency and installer size. Do not label production until gates pass.

## Sequence
P0 audit -> P1 core contracts -> P2 desktop adapter -> P3 speech/model integration -> P4 unified UI -> P5 packaging and verification -> P6 release. Each phase requires reviewed changes and test evidence before proceeding.
