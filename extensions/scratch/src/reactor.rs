use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mozaic_reactor::{Command, Process, Restarted};
use mozaic_wit_json::{Answer, Event, WitResult};

use mozaic_agent::TurnStarted;
use mozaic_catalog::Installed;
use mozaic_terminal::{BlockStarted, Close as CloseShell, Open as OpenShell};

use crate::http;
use crate::menus::{Offered, earlier, fresh, offered};
use crate::mozaic_scratch::{
    ChooseScratch, ChooseScratchReply, CloseScratch, CloseScratchReply, Http, HttpReply,
    KeepScratch, KeepScratchReply, NewScratchMenu, NewScratchMenuReply, Open, OpenScratch,
    OpenScratchReply, Reactor, Recent, RecentScratch, RecentScratchMenu, RecentScratchMenuReply,
    RunScratch, RunScratchReply, Scratch, ScratchChosen, ScratchClosed, ScratchKept, ScratchOpened,
    ScratchRan, SeatSpare, SeatSpareReply, Settings, StartScratch, StartScratchReply,
    SweepScratches, SweepScratchesReply,
};

const SCRATCH: &str = crate::mozaic_scratch::PACKAGE;
const CATALOG: &str = mozaic_catalog::PACKAGE;
const SHELL: &str = mozaic_terminal::PACKAGE;
const SIZE: (u16, u16) = (80, 24);
const WITHIN: Duration = Duration::from_secs(30);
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

fn kinds() -> Result<Vec<Offered>, String> {
    Ok(offered(mozaic_reactor::query(CATALOG, &Installed {})?))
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
        Ok(())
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

fn ended(panel: &str, cause: &str) -> Result<(), String> {
    let shell = panel.to_owned();
    mozaic_reactor::spawn(async move {
        drop(mozaic_reactor::request(&shell, &CloseShell {}).await);
    });
    let closed = ScratchClosed {
        panel: panel.to_owned(),
    };
    mozaic_reactor::emit(SCRATCH, &closed, Some(cause))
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

    fn start_scratch(
        &mut self,
        event: Event<StartScratch>,
    ) -> Result<Answer<StartScratchReply>, String> {
        let Event { id, payload, .. } = event;
        let StartScratch { kind, cwd } = payload;
        let cwd = match (cwd.trim().is_empty(), &self.seat) {
            (true, Some(seat)) => seat.clone(),
            _ => cwd,
        };
        if kind.trim().is_empty() || cwd.trim().is_empty() {
            let value = "a scratch needs a kind and a folder".to_owned();
            return Ok(Answer::Now(StartScratchReply::Err { value }));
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
                started(&panel, &cwd, &id)?;
                panel
            }
        };
        let chosen = ScratchChosen {
            panel: panel.clone(),
            kind,
        };
        mozaic_reactor::emit(SCRATCH, &chosen, Some(&id))?;
        if warm.is_some() {
            return Ok(Answer::Now(StartScratchReply::Ok { value: panel }));
        }
        mozaic_reactor::spawn(async move {
            let reply = match opened(&panel, &cwd).await {
                Ok(()) => StartScratchReply::Ok { value: panel },
                Err(value) => {
                    if let Err(reason) = ended(&panel, &id) {
                        eprintln!("couldn't close {panel}: {reason}");
                    }
                    StartScratchReply::Err { value }
                }
            };
            if let Err(reason) = mozaic_reactor::reply::<StartScratch>(&id, &reply) {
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
            ended(&old.panel, &id)?;
        }
        let spare = Rc::clone(&self.spare);
        mozaic_reactor::spawn(async move {
            let reply = match opened(&panel, &cwd).await {
                Ok(()) => SeatSpareReply::Ok { value: () },
                Err(value) => {
                    if spare.borrow().as_ref() == Some(&fresh) {
                        spare.replace(None);
                    }
                    if let Err(reason) = ended(&panel, &id) {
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
        for scratch in open(SCRATCH).into_iter().filter(|scratch| scratch.used) {
            ended(&scratch.panel, &event.id)?;
        }
        Ok(Answer::Now(SweepScratchesReply::Ok { value: () }))
    }

    fn new_scratch_menu(
        &mut self,
        _event: Event<NewScratchMenu>,
    ) -> Result<Answer<NewScratchMenuReply>, String> {
        let recent = mozaic_reactor::query(SCRATCH, &Recent {})?;
        let value = fresh(&kinds()?, &recent);
        Ok(Answer::Now(NewScratchMenuReply::Ok { value }))
    }

    fn recent_scratch_menu(
        &mut self,
        _event: Event<RecentScratchMenu>,
    ) -> Result<Answer<RecentScratchMenuReply>, String> {
        let recent = mozaic_reactor::query(SCRATCH, &Recent {})?;
        let value = earlier(&kinds()?, &recent);
        Ok(Answer::Now(RecentScratchMenuReply::Ok { value }))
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
        if self
            .spare
            .borrow()
            .as_ref()
            .is_some_and(|spare| spare.panel == payload.panel)
        {
            self.spare.replace(None);
        }
        ended(&payload.panel, &id)?;
        Ok(Answer::Now(CloseScratchReply::Ok { value: () }))
    }
}
