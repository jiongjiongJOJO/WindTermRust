//! A bounded pair of queues per instance. Dropping the receiver invalidates
//! all late events, even if the very same profile has already reconnected.
use eframe::egui;
use std::{
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::Duration,
};
use windterm_protocol::{Connection, Endpoint, Error, Event};
use windterm_terminal::TerminalOptions;

pub enum Request {
    Input(Vec<u8>),
    Resize(TerminalOptions),
}
pub enum Update {
    Ready,
    Data(Vec<u8>),
    Exit(Option<u32>),
    Failed(Error),
}

pub struct Link {
    input: SyncSender<Request>,
    pub output: Receiver<Update>,
    worker: thread::JoinHandle<()>,
}

impl Link {
    pub fn open(
        ctx: egui::Context,
        endpoint: Endpoint,
        size: TerminalOptions,
    ) -> Result<Self, Error> {
        let (input, requests) = mpsc::sync_channel(128);
        let (events, output) = mpsc::sync_channel(16);
        let handle = thread::Builder::new()
            .name("windterm-session".into())
            .spawn(move || {
                let publish = |event| {
                    events.send(event).map_err(|_| Error::Closed)?;
                    ctx.request_repaint();
                    Ok(())
                };
                if let Err(error) = pump(&endpoint, size, requests, &publish) {
                    let _ = publish(Update::Failed(error));
                }
            })?;
        Ok(Self {
            input,
            output,
            worker: handle,
        })
    }
    pub fn send(&self, request: Request) -> Result<(), Error> {
        self.input.try_send(request).map_err(|e| match e {
            mpsc::TrySendError::Disconnected(_) => Error::Closed,
            mpsc::TrySendError::Full(_) => Error::Busy,
        })?;
        self.worker.thread().unpark();
        Ok(())
    }
}

impl Link {
    // Disconnect both queues first so neither producer can block shutdown.
    pub fn retire(self) -> thread::JoinHandle<()> {
        drop(self.output);
        drop(self.input);
        self.worker.thread().unpark();
        self.worker
    }
}

fn pump(
    endpoint: &Endpoint,
    size: TerminalOptions,
    requests: Receiver<Request>,
    publish: &impl Fn(Update) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut conn = Connection::open_notifying(endpoint, size, Some(thread::current()))?;
    publish(Update::Ready)?;
    let mut retry = None;
    loop {
        let mut busy = false;
        for _ in 0..16 {
            let request = match retry.take().map(Ok).unwrap_or_else(|| requests.try_recv()) {
                Ok(r) => r,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            };
            match request {
                Request::Input(ref bytes) => match conn.send(bytes) {
                    Err(Error::Busy) => {
                        retry = Some(request);
                        break;
                    }
                    result => result?,
                },
                Request::Resize(size) => conn.resize(size)?,
            }
            busy = true;
        }
        match conn.poll(Duration::ZERO)? {
            Event::Data(bytes) => publish(Update::Data(bytes))?,
            Event::Closed(code) => return publish(Update::Exit(code)),
            Event::Pending if !busy => {
                // The reader and UI unpark us. The timeout also checks for child
                // status when the platform has not yet delivered EOF.
                thread::park_timeout(Duration::from_millis(if retry.is_some() { 2 } else { 100 }));
            }
            _ => {}
        }
    }
}
