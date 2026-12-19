//! The Claude Harness Nexus: one Matrix behind a mutex, kept whole in a file,
//! the public and the meta signal answered over it. The Nexus makes no string
//! and works on none: it matches on the variants of its contracts. Its
//! effects are of two kinds. The ones that touch the world, the minting of a
//! session's id and the reading of a transcript, are emissions its
//! translator carries out. The ones that begin and end a pane are calls to
//! the Capsule Nexus, by Signal, Nexus to Nexus, as vision translator 0
//! draws it: signal, directly, never a translator. The serving itself is
//! every Nexus's, in `nexus-serving`; how a session's state moves on each
//! event is every Harness Nexus's, in the harness library.
//!
//! A session whose harness is up, that is, which has a pane, has one Follow
//! outstanding: a loop on a thread of its own emits it, applies the events it
//! answers with, and emits it again while the session is kept and its
//! harness is up. Growth is answered at once; each Follow carries the Follow
//! time configured, which bounds only how long a Follow outlasts a session
//! let go: one whose time passes with no growth answers `Quiet`, which
//! changes nothing, so the time is set long. Each loop has an epoch; a Stop,
//! an End, a Resume, a HarnessReset or a List that finds the pane gone makes
//! the loop's epoch stale, and a Follow that answers late is dropped unread,
//! to be read again from the offset kept. A loop whose Follow was refused or
//! went unobserved ends, and the next List, Resume, HarnessReset or
//! Configure of the transcripts follows the session again, while its harness
//! is up; nothing sooner does.
//!
//! A subscriber is told `Subscribed` once, then `Changed` and `Failed`; one
//! that has not taken a session's last `Changed` is given its newest alone,
//! and every `Failed` (`subscribers`).
//!
//! A reset or a Resume is decided, and marked in progress, under the one lock
//! that holds the Matrix, and each of its calls to the Capsule is applied
//! under it against what landed meanwhile: a Stop or an End supersedes it,
//! and a Resume or a HarnessReset finds the harness on its way up. A List
//! applies the Capsule's answer under the lock to the panes that were held
//! when it asked, and leaves a pane started since alone; a Session of the
//! Capsule that refuses or goes unanswered has its sessions told as they
//! were, and the List tells every session. The Matrix is written whole only
//! when it holds what cannot be read again; a row writes no file, and the
//! rows after the offset written are read again when the Nexus starts.

// The contract's own `Answering` returns the `Output` itself as the refusal, and
// the generated trait allows its size; the Nexus's own methods answer in the same
// terms, as they pass a refusal on unchanged.
#![allow(clippy::result_large_err)]

mod subscribers;

pub use subscribers::{ObservedSessions, Subscribers, Told};

use capsule::signal::{Directory, Harness, Known, Model, Pane, Session};
use claude_harness::emission::{
    Emission, Follow_Data, Following_Data, Following_Data_Followed_Data, Minting_Data, Outcome,
};
use claude_harness::matrix::Kept;
use claude_harness::meta::Set;
use claude_harness::signal::{Adopt_Data, Failed_Data, Observed, Output, Start_Data};
use claude_harness::FollowTime;
use claude_harness_nexus_wire::matrix_file::{Matrix, MatrixFile};
use claude_harness_nexus_wire::{ClaudeHarnessNexus, ValidAdmission};
use harness::{Event, Launch, Offset, SessionId, State, Tokens, WorkId};
use loom::ThreadName;
use nexus_exchange::ExchangeError;
use nexus_querying::{ExchangeFollowing, Patience, Querying, QueryingConnection};
use nexus_serving::{
    EmissionLane, Emitting, MetaAnswering, PeerAdmitting, PublicServing, Reply,
    SubscriptionClosing, TransportBounded, Unobserved,
};
use shared_translator::Caller;
use signal::{Frame, FrameCapacity};
use std::collections::HashMap;
use std::convert::Infallible;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The Capsule Nexus's call contract, which the Nexus calls it by.
pub use capsule::signal::{Input as CapsuleInput, Output as CapsuleOutput};

/// The Claude Harness Nexus's four socket paths in its place.
pub type SocketPaths = nexus_serving::SocketPaths<ClaudeHarnessNexus>;

/// One accepted public connection.
pub type AcceptedPublic = nexus_serving::AcceptedPublic<()>;

/// One public connection, served with the Nexus's bodies.
pub type PublicConnection = nexus_serving::PublicConnection<Claude<TranslatorLane, CapsuleLane>>;

/// One meta connection, served with the Nexus's bodies.
pub type MetaConnection = nexus_serving::MetaConnection<Claude<TranslatorLane, CapsuleLane>>;

/// The bounds the public socket is served within: the admission the pair
/// launcher handed the Nexus.
pub struct Bounds {
    pub admission: ValidAdmission,
}

impl TransportBounded for Bounds {
    fn transport_timeout(&self) -> Duration {
        self.admission.deadline
    }

    fn frame_capacity(&self) -> FrameCapacity {
        FrameCapacity::from(self.admission.frame_capacity)
    }
}

/// What carries an emission to its translator and brings its outcome back,
/// or says that it could not.
pub trait Emitter: Send + Sync + 'static {
    fn emit(&self, emission: Emission) -> Result<Outcome, Unobserved>;
}

/// The lane to the paired translator's public socket, within the admission.
pub struct TranslatorLane {
    lane: EmissionLane,
    admission: ValidAdmission,
}

impl TranslatorLane {
    pub fn new(paths: &SocketPaths, admission: ValidAdmission) -> Self {
        Self {
            lane: EmissionLane::from(paths.translator.clone()),
            admission,
        }
    }
}

impl Emitter for TranslatorLane {
    fn emit(&self, emission: Emission) -> Result<Outcome, Unobserved> {
        self.lane.emit::<_, Outcome>(
            &emission,
            self.admission.deadline,
            self.admission.frame_capacity,
        )
    }
}

/// What calls the Capsule Nexus with one of its inputs and brings its output
/// back, or says that it could not.
pub trait Capsuling: Send + Sync + 'static {
    fn call(&self, input: CapsuleInput) -> Result<CapsuleOutput, Unobserved>;
}

/// The Capsule Nexus's public socket, called by Signal: each call is one
/// connection, greeted with the Capsule's contract digest, one query, and its
/// answer read to the exchange's end, within the admission.
pub struct CapsuleLane {
    socket: PathBuf,
    admission: ValidAdmission,
}

impl CapsuleLane {
    pub fn new(socket: PathBuf, admission: ValidAdmission) -> Self {
        Self { socket, admission }
    }
}

impl Capsuling for CapsuleLane {
    /// Nothing was done where the socket cannot be reached, the greeting is
    /// refused or the query cannot be written whole: `Unsubmitted`. Once it
    /// was written, a connection that ends before an answer, or a second one,
    /// is `Unanswered`: the call may have been made.
    fn call(&self, input: CapsuleInput) -> Result<CapsuleOutput, Unobserved> {
        let unsubmitted = |_: ExchangeError| Unobserved::Unsubmitted;
        let stream = UnixStream::connect(&self.socket).map_err(|_| Unobserved::Unsubmitted)?;
        let mut connection = QueryingConnection::<CapsuleInput, CapsuleOutput>::greeted(
            stream,
            Patience::Progress(self.admission.deadline),
            FrameCapacity::from(self.admission.frame_capacity),
        )
        .map_err(unsubmitted)?;
        connection.open(input).map_err(unsubmitted)?;
        let mut answers = Vec::new();
        connection
            .follow(|answer| {
                answers.push(answer);
                Ok::<(), ExchangeError>(())
            })
            .map_err(|_| Unobserved::Unanswered)?;
        match (answers.pop(), answers.is_empty()) {
            (Some(answer), true) => Ok(answer),
            _ => Err(Unobserved::Unanswered),
        }
    }
}

/// One reset or Resume in progress, told apart from any begun after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InProgress(u64);

/// What the Nexus holds, and what it keeps of the loops that follow and the
/// resets and Resumes in progress.
struct Working {
    matrix: Matrix,
    /// The Matrix as its file holds it.
    written: Matrix,
    /// The epoch of the loop that follows each session now.
    loops: HashMap<SessionId, u64>,
    /// The reset or Resume in progress of each session that has one: its
    /// harness is on its way up, and nothing else brings it up meanwhile.
    in_progress: HashMap<SessionId, InProgress>,
    /// The last epoch, or reset or Resume in progress, given: each is newer
    /// than every one before it.
    last_epoch: u64,
}

impl Working {
    fn kept(&self, session: &SessionId) -> Option<&Kept> {
        self.matrix
            .sessions
            .0
            .iter()
            .find(|kept| &kept.observed.session_id == session)
    }

    fn kept_mut(&mut self, session: &SessionId) -> Option<&mut Kept> {
        self.matrix
            .sessions
            .0
            .iter_mut()
            .find(|kept| &kept.observed.session_id == session)
    }

    /// A new epoch for the session's loop, which makes every older one stale.
    fn next_epoch(&mut self, session: &SessionId) -> u64 {
        self.last_epoch += 1;
        self.loops.insert(session.clone(), self.last_epoch);
        self.last_epoch
    }

    fn current(&self, session: &SessionId, epoch: u64) -> bool {
        self.loops.get(session) == Some(&epoch)
    }

    /// A reset or a Resume of the session marked in progress, in place of
    /// none.
    fn begin_progress(&mut self, session: &SessionId) -> InProgress {
        self.last_epoch += 1;
        let progress = InProgress(self.last_epoch);
        self.in_progress.insert(session.clone(), progress);
        progress
    }

    /// Whether the session has a reset or a Resume in progress.
    fn in_progress(&self, session: &SessionId) -> bool {
        self.in_progress.contains_key(session)
    }

    /// Whether it is the session's reset or Resume in progress still: a Stop
    /// or an End supersedes it.
    fn in_progress_still(&self, session: &SessionId, progress: InProgress) -> bool {
        self.in_progress.get(session) == Some(&progress)
    }

    /// In progress no more; whether it was, till now.
    fn end_progress(&mut self, session: &SessionId, progress: InProgress) -> bool {
        let still = self.in_progress_still(session, progress);
        if still {
            self.in_progress.remove(session);
        }
        still
    }

    /// A reset or a Resume in progress superseded, by a Stop or an End: it
    /// goes no further, and closes what it holds. Whether one was in
    /// progress.
    fn supersede(&mut self, session: &SessionId) -> bool {
        self.in_progress.remove(session).is_some()
    }
}

struct Held<Carrying, Calling> {
    working: Mutex<Working>,
    subscribers: Subscribers,
    emitter: Carrying,
    capsule: Calling,
    matrix_file: MatrixFile,
    bounds: Arc<Bounds>,
}

/// The Claude Harness Nexus, shared by the accepting threads, every
/// connection and the loops that follow.
pub struct Claude<Carrying, Calling> {
    held: Arc<Held<Carrying, Calling>>,
}

impl<Carrying, Calling> Clone for Claude<Carrying, Calling> {
    fn clone(&self) -> Self {
        Self {
            held: Arc::clone(&self.held),
        }
    }
}

/// The outcome an emission was answered with, as the one its kind carries.
trait Outcomed: Sized {
    fn outcomed(outcome: Outcome) -> Option<Self>;
}

macro_rules! outcomed {
    ($($data:ident => $variant:ident),* $(,)?) => {$(
        impl Outcomed for $data {
            fn outcomed(outcome: Outcome) -> Option<Self> {
                match outcome {
                    Outcome::$variant(outcomed) => Some(outcomed),
                    _ => None,
                }
            }
        }
    )*};
}

outcomed! {
    Minting_Data => Minting,
    Following_Data => Following,
}

/// What a loop does after it has applied what a Follow answered.
enum Next {
    Again,
    Done,
}

/// Where a session is, and on what: what a call for it carries.
struct Placed {
    thread_name: ThreadName,
    model: Model,
    directory: Directory,
}

impl Placed {
    fn of(kept: &Kept) -> Self {
        Self {
            thread_name: kept.observed.thread_name.clone(),
            model: kept.observed.model.clone(),
            directory: kept.directory.clone(),
        }
    }
}

/// A reset decided on and marked in progress: the pane it closes, and what
/// the Start that resumes the session carries.
struct Resetting {
    session: SessionId,
    pane: Pane,
    placed: Placed,
    reset: InProgress,
}

/// Why a reset did not bring the harness up again: the first refusal, which
/// a HarnessReset carried out at once answers.
#[derive(Debug)]
enum ResetFailed {
    /// Its Close was refused or went unobserved: the harness is not reset,
    /// and its pane is kept.
    Unclosed(Output),
    /// Its Start was refused or went unobserved: its harness stays down, its
    /// pane `None`, which `Changed` told.
    Unstarted(Output),
}

impl ResetFailed {
    fn output(self) -> Output {
        match self {
            Self::Unclosed(output) | Self::Unstarted(output) => output,
        }
    }
}

/// What brings a session's harness up while it is marked in progress.
#[derive(Clone, Copy, Debug)]
enum Raising {
    /// A HarnessReset: its pane closed, and another started.
    Reset,
    /// A Resume: a pane started for a session that had none.
    Resume,
}

impl std::fmt::Display for Raising {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reset => write!(formatter, "the reset"),
            Self::Resume => write!(formatter, "the Resume"),
        }
    }
}

/// What a reset or a Resume drops, reported as it is dropped.
enum Dropped {
    /// A reset kept for the session's next Rested, which failed there.
    Failed(ResetFailed),
    /// A Stop or an End landed while it was in progress: it goes no further.
    Superseded,
    /// A pane a superseded reset or Resume started, closed again.
    Reclosed(Pane),
    /// A pane a superseded reset was closing, or a superseded reset or
    /// Resume started, whose Close was refused or went unobserved: it may
    /// still run, and no session is kept in it.
    Stray(Pane, Output),
}

impl std::fmt::Display for Dropped {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed(failed) => write!(formatter, "it was kept, and failed: {failed:?}"),
            Self::Superseded => write!(
                formatter,
                "a Stop or an End landed while it was in progress: it goes no further"
            ),
            Self::Reclosed(pane) => write!(formatter, "the pane it started, {pane:?}, is closed"),
            Self::Stray(pane, output) => write!(
                formatter,
                "the pane {pane:?} was not closed ({output:?}): it may still run, and no session is kept in it"
            ),
        }
    }
}

impl<Carrying: Emitter, Calling: Capsuling> Claude<Carrying, Calling> {
    pub fn new(
        matrix: Matrix,
        matrix_file: MatrixFile,
        emitter: Carrying,
        capsule: Calling,
        admission: ValidAdmission,
    ) -> Self {
        let sessions = ObservedSessions(
            matrix
                .sessions
                .0
                .iter()
                .map(|kept| kept.observed.clone())
                .collect(),
        );
        Self {
            held: Arc::new(Held {
                working: Mutex::new(Working {
                    written: matrix.clone(),
                    matrix,
                    loops: HashMap::new(),
                    in_progress: HashMap::new(),
                    last_epoch: 0,
                }),
                subscribers: Subscribers::of(sessions),
                emitter,
                capsule,
                matrix_file,
                bounds: Arc::new(Bounds { admission }),
            }),
        }
    }

    /// Reads again the rows of every session the Matrix keeps, from the
    /// offset written: what a row told was not written, so it is read again,
    /// to the same state. A session whose harness is up is followed on; one
    /// whose harness is down is followed once, as an adopted one without a
    /// pane is, and rests.
    pub fn begin(&self) {
        let mut working = self.working();
        let kept: Vec<SessionId> = working
            .matrix
            .sessions
            .0
            .iter()
            .map(|kept| kept.observed.session_id.clone())
            .collect();
        for session in kept {
            self.follow(&mut working, &session);
        }
    }

    /// The bounds its public socket is served within.
    pub fn bounds(&self) -> Arc<Bounds> {
        Arc::clone(&self.held.bounds)
    }

    fn working(&self) -> MutexGuard<'_, Working> {
        self.held
            .working
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn every(working: &Working) -> Vec<Observed> {
        working
            .matrix
            .sessions
            .0
            .iter()
            .map(|kept| kept.observed.clone())
            .collect()
    }

    /// Each session that has a pane, and its pane.
    fn panes_held(working: &Working) -> Vec<(SessionId, Pane)> {
        working
            .matrix
            .sessions
            .0
            .iter()
            .filter_map(|kept| {
                kept.observed
                    .pane_option
                    .clone()
                    .map(|pane| (kept.observed.session_id.clone(), pane))
            })
            .collect()
    }

    /// The Matrix kept whole where it lives, beside and then renamed, as it
    /// then is, where it holds what cannot be read again: a session kept or
    /// kept no more, its harness up or down, a reset kept or done. What the
    /// rows tell, a session's state, tokens, work in flight and offset, is
    /// written with the next of those. A Matrix that cannot be written is
    /// reported, and the Nexus goes on with it as it is held, to write it at
    /// the next change.
    fn keep(&self, working: &mut Working) {
        if !working.matrix.changed_beyond_rows(&working.written) {
            return;
        }
        match self.held.matrix_file.write(&working.matrix) {
            Ok(()) => working.written = working.matrix.clone(),
            Err(error) => eprintln!("Claude Harness Nexus could not keep its Matrix: {error}"),
        }
    }

    /// What a reset or a Resume dropped, on standard error.
    fn reported(session: &SessionId, raising: Raising, dropped: Dropped) {
        eprintln!(
            "Claude Harness Nexus, {raising} of {}: {dropped}",
            session.0
        );
    }

    fn publish(&self, observed: Observed) {
        self.held.subscribers.tell(Told::Changed(observed));
    }

    /// One emission's outcome, as its own kind, or the output that tells it
    /// was not observed.
    fn emitted<Kind: Outcomed>(&self, emission: Emission) -> Result<Kind, Output> {
        match self.held.emitter.emit(emission) {
            Ok(outcome) => {
                Kind::outcomed(outcome).ok_or(Output::Unobserved(Unobserved::Unanswered))
            }
            Err(unobserved) => Err(Output::Unobserved(unobserved)),
        }
    }

    /// One call to the Capsule, its output, or the output that tells it was
    /// not observed. A Capsule that was not observed itself is not observed
    /// here.
    fn called(&self, input: CapsuleInput) -> Result<CapsuleOutput, Output> {
        match self.held.capsule.call(input) {
            Ok(CapsuleOutput::Unobserved(unobserved)) | Err(unobserved) => {
                Err(Output::Unobserved(unobserved))
            }
            Ok(output) => Ok(output),
        }
    }

    /// A pane started, in the Session configured now, for the session, the
    /// way it is begun or resumed.
    fn pane_started(
        &self,
        session_id: &SessionId,
        launch: fn(SessionId) -> Launch,
        placed: &Placed,
    ) -> Result<Pane, Output> {
        let session = self.working().matrix.configuration.session.clone();
        let start = capsule::signal::Start_Data {
            session,
            thread_name: placed.thread_name.clone(),
            harness: Harness::Claude,
            model: placed.model.clone(),
            directory: placed.directory.clone(),
            launch_option: Some(launch(session_id.clone())),
        };
        match self.called(CapsuleInput::Start(start))? {
            CapsuleOutput::Started(pane) => Ok(pane),
            CapsuleOutput::Unstarted(code) => Err(Output::Refused(code)),
            CapsuleOutput::Unlaunchable => Err(Output::Unlaunchable),
            _ => Err(Output::Unobserved(Unobserved::Unanswered)),
        }
    }

    /// A pane closed.
    fn pane_closed(&self, pane: Pane) -> Result<(), Output> {
        match self.called(CapsuleInput::Close(pane))? {
            CapsuleOutput::Closed => Ok(()),
            CapsuleOutput::Unclosed(code) => Err(Output::Refused(code)),
            _ => Err(Output::Unobserved(Unobserved::Unanswered)),
        }
    }

    /// The panes a Session of the Capsule lists.
    fn panes_listed(&self, session: Session) -> Result<Vec<Known>, Output> {
        match self.called(CapsuleInput::List(session))? {
            CapsuleOutput::Listed(known) => Ok(known),
            CapsuleOutput::Unlisted(code) => Err(Output::Refused(code)),
            _ => Err(Output::Unobserved(Unobserved::Unanswered)),
        }
    }

    /// A Follow outstanding for the session, on a thread of its own, in place
    /// of any that is.
    fn follow(&self, working: &mut Working, session: &SessionId) {
        let epoch = working.next_epoch(session);
        let claude = self.clone();
        let session = session.clone();
        std::thread::spawn(move || claude.following(session, epoch));
    }

    /// Its Follow is outstanding no more: a Follow that answers late is
    /// dropped.
    fn unfollow(working: &mut Working, session: &SessionId) {
        working.loops.remove(session);
    }

    /// The session followed again where its harness is up and its loop has
    /// ended: on an input or a configuration that concerns it, never on the
    /// loop's own end, so a Follow refused again waits for the next one.
    fn refollowed(&self, working: &mut Working, session: &SessionId) {
        let up = working
            .kept(session)
            .is_some_and(|kept| kept.observed.pane_option.is_some());
        if up && !working.loops.contains_key(session) {
            self.follow(working, session);
        }
    }

    /// The session's Follow, emitted with the Follow time configured now,
    /// and again while the session is kept, its harness is up and its epoch
    /// is the current one. A Follow that is quiet changes nothing. A Follow
    /// that is refused or unobserved ends the loop; `refollowed` sets it
    /// going again.
    fn following(self, session: SessionId, epoch: u64) {
        loop {
            let follow = {
                let working = self.working();
                let Some(kept) = working.kept(&session) else {
                    return;
                };
                if !working.current(&session, epoch) {
                    return;
                }
                Follow_Data {
                    transcripts: working.matrix.configuration.transcripts.clone(),
                    session_id: session.clone(),
                    offset: kept.offset,
                    milliseconds: working.matrix.configuration.milliseconds,
                }
            };
            let followed = match self.emitted::<Following_Data>(Emission::Follow(follow)) {
                Ok(Following_Data::Followed(followed)) => followed,
                Ok(Following_Data::Quiet) => match self.goes_on(&session, epoch) {
                    Next::Again => continue,
                    Next::Done => return,
                },
                refused => {
                    let mut working = self.working();
                    if working.current(&session, epoch) {
                        Self::unfollow(&mut working, &session);
                    }
                    eprintln!(
                        "Claude Harness Nexus follows {} no more: {:?}",
                        session.0,
                        refused.err()
                    );
                    return;
                }
            };
            match self.followed(&session, epoch, followed) {
                Next::Again => {}
                Next::Done => return,
            }
        }
    }

    /// Whether the loop goes on, after a Follow whose time passed with no
    /// growth, which changes nothing, or after a reset it began: while its
    /// epoch is current and the session's harness is up. One whose harness
    /// is down, adopted so or gone down meanwhile, is followed no more.
    fn goes_on(&self, session: &SessionId, epoch: u64) -> Next {
        let mut working = self.working();
        if !working.current(session, epoch) {
            return Next::Done;
        }
        let up = working
            .kept(session)
            .is_some_and(|kept| kept.observed.pane_option.is_some());
        if up {
            Next::Again
        } else {
            Self::unfollow(&mut working, session);
            Next::Done
        }
    }

    /// What a Follow answered, applied to the session: each event moves its
    /// state and its tokens, and each change is told to subscribers, as each
    /// failure is. A session whose
    /// harness is down has rested; a session whose reset waited for its next
    /// Rested has it now.
    fn followed(
        &self,
        session: &SessionId,
        epoch: u64,
        followed: Following_Data_Followed_Data,
    ) -> Next {
        let mut working = self.working();
        if !working.current(session, epoch) {
            return Next::Done;
        }
        let Some(kept) = working.kept_mut(session) else {
            return Next::Done;
        };
        let mut told = Vec::new();
        for event in &followed.event_vector {
            let before = kept.observed.clone();
            kept.observed.state = kept.observed.state.after(event, &mut kept.work_id_vector);
            if let Event::ContextSize(tokens) = event {
                kept.observed.tokens = *tokens;
            }
            if kept.observed != before {
                told.push(Told::Changed(kept.observed.clone()));
            }
            if let Event::Failed(failure) = event {
                told.push(Told::Failed(Failed_Data {
                    session_id: session.clone(),
                    failure: failure.clone(),
                }));
            }
        }
        kept.offset = followed.offset;
        if kept.observed.pane_option.is_none() {
            let before = kept.observed.clone();
            kept.observed.state = kept.observed.state.down(&mut kept.work_id_vector);
            if kept.observed != before {
                told.push(Told::Changed(kept.observed.clone()));
            }
        }
        let up = kept.observed.pane_option.is_some();
        let resettable = kept.observed.state.resettable();
        let waiting = working
            .matrix
            .resets
            .0
            .iter()
            .position(|waiting| waiting == session);
        // Its reset is decided, and marked in progress, under the lock that
        // read its Rested.
        let due = match (up, resettable, waiting) {
            (true, true, Some(index)) => {
                working.matrix.resets.0.remove(index);
                Self::reset_begun(&mut working, session)
            }
            _ => None,
        };
        if !up {
            Self::unfollow(&mut working, session);
        }
        self.keep(&mut working);
        for told in told {
            self.held.subscribers.tell(told);
        }
        drop(working);
        match (due, up) {
            (Some(resetting), _) => {
                // It has no caller: what it drops is reported. A reset that
                // brought a pane up began a loop of its own, and one that left
                // none ended this one: either way this loop ends. One whose
                // Close failed leaves the pane, and this loop, as they were:
                // it goes on following the session while its harness is up.
                if let Err(failed) = self.reset(resetting) {
                    Self::reported(session, Raising::Reset, Dropped::Failed(failed));
                }
                self.goes_on(session, epoch)
            }
            (None, true) => Next::Again,
            (None, false) => Next::Done,
        }
    }

    /// A reset of the session decided on, under the lock, and marked in
    /// progress; none where it is not kept or has no pane.
    fn reset_begun(working: &mut Working, session: &SessionId) -> Option<Resetting> {
        let kept = working.kept(session)?;
        let pane = kept.observed.pane_option.clone()?;
        let placed = Placed::of(kept);
        let reset = working.begin_progress(session);
        Some(Resetting {
            session: session.clone(),
            pane,
            placed,
            reset,
        })
    }

    /// The harness of a session taken down and brought up again on the same
    /// session, its tools loaded anew: its pane closed, and another started,
    /// resuming it. Between them it has no pane. Each call is made without
    /// the lock, and what it answered is applied under it, against what
    /// landed meanwhile: a reset a Stop or an End superseded goes no further,
    /// closes the pane it started, and reports what it drops.
    fn reset(&self, resetting: Resetting) -> Result<(), ResetFailed> {
        let Resetting {
            session,
            pane,
            placed,
            reset,
        } = resetting;
        let closed = self.pane_closed(pane.clone());
        {
            let mut working = self.working();
            if !working.in_progress_still(&session, reset) {
                drop(working);
                Self::reported(&session, Raising::Reset, Dropped::Superseded);
                if let Err(output) = closed {
                    Self::reported(&session, Raising::Reset, Dropped::Stray(pane, output));
                }
                return Ok(());
            }
            if let Err(output) = closed {
                working.end_progress(&session, reset);
                return Err(ResetFailed::Unclosed(output));
            }
            self.paneless(&mut working, &session);
            self.keep(&mut working);
        }
        let started = self.pane_started(&session, Launch::Resume, &placed);
        self.raised(&session, Raising::Reset, reset, started)
            .map_err(ResetFailed::Unstarted)
    }

    /// What the Start of a reset or a Resume answered, applied under the lock
    /// against what landed meanwhile. Where it is in progress still, the pane
    /// it started is the session's, followed anew, and a refusal is its
    /// answer. Where a Stop or an End superseded it, it goes no further: the
    /// pane it started is closed again, and what it drops is reported.
    fn raised(
        &self,
        session: &SessionId,
        raising: Raising,
        progress: InProgress,
        started: Result<Pane, Output>,
    ) -> Result<(), Output> {
        let mut working = self.working();
        let still = working.end_progress(session, progress);
        match (still, started) {
            (true, Ok(pane)) => {
                self.paned(&mut working, session, pane);
                self.keep(&mut working);
                Ok(())
            }
            (true, Err(output)) => Err(output),
            (false, Ok(pane)) => {
                drop(working);
                Self::reported(session, raising, Dropped::Superseded);
                match self.pane_closed(pane.clone()) {
                    Ok(()) => Self::reported(session, raising, Dropped::Reclosed(pane)),
                    Err(output) => Self::reported(session, raising, Dropped::Stray(pane, output)),
                }
                Ok(())
            }
            (false, Err(_)) => {
                drop(working);
                Self::reported(session, raising, Dropped::Superseded);
                Ok(())
            }
        }
    }

    /// The session with no pane: its harness is down, it has rested, and it is
    /// followed no more.
    fn paneless(&self, working: &mut Working, session: &SessionId) {
        Self::unfollow(working, session);
        let Some(kept) = working.kept_mut(session) else {
            return;
        };
        let before = kept.observed.clone();
        kept.observed.state = kept.observed.state.down(&mut kept.work_id_vector);
        kept.observed.pane_option = None;
        let after = kept.observed.clone();
        if after != before {
            self.publish(after);
        }
    }

    /// The session in a pane, followed from the offset kept, its Follow
    /// emitted anew.
    fn paned(&self, working: &mut Working, session: &SessionId, pane: Pane) {
        let Some(kept) = working.kept_mut(session) else {
            return;
        };
        let before = kept.observed.clone();
        kept.observed.pane_option = Some(pane);
        let after = kept.observed.clone();
        self.follow(working, session);
        if after != before {
            self.publish(after);
        }
    }

    /// A session that joins the Matrix, in place of the one of its id that was
    /// kept, followed from its start; its joining is published.
    fn joined(&self, working: &mut Working, observed: Observed, directory: Directory) {
        let session = observed.session_id.clone();
        working
            .matrix
            .sessions
            .0
            .retain(|kept| kept.observed.session_id != session);
        working.matrix.sessions.0.push(Kept {
            observed: observed.clone(),
            directory,
            offset: Offset(0),
            work_id_vector: Vec::<WorkId>::new(),
        });
        self.follow(working, &session);
        self.keep(working);
        self.publish(observed);
    }
}

/// The public signal: each input is its calls, in order, and the first
/// refusal is its answer. A Stop and an End change the Matrix whatever the
/// Close answers.
impl<Carrying: Emitter, Calling: Capsuling> claude_harness::signal::Answering
    for Claude<Carrying, Calling>
{
    fn start(&self, start: &Start_Data) -> Result<SessionId, Output> {
        let session = match self.emitted(Emission::Mint)? {
            Minting_Data::Minted(session) => session,
            Minting_Data::Unminted(code) => return Err(Output::Refused(code)),
        };
        let placed = Placed {
            thread_name: start.thread_name.clone(),
            model: start.model.clone(),
            directory: start.directory.clone(),
        };
        let pane = self.pane_started(&session, Launch::Begin, &placed)?;
        let observed = Observed {
            session_id: session.clone(),
            thread_name: start.thread_name.clone(),
            model: start.model.clone(),
            state: State::Dry,
            tokens: Tokens(0),
            pane_option: Some(pane),
        };
        let mut working = self.working();
        self.joined(&mut working, observed, start.directory.clone());
        Ok(session)
    }

    fn adopt(&self, adopt: &Adopt_Data) -> Result<(), Output> {
        let observed = Observed {
            session_id: adopt.session_id.clone(),
            thread_name: adopt.thread_name.clone(),
            model: adopt.model.clone(),
            state: State::Dry,
            tokens: Tokens(0),
            pane_option: adopt.pane_option.clone(),
        };
        let mut working = self.working();
        self.joined(&mut working, observed, adopt.directory.clone());
        Ok(())
    }

    /// Its pane becomes `None`, under the lock, before the Close and whatever
    /// it answers; a Close that was refused or went unobserved is still the
    /// answer. A reset or a Resume in progress is superseded: it closes the
    /// pane it is closing or has started, and nothing more is closed here.
    fn stop(&self, session: &SessionId) -> Result<(), Output> {
        let closing = {
            let mut working = self.working();
            let pane = working
                .kept(session)
                .ok_or(Output::Unknown)?
                .observed
                .pane_option
                .clone();
            let superseded = working.supersede(session);
            working.matrix.resets.0.retain(|waiting| waiting != session);
            self.paneless(&mut working, session);
            self.keep(&mut working);
            pane.filter(|_| !superseded)
        };
        closing.map_or(Ok(()), |pane| self.pane_closed(pane))
    }

    /// A session that has a pane is up already: nothing is started for it,
    /// and a Follow of it that ended is emitted again. One whose reset or
    /// Resume is in progress is on its way up: nothing is started for it
    /// either. Otherwise its Resume is marked in progress under the lock
    /// that decides it, its pane started without the lock, and what the
    /// Start answered applied under it: a Stop or an End that landed
    /// meanwhile supersedes it, and the pane it started is closed again.
    fn resume(&self, session: &SessionId) -> Result<(), Output> {
        let (placed, progress) = {
            let mut working = self.working();
            let kept = working.kept(session).ok_or(Output::Unknown)?;
            let up = kept.observed.pane_option.is_some();
            let placed = Placed::of(kept);
            if working.in_progress(session) {
                return Ok(());
            }
            if up {
                self.refollowed(&mut working, session);
                return Ok(());
            }
            (placed, working.begin_progress(session))
        };
        let started = self.pane_started(session, Launch::Resume, &placed);
        self.raised(session, Raising::Resume, progress, started)
    }

    /// Decided under the lock: a session Rested or Dry is reset at once and
    /// answered when it is done; one that is neither is kept for its next
    /// Rested and answered at once. A session without a pane, or whose reset
    /// or Resume is in progress, has nothing done.
    fn harness_reset(&self, session: &SessionId) -> Result<(), Output> {
        let resetting = {
            let mut working = self.working();
            let kept = working.kept(session).ok_or(Output::Unknown)?;
            let up = kept.observed.pane_option.is_some();
            let resettable = kept.observed.state.resettable();
            if !up || working.in_progress(session) {
                return Ok(());
            }
            if resettable {
                Self::reset_begun(&mut working, session)
            } else {
                if !working.matrix.resets.0.contains(session) {
                    working.matrix.resets.0.push(session.clone());
                }
                // Its next Rested is read by its Follow: one that ended is
                // emitted again.
                self.refollowed(&mut working, session);
                self.keep(&mut working);
                None
            }
        };
        resetting.map_or(Ok(()), |resetting| {
            self.reset(resetting).map_err(ResetFailed::output)
        })
    }

    /// The session leaves `Sessions`, under the lock, before the Close and
    /// whatever it answers; a Close that was refused or went unobserved is
    /// still the answer. A reset or a Resume in progress is superseded: it
    /// closes the pane it is closing or has started, and nothing more is
    /// closed here.
    fn end(&self, session: &SessionId) -> Result<(), Output> {
        let closing = {
            let mut working = self.working();
            let position = working
                .matrix
                .sessions
                .0
                .iter()
                .position(|kept| &kept.observed.session_id == session)
                .ok_or(Output::Unknown)?;
            let superseded = working.supersede(session);
            let mut ended = working.matrix.sessions.0.remove(position).observed;
            let pane = ended.pane_option.take();
            ended.state = State::Ended;
            self.publish(ended);
            working.matrix.resets.0.retain(|waiting| waiting != session);
            Self::unfollow(&mut working, session);
            self.keep(&mut working);
            pane.filter(|_| !superseded)
        };
        closing.map_or(Ok(()), |pane| self.pane_closed(pane))
    }

    /// The Capsule is asked for the panes of the Session configured now and of
    /// each Session a pane kept is in, and each Session answers for its own
    /// panes alone. Its answer is applied under the lock against what changed
    /// since it was asked: a session whose pane a Session that answered no
    /// longer lists, and which held that pane when it was asked, has none; a
    /// pane started since, by a Resume or a reset, is left as it is. A
    /// Session that refuses, or gives no answer, has its sessions told as
    /// they were, and the List tells every session kept. Each session whose
    /// harness is up after it, and whose Follow ended, is followed again.
    fn list(&self) -> Result<Vec<Observed>, Output> {
        let (sessions, asked) = {
            let working = self.working();
            let asked = Self::panes_held(&working);
            let mut sessions = vec![working.matrix.configuration.session.clone()];
            for (_, pane) in &asked {
                if !sessions.contains(&pane.session) {
                    sessions.push(pane.session.clone());
                }
            }
            (sessions, asked)
        };
        let mut answered: Vec<Session> = Vec::new();
        let mut listed: Vec<Pane> = Vec::new();
        for session in sessions {
            match self.panes_listed(session.clone()) {
                Ok(known) => {
                    listed.extend(known.into_iter().map(|known| known.pane));
                    answered.push(session);
                }
                Err(output) => eprintln!(
                    "Claude Harness Nexus: the Capsule did not list the panes of the Session {} ({output:?}): its sessions are told as they were",
                    session.0
                ),
            }
        }
        let mut working = self.working();
        for held in Self::panes_held(&working) {
            let (session, pane) = &held;
            let unlisted = answered.contains(&pane.session) && !listed.contains(pane);
            if unlisted && asked.contains(&held) {
                self.paneless(&mut working, session);
            }
        }
        for (session, _) in Self::panes_held(&working) {
            self.refollowed(&mut working, &session);
        }
        self.keep(&mut working);
        Ok(Self::every(&working))
    }

    /// A subscription is answered with a stream, which the public serving
    /// opens; asked for once, it is every session as it is now.
    fn subscribe(&self) -> Result<Vec<Observed>, Output> {
        Ok(Self::every(&self.working()))
    }
}

/// The meta signal: a Configure changes the Matrix and keeps it whole where
/// it lives, under the one lock. A Matrix that cannot be written is
/// `Unconfigured`, and nothing changes, in the file or in memory. New
/// transcripts are followed: each session up whose Follow ended is followed
/// again. A new Follow time is read into the next Follow of each session; one
/// of zero or less is not kept: it is `Unconfigured`, and nothing changes.
impl<Carrying: Emitter, Calling: Capsuling> claude_harness::meta::Answering
    for Claude<Carrying, Calling>
{
    fn configure(&self, set: &Set) -> Result<Set, claude_harness::meta::Output> {
        if let Set::FollowTime(milliseconds) = set {
            if !milliseconds.is_kept() {
                eprintln!(
                    "Claude Harness Nexus does not keep a Follow time of {} or less: nothing changes",
                    milliseconds.0
                );
                return Err(claude_harness::meta::Output::Unconfigured);
            }
        }
        let mut working = self.working();
        let mut configured = working.matrix.clone();
        match set {
            Set::Transcripts(transcripts) => {
                configured.configuration.transcripts = transcripts.clone()
            }
            Set::Session(session) => configured.configuration.session = session.clone(),
            Set::FollowTime(milliseconds) => configured.configuration.milliseconds = *milliseconds,
        }
        if configured.changed_beyond_rows(&working.written) {
            if let Err(error) = self.held.matrix_file.write(&configured) {
                eprintln!("Claude Harness Nexus could not keep its configuration: {error}");
                return Err(claude_harness::meta::Output::Unconfigured);
            }
            working.written = configured.clone();
        }
        working.matrix = configured;
        if let Set::Transcripts(_) = set {
            let sessions: Vec<SessionId> = working
                .matrix
                .sessions
                .0
                .iter()
                .map(|kept| kept.observed.session_id.clone())
                .collect();
            for session in sessions {
                self.refollowed(&mut working, &session);
            }
        }
        Ok(set.clone())
    }
}

impl<Carrying: Emitter, Calling: Capsuling> MetaAnswering for Claude<Carrying, Calling> {
    type Component = ClaudeHarnessNexus;
    type Query = claude_harness::meta::Input;
    type Response = claude_harness::meta::Output;
    type State = Infallible;
    type Change = Infallible;

    fn answer(&self, query: Self::Query) -> Reply<Self::Response, Infallible, Infallible> {
        Reply::Once(claude_harness::meta::Answerable::answer(&query, self))
    }

    fn subscribed(frame: Frame<Infallible, Infallible>) -> Self::Response {
        match frame {
            Frame::Opened(never) | Frame::Lagged(never) => match never {},
            Frame::Changed(never) => match never {},
        }
    }
}

/// The public socket keeps nobody out: the translator and a caller that
/// reaches the socket directly each have the one authority there is.
impl<Carrying: Emitter, Calling: Capsuling> PeerAdmitting for Claude<Carrying, Calling> {
    type Authority = ();

    fn translator() {}

    fn peer(&self, _caller: &Caller) {}
}

impl<Carrying: Emitter, Calling: Capsuling> PublicServing for Claude<Carrying, Calling> {
    type Component = ClaudeHarnessNexus;
    type Query = claude_harness::signal::Input;
    type Response = Output;
    type Output = Output;
    type State = ObservedSessions;
    type Change = Told;
    type Configuration = Bounds;
    type Authority = ();
    type Grant = ();
    type Input = claude_harness::signal::Input;

    fn configuration(&self) -> Option<Arc<Bounds>> {
        Some(Arc::clone(&self.held.bounds))
    }

    fn admitted(
        &self,
        _authority: &(),
        _caller: &Caller,
        query: claude_harness::signal::Input,
    ) -> Option<((), claude_harness::signal::Input)> {
        Some(((), query))
    }

    /// A Subscribe is answered with the stream of the sessions, every other
    /// input once.
    fn answer(
        &self,
        _grant: (),
        input: claude_harness::signal::Input,
        _configuration: Arc<Bounds>,
    ) -> Reply<Output, ObservedSessions, Told> {
        match input {
            claude_harness::signal::Input::Subscribe => {
                Reply::Subscribed(self.held.subscribers.open())
            }
            other => Reply::Once(claude_harness::signal::Answerable::answer(&other, self)),
        }
    }

    fn carried(&self, _grant: &(), _closing: &Arc<SubscriptionClosing>) -> bool {
        true
    }

    fn answered(output: Output) -> Output {
        output
    }

    /// The first frame is `Subscribed`, once; each change is `Changed` and
    /// each failure `Failed`. The subscribers never hand a subscriber the
    /// whole state anew: a `Lagged` frame is never made, and would be told
    /// as the state it carries.
    fn subscribed(frame: Frame<ObservedSessions, Told>) -> Output {
        match frame {
            Frame::Opened(sessions) | Frame::Lagged(sessions) => Output::Subscribed(sessions.0),
            Frame::Changed(Told::Changed(observed)) => Output::Changed(observed),
            Frame::Changed(Told::Failed(failed)) => Output::Failed(failed),
        }
    }
}
