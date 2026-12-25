#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum State { Ready, AwaitingApproval, Running, Paused, Cancelled, Completed }
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Mode { Offline, CloudAllowed }
struct Task { state: State, mode: Mode }
impl Task {
    fn new(mode: Mode) -> Self { Self { state: State::Ready, mode } }
    fn request(&mut self, risky: bool, cloud: bool) -> bool {
        if self.state != State::Ready || (cloud && self.mode == Mode::Offline) { return false; }
        self.state = if risky || cloud { State::AwaitingApproval } else { State::Running };
        true
    }
    fn approve(&mut self) -> bool {
        if self.state != State::AwaitingApproval { return false; }
        self.state = State::Running; true
    }
    fn pause(&mut self) { if self.state == State::Running { self.state = State::Paused; } }
    fn resume(&mut self) { if self.state == State::Paused { self.state = State::Running; } }
    fn cancel(&mut self) { if self.state != State::Completed { self.state = State::Cancelled; } }
    fn complete(&mut self) { if self.state == State::Running { self.state = State::Completed; } }
}
#[test]
fn offline_rejects_cloud() {
    let mut task = Task::new(Mode::Offline);
    assert!(!task.request(false, true));
    assert_eq!(task.state, State::Ready);
}
#[test]
fn risky_requires_approval() {
    let mut task = Task::new(Mode::Offline);
    assert!(task.request(true, false));
    task.complete();
    assert_eq!(task.state, State::AwaitingApproval);
    assert!(task.approve());
    task.complete();
    assert_eq!(task.state, State::Completed);
}
#[test]
fn cancellation_is_terminal() {
    let mut task = Task::new(Mode::Offline);
    assert!(task.request(false, false));
    task.pause(); task.cancel(); task.resume(); task.complete();
    assert!(!task.approve());
    assert_eq!(task.state, State::Cancelled);
}
#[test]
fn cloud_requires_approval() {
    let mut task = Task::new(Mode::CloudAllowed);
    assert!(task.request(false, true));
    assert_eq!(task.state, State::AwaitingApproval);
}
#[test]
fn pause_resume() {
    let mut task = Task::new(Mode::Offline);
    assert!(task.request(false, false));
    task.pause(); task.complete();
    assert_eq!(task.state, State::Paused);
    task.resume(); task.complete();
    assert_eq!(task.state, State::Completed);
}
