use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use futures_util::{SinkExt, StreamExt};
use mozaic_window::{
    ActivityItem, ActivityRecord, ActivityShows, ApplyPreset, DescribedSettings, ListContributions,
    OfferedContribution, OfferedTool, Request, SaveSetting, ToDaemon, ToWindow, Watch,
    WatchActivity, WatchSettings,
};
use serde_json::{Value, json};
use tokio::net::UnixStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, client_async};

pub const POOL: &str = "mozaic:workspace";

pub fn socket() -> anyhow::Result<PathBuf> {
    match std::env::var_os("MOZAIC_SOCKET") {
        Some(socket) => Ok(PathBuf::from(socket)),
        None => Ok(mozaicd::Paths::from_env()?.socket()),
    }
}

pub struct Daemon {
    stream: WebSocketStream<UnixStream>,
    next: u32,
}

impl Daemon {
    pub async fn connect(socket: &Path) -> anyhow::Result<Self> {
        let unix = UnixStream::connect(socket).await.with_context(|| {
            format!(
                "mozaicd isn't running ({} doesn't answer)",
                socket.display()
            )
        })?;
        let (stream, _) = client_async("ws://mozaicd/", unix).await?;
        Ok(Self { stream, next: 0 })
    }

    pub async fn send(&mut self, message: &ToDaemon) -> anyhow::Result<()> {
        self.stream
            .send(Message::Text(serde_json::to_string(message)?.into()))
            .await?;
        Ok(())
    }

    pub async fn until<T>(
        &mut self,
        mut found: impl FnMut(ToWindow) -> Option<anyhow::Result<T>>,
    ) -> anyhow::Result<T> {
        while let Some(message) = self.stream.next().await {
            if let Message::Text(text) = message?
                && let Some(result) = found(serde_json::from_str(&text)?)
            {
                return result;
            }
        }
        bail!("mozaicd closed the connection before it answered");
    }

    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    pub async fn query(
        &mut self,
        stream: &str,
        query: &str,
        args: &Value,
    ) -> anyhow::Result<Value> {
        let id = self.id();
        self.answered_once(
            id,
            &ToDaemon::Watch(Watch {
                id,
                strm: stream.into(),
                query: query.into(),
                args: args.to_string(),
            }),
        )
        .await
    }

    pub async fn watch(&mut self, stream: &str, query: &str) -> anyhow::Result<u32> {
        let id = self.id();
        self.send(&ToDaemon::Watch(Watch {
            id,
            strm: stream.into(),
            query: query.into(),
            args: json!({}).to_string(),
        }))
        .await?;
        Ok(id)
    }

    pub async fn asked<Q: mozaic_wit_json::Query>(
        &mut self,
        stream: &str,
        query: &Q,
    ) -> anyhow::Result<Q::Reply> {
        let answer = self
            .query(stream, Q::TYPE, &serde_json::to_value(query)?)
            .await?;
        Ok(serde_json::from_value(answer)?)
    }

    pub async fn records(&mut self, pkg: &str, count: u32) -> anyhow::Result<Vec<ActivityRecord>> {
        let id = self.id();
        self.send(&ToDaemon::WatchActivity(WatchActivity {
            id,
            pkg: pkg.into(),
            shows: ActivityShows::Records,
            count,
        }))
        .await?;
        let items = self
            .until(|message| match message {
                ToWindow::Activity(activity) if activity.id == id => Some(Ok(activity.items)),
                ToWindow::Error(problem) if problem.id == Some(id) => {
                    Some(Err(anyhow::anyhow!(problem.reason)))
                }
                _ => None,
            })
            .await;
        self.send(&ToDaemon::Unwatch { value: id }).await?;
        Ok(items?
            .into_iter()
            .filter_map(|item| match item {
                ActivityItem::Record(record) => Some(record),
                ActivityItem::Line { .. } => None,
            })
            .collect())
    }

    async fn answered_once(&mut self, id: u32, watch: &ToDaemon) -> anyhow::Result<Value> {
        self.send(watch).await?;
        let answer = self
            .until(|message| match message {
                ToWindow::Answer(answer) if answer.id == id => {
                    Some(serde_json::from_str(&answer.answer).map_err(Into::into))
                }
                ToWindow::Unanswered(unanswered) if unanswered.id == id => {
                    Some(Err(anyhow::anyhow!(unanswered.reason)))
                }
                _ => None,
            })
            .await;
        self.send(&ToDaemon::Unwatch { value: id }).await?;
        answer
    }

    pub async fn settings(&mut self) -> anyhow::Result<Vec<DescribedSettings>> {
        let id = self.id();
        self.send(&ToDaemon::ListSettings { value: id }).await?;
        self.until(|message| match message {
            ToWindow::Settings(listed) if listed.id == id => Some(Ok(listed.settings)),
            _ => None,
        })
        .await
    }

    pub async fn setting_values(&mut self, pkg: &str) -> anyhow::Result<Value> {
        let id = self.id();
        self.answered_once(
            id,
            &ToDaemon::WatchSettings(WatchSettings {
                id,
                pkg: pkg.into(),
            }),
        )
        .await
    }

    pub async fn save_setting(
        &mut self,
        pkg: &str,
        key: &[String],
        value: &Value,
    ) -> anyhow::Result<()> {
        let id = self.id();
        self.saved(
            id,
            &ToDaemon::SaveSetting(SaveSetting {
                id,
                pkg: pkg.into(),
                key: key.to_vec(),
                value: value.to_string(),
            }),
        )
        .await
    }

    pub async fn apply_preset(&mut self, pkg: &str, preset: &str) -> anyhow::Result<()> {
        let id = self.id();
        self.saved(
            id,
            &ToDaemon::ApplyPreset(ApplyPreset {
                id,
                pkg: pkg.into(),
                preset: preset.into(),
            }),
        )
        .await
    }

    async fn saved(&mut self, id: u32, change: &ToDaemon) -> anyhow::Result<()> {
        self.send(change).await?;
        self.until(|message| match message {
            ToWindow::Saved { value } if value == id => Some(Ok(())),
            ToWindow::Error(problem) if problem.id == Some(id) => {
                Some(Err(anyhow::anyhow!(problem.reason)))
            }
            _ => None,
        })
        .await
    }

    pub async fn request(
        &mut self,
        stream: &str,
        typ: &str,
        payload: &Value,
    ) -> anyhow::Result<Value> {
        let id = self.id();
        self.send(&ToDaemon::Request(Request {
            id,
            strm: stream.into(),
            typ: typ.into(),
            payload: payload.to_string(),
        }))
        .await?;
        let reply: Value = self
            .until(|message| match message {
                ToWindow::Replied(replied) if replied.id == id => {
                    Some(serde_json::from_str(&replied.reply).map_err(Into::into))
                }
                ToWindow::Error(problem) if problem.id == Some(id) => {
                    Some(Err(anyhow::anyhow!(problem.reason)))
                }
                _ => None,
            })
            .await?;
        if reply["_tag"] != "ok" {
            bail!("{}", reply["value"].as_str().unwrap_or("Mozaic refused it"));
        }
        Ok(reply["value"].clone())
    }

    pub async fn contributions(&mut self, kind: &str) -> anyhow::Result<Vec<OfferedContribution>> {
        let id = self.id();
        self.send(&ToDaemon::ListContributions(ListContributions {
            id,
            kind: kind.into(),
        }))
        .await?;
        self.until(|message| match message {
            ToWindow::Contributions(listed) if listed.id == id => Some(Ok(listed.offered)),
            _ => None,
        })
        .await
    }

    pub async fn tools(&mut self) -> anyhow::Result<Vec<OfferedTool>> {
        let id = self.id();
        self.send(&ToDaemon::ListTools { value: id }).await?;
        self.until(|message| match message {
            ToWindow::Tools(listed) if listed.id == id => Some(Ok(listed.tools)),
            _ => None,
        })
        .await
    }

    pub async fn open_file(&mut self, path: &Path, beside: Option<&str>) -> anyhow::Result<()> {
        self.request(
            POOL,
            "mozaic:file/open",
            &json!({"path": path, "beside": beside}),
        )
        .await
        .map(drop)
    }
}

pub fn absolute_file(given: &str) -> anyhow::Result<PathBuf> {
    let given = std::env::current_dir()?.join(given);
    let path = given
        .canonicalize()
        .with_context(|| given.display().to_string())?;
    if !path.is_file() {
        bail!("{} isn't a file", path.display());
    }
    Ok(path)
}
