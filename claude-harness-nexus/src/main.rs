//! Claude's hooks and transcript rows meet in a single ordered fold. Memory
//! keeps the result before a subscriber receives it; the translator alone
//! follows files and prepares settings.
mod emission;
mod records;
mod sockets;

use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::thread;

use claude_harness_library::{
    Call, Caller, FollowedBatch, Following_Data, Input, Installation_Data, MetaCall, Output,
    TRACE_VERSION, Trace, UnixEpochNanoseconds, meta,
};
use emission::{Translator, WatchConnection};
use harness::FilePath;
use nexus::{Subscribable, Unobserved};
use records::Memory;
use signal_harness::{Changed, Output as Subscription};
use transport::{Framed, Place, Placed};

enum Arrival {
    Call(Call, UnixStream),
    Meta(MetaCall, UnixStream),
    Subscribe(Caller, UnixStream),
    Disconnected(Arc<UnixStream>),
    Prepare(Caller, UnixStream),
    Installation(UnixStream, Result<Installation_Data, Unobserved>),
    Following(WatchConnection, Following_Data),
    Unfollowed(WatchConnection),
}

struct ClaudeHarness {
    memory: Memory,
    translator: Translator,
    subscribers: Vec<Arc<UnixStream>>,
    trace: File,
}

impl ClaudeHarness {
    fn trace(&mut self, event: Trace) {
        if let Err(error) = event.write_to(&mut self.trace) {
            eprintln!("{error}");
        }
    }

    fn publish(&mut self, changes: Vec<Changed>) {
        for changed in changes {
            self.trace(Trace::Changed(changed.clone()));
            let output = Subscription::Changed(changed);
            self.subscribers
                .retain(|subscriber| output.write_to(&mut &**subscriber).is_ok());
        }
    }

    fn subscribe(&mut self, mut stream: UnixStream) -> io::Result<()> {
        Subscription::Subscribed(self.memory.records.state()).write_to(&mut stream)?;
        let stream = Arc::new(stream);
        self.subscribers.push(stream.clone());
        let queue = self.translator.queue.clone();
        thread::spawn(move || {
            let _ = io::copy(&mut &*stream, &mut io::sink());
            let _ = queue.send(Arrival::Disconnected(stream));
        });
        Ok(())
    }

    fn prepared(&mut self, mut stream: UnixStream, path: Option<FilePath>) -> io::Result<()> {
        self.trace(Trace::Prepared(path.clone()));
        signal_claude_prepare::Output::Prepared(path).write_to(&mut stream)
    }

    fn receive(&mut self, arrival: Arrival) -> io::Result<()> {
        match arrival {
            Arrival::Call(call, mut stream) => {
                self.trace(Trace::Call(call.clone()));
                match call.input {
                    Input::Report(hook) => {
                        let changes = self.memory.commit(|records| records.report(&hook))?;
                        // A failed reply must not suppress an already committed change.
                        let response = Output::Reported.write_to(&mut stream);
                        self.publish(changes);
                        match hook {
                            claude_harness_library::Hook::SessionStart(_) => {
                                self.translator.watch(&self.memory.records)
                            }
                            claude_harness_library::Hook::SessionEnd(_) => {
                                self.translator.forget(&self.memory.records)
                            }
                            _ => {}
                        }
                        response
                    }
                    Input::Listening => {
                        self.translator.watch(&self.memory.records);
                        Output::Acknowledged.write_to(&mut stream)
                    }
                }
            }
            Arrival::Meta(call, mut stream) => {
                self.trace(Trace::MetaCall(call.clone()));
                let meta::Input::Configure(set) = call.meta_input;
                self.memory
                    .commit(|records| records.configure(set.clone()))?;
                self.translator.watch(&self.memory.records);
                meta::Output::Configured(set).write_to(&mut stream)
            }
            Arrival::Subscribe(caller, stream) => {
                self.trace(Trace::Subscribe(caller));
                self.subscribe(stream)
            }
            Arrival::Disconnected(stream) => {
                self.subscribers.retain(|held| !Arc::ptr_eq(held, &stream));
                Ok(())
            }
            Arrival::Prepare(caller, stream) => {
                self.trace(Trace::Prepare(caller));
                match self.memory.records.installation() {
                    None => self.prepared(stream, None),
                    Some(install) => {
                        self.translator.install(install, stream);
                        Ok(())
                    }
                }
            }
            Arrival::Installation(stream, outcome) => {
                let path = match outcome {
                    Ok(Installation_Data::Installed(path)) => Some(path),
                    Ok(Installation_Data::Uninstalled(reason)) => {
                        eprintln!("{reason}");
                        None
                    }
                    Err(unobserved) => {
                        eprintln!("{unobserved:?}");
                        None
                    }
                };
                self.prepared(stream, path)
            }
            Arrival::Following(connection, following) => {
                if connection.current(&self.translator.watches) {
                    self.trace(Trace::Following(FollowedBatch {
                        flow_id: connection.flow_id.clone(),
                        followed_rows: following.clone(),
                    }));
                    let changes = self
                        .memory
                        .commit(|records| records.following(&connection.flow_id, following))?;
                    self.publish(changes);
                }
                Ok(())
            }
            Arrival::Unfollowed(connection) => {
                if connection.current(&self.translator.watches) {
                    self.translator.watches.remove(&connection.flow_id);
                }
                Ok(())
            }
        }
    }

    fn run(place: Place) -> io::Result<()> {
        place.prepare()?;
        let memory = Memory::open(&place)?;
        let trace = OpenOptions::new()
            .create(true)
            .append(true)
            .open(place.path(Placed::Trace(TRACE_VERSION)))?;
        let (queue, arrivals) = mpsc::channel();
        sockets::Sockets {
            place: place.clone(),
            queue: queue.clone(),
        }
        .start()?;
        let translator = Translator {
            place,
            queue,
            watches: Default::default(),
        };
        let mut nexus = Self {
            memory,
            translator,
            subscribers: vec![],
            trace,
        };
        let started = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        nexus.trace(Trace::Started(UnixEpochNanoseconds(
            started.as_nanos().try_into().unwrap_or(i64::MAX),
        )));
        nexus.translator.watch(&nexus.memory.records);
        for arrival in arrivals {
            if let Err(error) = nexus.receive(arrival) {
                eprintln!("{error}");
            }
        }
        Ok(())
    }
}

fn main() -> ExitCode {
    let place = match Place::from_arguments() {
        Ok(place) => place,
        Err(error) => {
            eprintln!("{error:?}");
            return ExitCode::from(2);
        }
    };
    match ClaudeHarness::run(place) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
