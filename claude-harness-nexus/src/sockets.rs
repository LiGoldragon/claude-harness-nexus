//! The legacy Signal boundaries. Binding belongs to nexus-serving; the four
//! contracts retain their original envelopes and little-endian frame prefix.
use std::io;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::Sender;
use std::thread;

use claude_harness_library::{Caller, ProcessId, UserId};
use nexus_serving::{OwnedListener, SocketBinding};
use transport::{Framed, Place, Placed};

use crate::Arrival;

fn caller(stream: &UnixStream) -> io::Result<Caller> {
    let credentials = rustix::net::sockopt::socket_peercred(stream)?;
    Ok(Caller {
        process_id: ProcessId(credentials.pid.as_raw_nonzero().get().into()),
        user_id: UserId(credentials.uid.as_raw().into()),
    })
}

pub struct Sockets {
    pub place: Place,
    pub queue: Sender<Arrival>,
}

impl Sockets {
    fn listen<C: Framed + Send + 'static>(
        &self,
        placed: Placed,
        arrived: impl Fn(C, UnixStream) -> io::Result<Arrival> + Send + 'static,
    ) -> io::Result<()> {
        let socket = OwnedListener::bind(self.place.path(placed))?;
        let queue = self.queue.clone();
        thread::spawn(move || {
            for stream in socket.listener().incoming() {
                let result = stream.and_then(|mut stream| match C::read_from(&mut stream)? {
                    Some(call) => arrived(call, stream).map(Some),
                    None => Ok(None),
                });
                match result {
                    Ok(Some(arrival)) => {
                        if queue.send(arrival).is_err() {
                            return;
                        }
                    }
                    Err(error) => eprintln!("{error}"),
                    Ok(None) => {}
                }
            }
        });
        Ok(())
    }

    pub fn start(&self) -> io::Result<()> {
        self.listen(Placed::NexusSocket, |call, stream| {
            Ok(Arrival::Call(call, stream))
        })?;
        self.listen(Placed::MetaSocket, |call, stream| {
            Ok(Arrival::Meta(call, stream))
        })?;
        self.listen(
            Placed::PrepareSocket,
            |signal_claude_prepare::Input::Prepare, stream| {
                Ok(Arrival::Prepare(caller(&stream)?, stream))
            },
        )?;
        self.listen(
            Placed::SubscriptionSocket,
            |signal_harness::Input::Subscribe, stream| {
                Ok(Arrival::Subscribe(caller(&stream)?, stream))
            },
        )
    }
}
