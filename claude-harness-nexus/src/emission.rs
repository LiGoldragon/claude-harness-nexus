//! The translator does the I/O. An Install returns one answer; a Follow
//! returns rows until its watch is forgotten or the connection ends.
use std::collections::BTreeMap;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, mpsc::Sender};
use std::thread;

use claude_harness_library::{
    Emission, Follow_Data, Following_Data, Install_Data, Installation_Data,
};
use flow::FlowId;
use harness::FilePath;
use nexus::Unobserved;
use transport::{Framed, Place, Placed};

use crate::{Arrival, records::Records};

pub struct Translator {
    pub place: Place,
    pub queue: Sender<Arrival>,
    pub watches: BTreeMap<FlowId, WatchConnection>,
}

#[derive(Clone)]
pub struct WatchConnection {
    pub flow_id: FlowId,
    file: FilePath,
    stream: Arc<UnixStream>,
}

impl WatchConnection {
    pub fn current(&self, watches: &BTreeMap<FlowId, WatchConnection>) -> bool {
        watches
            .get(&self.flow_id)
            .is_some_and(|held| Arc::ptr_eq(&held.stream, &self.stream))
    }

    fn read(self, queue: Sender<Arrival>) {
        let mut stream = &*self.stream;
        while let Ok(Some(rows)) = Following_Data::read_from(&mut stream) {
            if queue.send(Arrival::Following(self.clone(), rows)).is_err() {
                return;
            }
        }
        let _ = queue.send(Arrival::Unfollowed(self));
    }
}

impl Translator {
    fn submit(place: &Place, emission: Emission) -> Result<UnixStream, Unobserved> {
        let mut stream = UnixStream::connect(place.path(Placed::EmissionSocket))
            .map_err(|_| Unobserved::Unsubmitted)?;
        emission
            .write_to(&mut stream)
            .map_err(|_| Unobserved::Unsubmitted)?;
        Ok(stream)
    }

    pub fn install(&self, install: Install_Data, reply: UnixStream) {
        let queue = self.queue.clone();
        let place = self.place.clone();
        thread::spawn(move || {
            let installation =
                Self::submit(&place, Emission::Install(install)).and_then(|mut stream| {
                    Installation_Data::read_from(&mut stream)
                        .ok()
                        .flatten()
                        .ok_or(Unobserved::Unanswered)
                });
            let _ = queue.send(Arrival::Installation(reply, installation));
        });
    }

    /// Reconcile saved watches with the exact connections carrying them.
    /// Late rows from a replaced watch never advance its successor's offset.
    pub fn forget(&mut self, records: &Records) {
        self.watches.retain(|flow_id, connection| {
            let keep = records
                .watch_vector
                .iter()
                .any(|w| w.flow_id == *flow_id && w.file_path == connection.file);
            if !keep {
                let _ = connection.stream.shutdown(Shutdown::Both);
            }
            keep
        });
    }

    pub fn watch(&mut self, records: &Records) {
        self.forget(records);
        let Some(count) = records.row_count_option else {
            return;
        };
        for watch in &records.watch_vector {
            if self.watches.contains_key(&watch.flow_id) {
                continue;
            }
            let follow = Follow_Data {
                file_path: watch.file_path.clone(),
                read_from: watch.read_from.clone(),
                row_count: count,
            };
            let stream = match Self::submit(&self.place, Emission::Follow(follow)) {
                Ok(stream) => stream,
                Err(reason) => {
                    eprintln!("{reason:?}");
                    continue;
                }
            };
            let connection = WatchConnection {
                flow_id: watch.flow_id.clone(),
                file: watch.file_path.clone(),
                stream: Arc::new(stream),
            };
            self.watches
                .insert(watch.flow_id.clone(), connection.clone());
            let queue = self.queue.clone();
            thread::spawn(move || connection.read(queue));
        }
    }
}
