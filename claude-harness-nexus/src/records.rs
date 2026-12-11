//! The existing on-disk Records shape. A change becomes visible to readers
//! only after the complete archive, including the watch offset, is replaced.
use std::fs::File;
use std::io::{self, BufReader};
use std::path::PathBuf;

use claude_harness_library::{
    Hook, HookClient, Hooks, Install_Data, Offset, RECORDS_VERSION, ReadFrom, RowCount, Set,
    Source, Watch,
};
use flow::FlowId;
use harness::{Event, Flow, Identifiable, Observable, Observed, State, Tokens, Transitionable};
use nexus::Subscribable;
use signal_harness::Changed;
use transport::{Framed, Place, Placed};

#[derive(Clone, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct Records {
    observed_vector: Vec<Observed>,
    pub watch_vector: Vec<Watch>,
    hooks: Hooks,
    hook_client_option: Option<HookClient>,
    pub row_count_option: Option<RowCount>,
}

impl Default for Records {
    fn default() -> Self {
        Self {
            observed_vector: vec![],
            watch_vector: vec![],
            hooks: Hooks(vec![]),
            hook_client_option: None,
            row_count_option: None,
        }
    }
}

impl Subscribable for Records {
    type State = Vec<Observed>;
    type Change = Changed;
    fn state(&self) -> Self::State {
        self.observed_vector.clone()
    }
}

pub struct Memory {
    pub records: Records,
    file: PathBuf,
}

impl Memory {
    pub fn open(place: &Place) -> io::Result<Self> {
        let file = place.path(Placed::Memory(RECORDS_VERSION));
        let records = match File::open(&file) {
            Ok(opened) => Records::read_from(&mut BufReader::new(opened))?.unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Records::default(),
            Err(error) => return Err(error),
        };
        Ok(Self { records, file })
    }

    pub fn commit<T>(&mut self, apply: impl FnOnce(&mut Records) -> T) -> io::Result<T> {
        let mut records = self.records.clone();
        let result = apply(&mut records);
        let temporary = self.file.with_extension("next");
        records.write_to(&mut File::create(&temporary)?)?;
        std::fs::rename(temporary, &self.file)?;
        self.records = records;
        Ok(result)
    }
}

impl Records {
    pub fn configure(&mut self, set: Set) {
        match set {
            Set::Hooks(hooks) => self.hooks = hooks,
            Set::RemoveHook(name) => self.hooks.0.retain(|held| *held != name),
            Set::HookClient(client) => self.hook_client_option = Some(client),
            Set::RowCount(count) => self.row_count_option = Some(count),
        }
    }

    pub fn installation(&self) -> Option<Install_Data> {
        Some(Install_Data {
            hook_client: self.hook_client_option.clone()?,
            hooks: self.hooks.clone(),
        })
    }

    pub fn report(&mut self, hook: &Hook) -> Vec<Changed> {
        let flow_id = hook.identify();
        if let Hook::SessionStart(start) = hook
            && !self
                .watch_vector
                .iter()
                .any(|w| w.flow_id == flow_id && w.file_path == start.file_path)
        {
            self.watch_vector.retain(|w| w.flow_id != flow_id);
            let read_from = match start.source {
                Source::Startup => ReadFrom::Offset(Offset(0)),
                Source::Resume(_) | Source::Compact => ReadFrom::FileEnd,
            };
            self.watch_vector.push(Watch {
                flow_id: flow_id.clone(),
                file_path: start.file_path.clone(),
                read_from,
            });
        }
        self.observe(&flow_id, hook.events())
    }

    pub fn following(
        &mut self,
        flow_id: &FlowId,
        following: claude_harness_library::Following_Data,
    ) -> Vec<Changed> {
        let Some(watch) = self
            .watch_vector
            .iter_mut()
            .find(|watch| watch.flow_id == *flow_id)
        else {
            return vec![];
        };
        watch.read_from = ReadFrom::Offset(following.offset);
        self.observe(
            flow_id,
            following
                .row_vector
                .into_iter()
                .flat_map(|row| row.events()),
        )
    }

    fn observe(
        &mut self,
        flow_id: &FlowId,
        events: impl IntoIterator<Item = Event>,
    ) -> Vec<Changed> {
        let position = self
            .observed_vector
            .iter()
            .position(|held| held.flow_id == *flow_id)
            .unwrap_or_else(|| {
                self.observed_vector.push(Observed {
                    flow_id: flow_id.clone(),
                    state: State::Dry,
                    tokens: Tokens(0),
                    background_work_vector: vec![],
                });
                self.observed_vector.len() - 1
            });
        let observed = &mut self.observed_vector[position];
        let mut changes = vec![];
        for event in events {
            if matches!(event, Event::TurnEnded)
                && matches!(observed.state, State::Flowing(Flow::Rested | Flow::Waiting))
            {
                continue;
            }
            observed.after(event.clone());
            changes.push(Changed {
                flow_id: flow_id.clone(),
                state: observed.state.clone(),
                event,
            });
        }
        if observed.state == State::Ended {
            self.observed_vector.remove(position);
            self.watch_vector.retain(|watch| watch.flow_id != *flow_id);
        }
        changes
    }
}
