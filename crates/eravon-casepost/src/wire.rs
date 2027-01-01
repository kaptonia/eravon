use crate::post::{Landing, Reaching};
use std::future::Future;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

pub const MESSAGE_LIMIT: usize = 1 << 20;
pub const PING_EVERY: Duration = Duration::from_secs(45);
pub const PONG_WITHIN: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Closed,
    Broke(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub reason: String,
    pub body: Vec<u8>,
}

pub trait Line {
    fn now_ms(&self) -> u64;
    fn send(&mut self, text: &str) -> impl Future<Output = Result<(), String>>;
    fn recv(&mut self, wait: Duration) -> impl Future<Output = Result<Option<String>, Stop>>;
    fn close(self);
}

pub trait Wire {
    type Line: Line;
    fn now_ms(&self) -> u64;
    fn open(&self, url: &str, within: Duration) -> impl Future<Output = Result<Self::Line, Stop>>;
    fn put(&self, url: &str, auth: &str, x: &str, body: &[u8], within: Duration) -> impl Future<Output = Result<Reply, String>>;
    fn get(&self, url: &str, auth: Option<&str>, bytes: u64, idle: Duration) -> impl Future<Output = Result<Reply, String>>;
    fn head(&self, url: &str, auth: &str, x: &str, bytes: u64, within: Duration) -> impl Future<Output = Result<Option<u16>, String>>;
    fn landings(&self, all: Vec<Reaching>, each: &mut dyn FnMut(Landing)) -> impl Future<Output = ()>;
    fn kept(&self) -> impl Future<Output = bool>;
}

pub fn now<T>(work: impl Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    let mut c = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(x) = work.as_mut().poll(&mut c) {
            return x;
        }
        std::hint::spin_loop();
    }
}
