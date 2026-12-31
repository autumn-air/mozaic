use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mozaic_reactor::{Command, Process, Restarted};
use mozaic_wit_json::{Answer, Event, U64, WitResult};

use mozaic_agent::{Busy, Prompt, PromptReply, TurnStarted, WouldCutOff};
use mozaic_terminal::{
    BlockStarted, Close as CloseShell, CurrentSession, Open as OpenShell, Run as RunInShell,
    RunReply as RunInShellReply,
};

use crate::http;
use crate::menus::{
    ASKED, CHECK_MS, KEPT_MS, Next, RAN, REPLACED, after_checking, expired, just_dismissed,
};
use crate::mozaic_ask_and_run::{
    Ask, AskReply, BringBack, BringBackReply, ChooseScratch, ChooseScratchReply, CloseScratch,
    CloseScratchReply, DismissScratch, DismissScratchReply, Http, HttpReply, KeepScratch,
    KeepScratchReply, NewScratchMenu, NewScratchMenuReply, Open, OpenScratch, OpenScratchReply,
    Reactor, RecentScratch, RecentScratchMenu, RecentScratchMenuReply, Run, RunReply, RunScratch,
    RunScratchReply, Scratch, ScratchChosen, ScratchClosed, ScratchDismissed, ScratchKept,
    ScratchOpened, ScratchRan, ScratchRestored, SeatSpare, SeatSpareReply, Settings, StartScratch,
    StartScratchReply, SweepScratches, SweepScratchesReply,
};

const SCRATCH: &str = crate::mozaic_ask_and_run::PACKAGE;
const SHELL: &str = mozaic_terminal::PACKAGE;
const SIZE: (u16, u16) = (80, 24);
const WITHIN: Duration = Duration::from_secs(30);
const SHELL_CHECK_MS: u32 = 20;
const SHELL_CHECKS: u32 = 500;
const NO_SHELL: &str = "The shell didn't start";
const CURL: &str = "curl";
const CALL_WITHIN: Duration = Duration::from_secs(120);

#[derive(Clone, PartialEq)]
struct Spare {
    panel: String,
    cwd: String,
}

#[derive(Default)]
pub struct Scratcher {
    spare: Rc<RefCell<Option<Spare>>>,
    seat: Option<String>,
}

impl Restarted for Scratcher {
    fn restarted(&mut self, _reason: &str) -> Result<(), String> {
        let kept = open(SCRATCH)
            .into_iter()
            .find(|scratch| !scratch.used && scratch.kind == SHELL)
            .map(|scratch| Spare {
                panel: scratch.panel,
                cwd: scratch.cwd,
            });
        self.spare.replace(kept);
        let now = now();
        for scratch in open(SCRATCH) {
            if let Some(at) = scratch.dismissed {
                let since = if at.0 == REPLACED { now } else { at.0 };
                mozaic_reactor::spawn(letting_go(scratch.panel, at.0, since));
            }
        }
        Ok(())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn working(panel: &str) -> bool {
    let busy = mozaic_reactor::query(panel, &Busy {}).unwrap_or(false);
    busy && mozaic_reactor::query(panel, &WouldCutOff {})
        .ok()
        .flatten()
        .is_none_or(|cut_off| cut_off.asking.is_none())
}

fn dismissed_at(panel: &str) -> Option<u64> {
    open(SCRATCH)
        .into_iter()
        .find(|scratch| scratch.panel == panel)
        .and_then(|scratch| scratch.dismissed)
        .map(|at| at.0)
}

fn dismissed(panel: &str, at: u64, cause: Option<&str>) -> Result<(), String> {
    let dismissed = ScratchDismissed {
        panel: panel.to_owned(),
        at: U64(at),
    };
    mozaic_reactor::emit(SCRATCH, &dismissed, cause)
}

fn until_next_check(at: u64, now: u64) -> u32 {
    let left = (at + KEPT_MS).saturating_sub(now);
    let wait = if at == REPLACED || left == 0 {
        CHECK_MS
    } else {
        left.min(CHECK_MS)
    };
    u32::try_from(wait).unwrap_or(u32::MAX)
}

async fn letting_go(panel: String, mut at: u64, since: u64) {
    loop {
        mozaic_reactor::sleep(until_next_check(at, now())).await;
        if dismissed_at(&panel) != Some(at) {
            return;
        }
        let now = now();
        match after_checking(at, since, now, working(&panel)) {
            Next::Wait => {}
            Next::StillWorking => match dismissed(&panel, now, None) {
                Ok(()) => at = now,
                Err(reason) => eprintln!("couldn't keep {panel}: {reason}"),
            },
            Next::End => {
                if let Err(reason) = ended(&panel, None) {
                    eprintln!("couldn't close {panel}: {reason}");
                }
                return;
            }
        }
    }
}

async fn opened(panel: &str, cwd: &str) -> Result<(), String> {
    let (columns, rows) = SIZE;
    let shell = OpenShell {
        columns,
        rows,
        cwd: Some(cwd.to_owned()),
    };
    match mozaic_reactor::request(panel, &shell).await? {
        WitResult::Ok { .. } => Ok(()),
        WitResult::Err { value } => Err(value),
    }
}

fn shell_running(panel: &str) -> bool {
    mozaic_reactor::query(panel, &CurrentSession {})
        .ok()
        .flatten()
        .is_some_and(|session| !session.ended)
}

async fn shell_up(panel: &str) -> Result<(), String> {
    for _ in 0..SHELL_CHECKS {
        if shell_running(panel) {
            return Ok(());
        }
        mozaic_reactor::sleep(SHELL_CHECK_MS).await;
    }
    Err(NO_SHELL.to_owned())
}

fn ended(panel: &str, cause: Option<&str>) -> Result<(), String> {
    let shell = panel.to_owned();
    mozaic_reactor::spawn(async move {
        drop(mozaic_reactor::request(&shell, &CloseShell {}).await);
    });
    let closed = ScratchClosed {
        panel: panel.to_owned(),
    };
    mozaic_reactor::emit(SCRATCH, &closed, cause)
}

fn started(panel: &str, cwd: &str, cause: &str) -> Result<(), String> {
    let opened = ScratchOpened {
        panel: panel.to_owned(),
        kind: SHELL.to_owned(),
        cwd: cwd.to_owned(),
    };
    mozaic_reactor::emit(SCRATCH, &opened, Some(cause))
}

fn open(stream: &str) -> Vec<Scratch> {
    mozaic_reactor::query(stream, &Open {}).unwrap_or_default()
}

fn ran(panel: &str, text: String, cause: &str) -> Result<(), String> {
    let Some(scratch) = open(SCRATCH)
        .into_iter()
        .find(|scratch| scratch.panel == panel && scratch.used)
    else {
        return Ok(());
    };
    if text.trim().is_empty() {
        return Ok(());
    }
    let ran = ScratchRan {
        panel: scratch.panel,
        scratch: RecentScratch {
            kind: scratch.kind,
            text,
        },
    };
    mozaic_reactor::emit(SCRATCH, &ran, Some(cause))
}

fn find(stream: &str, panel: &str) -> Result<(), String> {
    if open(stream).iter().any(|scratch| scratch.panel == panel) {
        Ok(())
    } else {
        Err(format!("there's no open scratch `{panel}`"))
    }
}

struct Started {
    panel: String,
    cwd: String,
    warm: bool,
}

enum Then {
    Nothing,
    Ask(String),
    Run(String),
}

async fn launched(started: Started, then: Then, id: &str) -> Result<String, String> {
    let Started { panel, cwd, warm } = started;
    let sent = async {
        if !warm {
            opened(&panel, &cwd).await?;
        }
        match then {
            Then::Nothing => Ok(()),
            Then::Ask(text) => {
                shell_up(&panel).await?;
                prompted(&panel, &cwd, text).await
            }
            Then::Run(command) => ran_in_shell(&panel, command).await,
        }
    };
    match sent.await {
        Ok(()) => Ok(panel),
        Err(value) => {
            if let Err(reason) = ended(&panel, Some(id)) {
                eprintln!("couldn't close {panel}: {reason}");
            }
            Err(value)
        }
    }
}

async fn prompted(panel: &str, cwd: &str, text: String) -> Result<(), String> {
    let prompt = Prompt {
        text,
        cwd: cwd.to_owned(),
        attachment: None,
        excerpts: Vec::new(),
    };
    match mozaic_reactor::request(panel, &prompt).await? {
        PromptReply::Ok { .. } => Ok(()),
        PromptReply::Err { value } => Err(value),
    }
}

async fn ran_in_shell(panel: &str, command: String) -> Result<(), String> {
    match mozaic_reactor::request(panel, &RunInShell { command }).await? {
        RunInShellReply::Ok { .. } => Ok(()),
        RunInShellReply::Err { value } => Err(value),
    }
}

impl Scratcher {
    fn forget_spare(&self, panel: &str) {
        if self
            .spare
            .borrow()
            .as_ref()
            .is_some_and(|spare| spare.panel == panel)
        {
            self.spare.replace(None);
        }
    }

    fn start(&mut self, id: &str, kind: &str, cwd: String) -> Result<Started, String> {
        let cwd = match (cwd.trim().is_empty(), &self.seat) {
            (true, Some(seat)) => seat.clone(),
            _ => cwd,
        };
        if cwd.trim().is_empty() {
            return Err("there's no folder to start in".to_owned());
        }
        let warm = self
            .spare
            .borrow()
            .as_ref()
            .filter(|spare| spare.cwd == cwd)
            .cloned();
        let panel = match &warm {
            Some(spare) => {
                self.spare.replace(None);
                spare.panel.clone()
            }
            None => {
                let panel = format!("terminal:{id}");
                started(&panel, &cwd, id)?;
                panel
            }
        };
        let chosen = ScratchChosen {
            panel: panel.clone(),
            kind: kind.to_owned(),
        };
        mozaic_reactor::emit(SCRATCH, &chosen, Some(id))?;
        Ok(Started {
            panel,
            cwd,
            warm: warm.is_some(),
        })
    }
}

impl Reactor for Scratcher {
    fn http(&mut self, event: Event<Http>) -> Result<Answer<HttpReply>, String> {
        let Http { args, cwd, colored } = event.payload;
        let call = match http::parse(&args.join(" ")) {
            Ok(call) => call,
            Err(value) => return Ok(Answer::Now(HttpReply::Err { value })),
        };
        let id = event.id;
        mozaic_reactor::spawn(async move {
            let started = Instant::now();
            let args = call.curl();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let output = Process::run(&Command::new(CURL, &args, &cwd)).await;
            let took = started.elapsed().as_millis();
            let printed = http::printed(output.succeeded(), &output.text(), took, colored);
            if let Err(reason) = mozaic_reactor::reply::<Http>(&id, &WitResult::from(printed)) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(CALL_WITHIN))
    }

    fn ask(&mut self, event: Event<Ask>) -> Result<Answer<AskReply>, String> {
        let Event { id, payload, .. } = event;
        let Ask { text, cwd } = payload;
        if text.trim().is_empty() {
            let value = "ask your agent something".to_owned();
            return Ok(Answer::Now(AskReply::Err { value }));
        }
        let started = match self.start(&id, ASKED, cwd) {
            Ok(started) => started,
            Err(value) => return Ok(Answer::Now(AskReply::Err { value })),
        };
        let then = Then::Ask(text.clone());
        mozaic_reactor::spawn(async move {
            let asked = launched(started, then, &id).await;
            if let Ok(panel) = &asked
                && let Err(reason) = ran(panel, text, &id)
            {
                eprintln!("couldn't note what {panel} was asked: {reason}");
            }
            let reply = WitResult::from(asked);
            if let Err(reason) = mozaic_reactor::reply::<Ask>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn run(&mut self, event: Event<Run>) -> Result<Answer<RunReply>, String> {
        let Event { id, payload, .. } = event;
        let Run { command, cwd } = payload;
        if command.trim().is_empty() {
            let value = "run a command".to_owned();
            return Ok(Answer::Now(RunReply::Err { value }));
        }
        let started = match self.start(&id, RAN, cwd) {
            Ok(started) => started,
            Err(value) => return Ok(Answer::Now(RunReply::Err { value })),
        };
        let then = Then::Run(command);
        mozaic_reactor::spawn(async move {
            let reply = WitResult::from(launched(started, then, &id).await);
            if let Err(reason) = mozaic_reactor::reply::<Run>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn seat_spare(&mut self, event: Event<SeatSpare>) -> Result<Answer<SeatSpareReply>, String> {
        let Event { id, payload, .. } = event;
        let cwd = payload.cwd;
        if !cwd.trim().is_empty() {
            self.seat = Some(cwd.clone());
        }
        let warm = mozaic_reactor::settings_or(Settings::defaults).warm_spare;
        let seated = self
            .spare
            .borrow()
            .as_ref()
            .is_some_and(|spare| spare.cwd == cwd);
        if !warm || seated || cwd.trim().is_empty() {
            return Ok(Answer::Now(SeatSpareReply::Ok { value: () }));
        }
        let panel = format!("terminal:{id}");
        let fresh = Spare {
            panel: panel.clone(),
            cwd: cwd.clone(),
        };
        started(&panel, &cwd, &id)?;
        if let Some(old) = self.spare.replace(Some(fresh.clone())) {
            ended(&old.panel, Some(&id))?;
        }
        let spare = Rc::clone(&self.spare);
        mozaic_reactor::spawn(async move {
            let reply = match opened(&panel, &cwd).await {
                Ok(()) => SeatSpareReply::Ok { value: () },
                Err(value) => {
                    if spare.borrow().as_ref() == Some(&fresh) {
                        spare.replace(None);
                    }
                    if let Err(reason) = ended(&panel, Some(&id)) {
                        eprintln!("couldn't close {panel}: {reason}");
                    }
                    SeatSpareReply::Err { value }
                }
            };
            if let Err(reason) = mozaic_reactor::reply::<SeatSpare>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn sweep_scratches(
        &mut self,
        event: Event<SweepScratches>,
    ) -> Result<Answer<SweepScratchesReply>, String> {
        let now = now();
        let letting_go = |scratch: &Scratch| match scratch.dismissed {
            Some(at) => expired(at.0, now) && !working(&scratch.panel),
            None => true,
        };
        for scratch in open(SCRATCH)
            .into_iter()
            .filter(|scratch| scratch.used && letting_go(scratch))
        {
            ended(&scratch.panel, Some(&event.id))?;
        }
        Ok(Answer::Now(SweepScratchesReply::Ok { value: () }))
    }

    fn recent_scratch_menu(
        &mut self,
        _event: Event<RecentScratchMenu>,
    ) -> Result<Answer<RecentScratchMenuReply>, String> {
        let value = just_dismissed(&open(SCRATCH), now());
        Ok(Answer::Now(RecentScratchMenuReply::Ok { value }))
    }

    fn new_scratch_menu(
        &mut self,
        _event: Event<NewScratchMenu>,
    ) -> Result<Answer<NewScratchMenuReply>, String> {
        Ok(Answer::Now(NewScratchMenuReply::Ok { value: Vec::new() }))
    }

    fn start_scratch(
        &mut self,
        event: Event<StartScratch>,
    ) -> Result<Answer<StartScratchReply>, String> {
        let Event { id, payload, .. } = event;
        let StartScratch { kind, cwd } = payload;
        if kind.trim().is_empty() {
            let value = "a scratch needs a kind".to_owned();
            return Ok(Answer::Now(StartScratchReply::Err { value }));
        }
        let started = match self.start(&id, &kind, cwd) {
            Ok(started) => started,
            Err(value) => return Ok(Answer::Now(StartScratchReply::Err { value })),
        };
        mozaic_reactor::spawn(async move {
            let reply = WitResult::from(launched(started, Then::Nothing, &id).await);
            if let Err(reason) = mozaic_reactor::reply::<StartScratch>(&id, &reply) {
                eprintln!("couldn't answer {id}: {reason}");
            }
        });
        Ok(Answer::Later(WITHIN))
    }

    fn dismiss_scratch(
        &mut self,
        event: Event<DismissScratch>,
    ) -> Result<Answer<DismissScratchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let all = open(&stream);
        let Some(scratch) = all.iter().find(|scratch| scratch.panel == payload.panel) else {
            let value = format!("there's no open scratch `{}`", payload.panel);
            return Ok(Answer::Now(DismissScratchReply::Err { value }));
        };
        if scratch.text.trim().is_empty() {
            self.forget_spare(&payload.panel);
            ended(&payload.panel, Some(&id))?;
            return Ok(Answer::Now(DismissScratchReply::Ok { value: () }));
        }
        let at = now();
        for earlier in all
            .iter()
            .filter(|each| each.dismissed.is_some() && each.panel != payload.panel)
        {
            if !working(&earlier.panel) {
                ended(&earlier.panel, Some(&id))?;
            } else if earlier.dismissed != Some(U64(REPLACED)) {
                dismissed(&earlier.panel, REPLACED, Some(&id))?;
                mozaic_reactor::spawn(letting_go(earlier.panel.clone(), REPLACED, at));
            }
        }
        dismissed(&payload.panel, at, Some(&id))?;
        mozaic_reactor::spawn(letting_go(payload.panel, at, at));
        Ok(Answer::Now(DismissScratchReply::Ok { value: () }))
    }

    fn bring_back(&mut self, event: Event<BringBack>) -> Result<Answer<BringBackReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        let now = now();
        let brought = open(&stream).into_iter().find(|scratch| {
            scratch.panel == payload.panel
                && scratch.dismissed.is_some_and(|at| !expired(at.0, now))
        });
        if brought.is_none() {
            let value = "that answer has been let go".to_owned();
            return Ok(Answer::Now(BringBackReply::Err { value }));
        }
        let restored = ScratchRestored {
            panel: payload.panel.clone(),
        };
        mozaic_reactor::emit(&stream, &restored, Some(&id))?;
        Ok(Answer::Now(BringBackReply::Ok {
            value: payload.panel,
        }))
    }

    fn open_scratch(
        &mut self,
        event: Event<OpenScratch>,
    ) -> Result<Answer<OpenScratchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if payload.panel.trim().is_empty() || payload.kind.trim().is_empty() {
            let value = "a scratch needs a panel and a kind".to_owned();
            return Ok(Answer::Now(OpenScratchReply::Err { value }));
        }
        if find(&stream, &payload.panel).is_ok() {
            let value = format!("`{}` is already a scratch", payload.panel);
            return Ok(Answer::Now(OpenScratchReply::Err { value }));
        }
        let opened = ScratchOpened {
            panel: payload.panel,
            kind: payload.kind,
            cwd: payload.cwd,
        };
        mozaic_reactor::emit(&stream, &opened, Some(&id))?;
        Ok(Answer::Now(OpenScratchReply::Ok { value: () }))
    }

    fn choose_scratch(
        &mut self,
        event: Event<ChooseScratch>,
    ) -> Result<Answer<ChooseScratchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if payload.kind.trim().is_empty() {
            let value = "a scratch needs a kind".to_owned();
            return Ok(Answer::Now(ChooseScratchReply::Err { value }));
        }
        if let Err(value) = find(&stream, &payload.panel) {
            return Ok(Answer::Now(ChooseScratchReply::Err { value }));
        }
        let chosen = ScratchChosen {
            panel: payload.panel,
            kind: payload.kind,
        };
        mozaic_reactor::emit(&stream, &chosen, Some(&id))?;
        Ok(Answer::Now(ChooseScratchReply::Ok { value: () }))
    }

    fn run_scratch(&mut self, event: Event<RunScratch>) -> Result<Answer<RunScratchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if payload.text.trim().is_empty() || payload.kind.trim().is_empty() {
            let value = "a scratch runs some text as a kind".to_owned();
            return Ok(Answer::Now(RunScratchReply::Err { value }));
        }
        if let Err(value) = find(&stream, &payload.panel) {
            return Ok(Answer::Now(RunScratchReply::Err { value }));
        }
        let ran = ScratchRan {
            panel: payload.panel,
            scratch: RecentScratch {
                kind: payload.kind,
                text: payload.text,
            },
        };
        mozaic_reactor::emit(&stream, &ran, Some(&id))?;
        Ok(Answer::Now(RunScratchReply::Ok { value: () }))
    }

    fn block_started(&mut self, event: Event<BlockStarted>) -> Result<(), String> {
        ran(&event.stream, event.payload.command, &event.id)
    }

    fn turn_started(&mut self, event: Event<TurnStarted>) -> Result<(), String> {
        ran(&event.stream, event.payload.prompt, &event.id)
    }

    fn keep_scratch(
        &mut self,
        event: Event<KeepScratch>,
    ) -> Result<Answer<KeepScratchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = find(&stream, &payload.panel) {
            return Ok(Answer::Now(KeepScratchReply::Err { value }));
        }
        let kept = ScratchKept {
            panel: payload.panel,
        };
        mozaic_reactor::emit(&stream, &kept, Some(&id))?;
        Ok(Answer::Now(KeepScratchReply::Ok { value: () }))
    }

    fn close_scratch(
        &mut self,
        event: Event<CloseScratch>,
    ) -> Result<Answer<CloseScratchReply>, String> {
        let Event {
            id,
            stream,
            payload,
            ..
        } = event;
        if let Err(value) = find(&stream, &payload.panel) {
            return Ok(Answer::Now(CloseScratchReply::Err { value }));
        }
        self.forget_spare(&payload.panel);
        ended(&payload.panel, Some(&id))?;
        Ok(Answer::Now(CloseScratchReply::Ok { value: () }))
    }
}
