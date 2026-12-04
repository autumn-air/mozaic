use std::future::Future;
use std::pin::Pin;
use std::time::{SystemTime, UNIX_EPOCH};

use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures::channel::oneshot;
use futures::future::{self, Either};
use futures::{FutureExt, StreamExt, pin_mut, select_biased};
use mozaic_attention::{Clear, Raise, Severity};
use mozaic_reactor::{Command, Process};

use crate::limits::{
    DAY_MS, HOUR_MS, Level, Limits, Reading, Signal, clock, key, level, offset, reason, refused,
    signal, title,
};
use crate::mozaic_agent::{
    LimitRead, LimitReset, Settings, UsageLimit, UsageLimits, UsageWarnings,
};
use crate::usage::reached;

const AGENT: &str = crate::mozaic_agent::PACKAGE;
const ATTENTION: &str = mozaic_attention::PACKAGE;
const DATE_MS: u32 = 2_000;
const OFFSETS_KEPT: usize = 8;

type Due = Option<(u64, Pin<Box<dyn Future<Output = ()>>>)>;

enum Heard {
    Read {
        readings: Vec<Reading>,
        terminal: String,
    },
    Refused {
        readings: Vec<Reading>,
        terminal: String,
        reason: oneshot::Sender<Option<String>>,
    },
    Clock {
        at: u64,
        text: oneshot::Sender<String>,
    },
}

#[derive(Clone)]
pub struct Account(UnboundedSender<Heard>);

impl Account {
    pub fn start() -> Self {
        let (heard, hearing) = mpsc::unbounded();
        mozaic_reactor::spawn(keep(hearing));
        Account(heard)
    }

    pub fn heard(&self, readings: Vec<Reading>, terminal: &str) {
        let heard = Heard::Read {
            readings,
            terminal: terminal.to_owned(),
        };
        drop(self.0.unbounded_send(heard));
    }

    pub async fn refused(&self, readings: Vec<Reading>, terminal: &str) -> Option<String> {
        let (reason, told) = oneshot::channel();
        let heard = Heard::Refused {
            readings,
            terminal: terminal.to_owned(),
            reason,
        };
        self.0.unbounded_send(heard).ok()?;
        told.await.ok().flatten()
    }

    pub async fn clock(&self, at: u64) -> String {
        let (text, read) = oneshot::channel();
        if self.0.unbounded_send(Heard::Clock { at, text }).is_err() {
            return String::new();
        }
        read.await.unwrap_or_default()
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn warnings() -> UsageWarnings {
    mozaic_reactor::settings_or(Settings::defaults).usage_warnings
}

async fn date(args: &[&str]) -> Option<i32> {
    let process = Process::start(&Command::new("date", args, "/"));
    let lines = process.lines().collect::<Vec<String>>();
    let timeout = mozaic_reactor::sleep(DATE_MS);
    pin_mut!(lines, timeout);
    match future::select(lines, timeout).await {
        Either::Left((lines, _)) => lines.first().and_then(|line| offset(line)),
        Either::Right(_) => {
            process.kill();
            None
        }
    }
}

#[derive(Default)]
struct Clock {
    now: Option<(i32, u64)>,
    at: Vec<(u64, i32)>,
}

impl Clock {
    async fn offset_now(&mut self, now: u64) -> i32 {
        if let Some((offset, read_at)) = self.now
            && now.saturating_sub(read_at) < HOUR_MS
        {
            return offset;
        }
        let offset = date(&["+%z"])
            .await
            .or_else(|| self.now.map(|(offset, _)| offset))
            .unwrap_or_default();
        self.now = Some((offset, now));
        offset
    }

    async fn offset_at(&mut self, at: u64, now: u64) -> i32 {
        if at <= now.saturating_add(DAY_MS) {
            return self.offset_now(now).await;
        }
        if let Some((_, offset)) = self.at.iter().find(|(kept, _)| *kept == at) {
            return *offset;
        }
        let seconds = (at / 1000).to_string();
        let offset = match date(&["-r", &seconds, "+%z"]).await {
            Some(offset) => offset,
            None => self.offset_now(now).await,
        };
        if self.at.len() >= OFFSETS_KEPT {
            self.at.remove(0);
        }
        self.at.push((at, offset));
        offset
    }

    async fn text(&mut self, at: u64, now: u64) -> String {
        let offset = self.offset_at(at, now).await;
        clock(at, now, offset)
    }
}

async fn waiting(timer: &mut Due) {
    match timer {
        Some((_, timer)) => timer.await,
        None => future::pending().await,
    }
}

struct Keeper {
    limits: Limits,
    clock: Clock,
    timer: Due,
}

impl Keeper {
    async fn read(&mut self, readings: &[Reading], terminal: &str) {
        let warnings = warnings();
        for reading in readings {
            let now = now();
            let Some(mut merged) = self.limits.read(reading, now, &warnings) else {
                continue;
            };
            if merged.resets.is_none()
                && let Some(at) = merged.resets_at
            {
                merged.resets = Some(self.clock.text(at, now).await);
            }
            let read = self.clock.text(now, now).await;
            let (before, fresh) = (merged.before, merged.fresh);
            let limit = merged.limit(terminal, now, read);
            self.limits.keep(limit.clone());
            let after = level(&limit);
            if let Err(why) = mozaic_reactor::emit(
                AGENT,
                &LimitRead {
                    limit: limit.clone(),
                },
                None,
            ) {
                eprintln!("couldn't log a usage limit: {why}");
            }
            announce(&limit, signal(before, after, fresh), warnings.inbox).await;
        }
    }

    async fn refused(&mut self, readings: &[Reading], terminal: &str) -> Option<String> {
        self.read(readings, terminal).await;
        let window = refused(readings)?;
        Some(
            self.limits
                .kept(window)
                .map_or_else(|| reached(window, None), reason),
        )
    }

    async fn reset_due(&mut self) {
        for limit in self.limits.reset(now()) {
            let reset = LimitReset {
                window: limit.window,
            };
            if let Err(why) = mozaic_reactor::emit(AGENT, &reset, None) {
                eprintln!("couldn't log a usage limit's reset: {why}");
            }
            if level(&limit).is_some() {
                announce(&limit, Signal::Clear, false).await;
            }
        }
    }

    fn arm(&mut self) {
        let due = self.limits.due();
        if self.timer.as_ref().map(|(at, _)| *at) == due {
            return;
        }
        self.timer = due.map(|due| {
            let wait = u32::try_from(due.saturating_sub(now())).unwrap_or(u32::MAX);
            let sleeping: Pin<Box<dyn Future<Output = ()>>> =
                Box::pin(mozaic_reactor::sleep(wait.max(1)));
            (due, sleeping)
        });
    }
}

async fn announce(limit: &UsageLimit, said: Signal, inbox: bool) {
    let key = key(limit.window);
    let clear = Clear { key: key.clone() };
    match said {
        Signal::Keep => {}
        Signal::Clear => drop(mozaic_reactor::request(ATTENTION, &clear).await),
        Signal::Raise { notify } if inbox => {
            if notify {
                drop(mozaic_reactor::request(ATTENTION, &clear).await);
            }
            let raise = Raise {
                key,
                severity: if level(limit) == Some(Level::Reached) {
                    Severity::Bad
                } else {
                    Severity::Info
                },
                title: title(limit),
                panel: None,
                workspace: None,
                actions: Vec::new(),
            };
            drop(mozaic_reactor::request(ATTENTION, &raise).await);
        }
        Signal::Raise { .. } => {}
    }
}

async fn keep(mut hearing: UnboundedReceiver<Heard>) {
    let kept = mozaic_reactor::query(AGENT, &UsageLimits {}).unwrap_or_default();
    let mut keeper = Keeper {
        limits: Limits::seeded(kept),
        clock: Clock::default(),
        timer: None,
    };
    keeper.reset_due().await;
    keeper.arm();
    loop {
        let heard = {
            let mut heard = hearing.next();
            let due = waiting(&mut keeper.timer).fuse();
            pin_mut!(due);
            select_biased! {
                heard = heard => Some(heard),
                () = due => None,
            }
        };
        match heard {
            Some(Some(Heard::Read { readings, terminal })) => {
                keeper.read(&readings, &terminal).await;
            }
            Some(Some(Heard::Refused {
                readings,
                terminal,
                reason,
            })) => {
                let said = keeper.refused(&readings, &terminal).await;
                drop(reason.send(said));
            }
            Some(Some(Heard::Clock { at, text })) => {
                drop(text.send(keeper.clock.text(at, now()).await));
            }
            Some(None) => return,
            None => {
                keeper.timer = None;
                keeper.reset_due().await;
            }
        }
        keeper.arm();
    }
}
