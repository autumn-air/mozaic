use std::future::{Future, IntoFuture};
use std::pin::Pin;
use std::task::{Context, Poll};

use anyhow::anyhow;

pub fn channel<T: Send + 'static>(from: &'static str) -> (Answer<T>, Reply<T>) {
    let (sender, receiver) = oneshot::channel();
    let answer = Answer(Box::new(move |result| drop(sender.send(result))));
    (answer, Reply { receiver, from })
}

pub struct Answer<T>(Box<dyn FnOnce(anyhow::Result<T>) + Send>);

impl<T: Send + 'static> Answer<T> {
    pub fn send(self, result: anyhow::Result<T>) {
        (self.0)(result);
    }

    pub fn adapt<U>(
        self,
        reshape: impl FnOnce(U) -> anyhow::Result<T> + Send + 'static,
    ) -> Answer<U> {
        Answer(Box::new(move |result: anyhow::Result<U>| {
            self.send(result.and_then(reshape));
        }))
    }
}

#[must_use = "the request is already sent; wait for or await its reply to see whether it worked"]
pub struct Reply<T> {
    receiver: oneshot::Receiver<anyhow::Result<T>>,
    from: &'static str,
}

impl<T: Send + 'static> Reply<T> {
    pub fn ready(result: anyhow::Result<T>) -> Self {
        let (answer, reply) = channel("");
        answer.send(result);
        reply
    }

    pub fn wait_timeout(self, timeout: std::time::Duration) -> Option<anyhow::Result<T>> {
        let Reply { receiver, from } = self;
        match receiver.recv_timeout(timeout) {
            Ok(result) => Some(result),
            Err(oneshot::RecvTimeoutError::Timeout) => None,
            Err(oneshot::RecvTimeoutError::Disconnected) => Some(Err(stopped(from))),
        }
    }

    pub fn wait(self) -> anyhow::Result<T> {
        let Reply { receiver, from } = self;
        receiver
            .recv()
            .map_err(|_| stopped(from))
            .and_then(|result| result)
    }
}

impl<T> IntoFuture for Reply<T> {
    type Output = anyhow::Result<T>;
    type IntoFuture = Waiting<T>;

    fn into_future(self) -> Waiting<T> {
        Waiting {
            receiver: self.receiver.into_future(),
            from: self.from,
        }
    }
}

pub struct Waiting<T> {
    receiver: oneshot::AsyncReceiver<anyhow::Result<T>>,
    from: &'static str,
}

impl<T> Future for Waiting<T> {
    type Output = anyhow::Result<T>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let from = self.from;
        Pin::new(&mut self.receiver).poll(cx).map(|received| {
            received
                .map_err(|_| stopped(from))
                .and_then(|result| result)
        })
    }
}

fn stopped(from: &str) -> anyhow::Error {
    anyhow!("{from} stopped before replying")
}
