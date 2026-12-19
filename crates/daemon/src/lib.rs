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
//! harness is up. Each Follow carries the Follow time configured: one whose
//! time passes with no growth answers `Quiet`, which changes nothing, so no
//! Follow waits longer than its time on a session whose harness went down.
//! Each loop has an epoch; a Stop, an End, a Resume, a HarnessReset or a List
//! that finds the pane gone makes the loop's epoch stale, and a Follow that
//! answers late is dropped unread, to be read again from the offset kept. A
//! loop whose Follow was refused or went unobserved ends, and the next event
//! that can make following possible again sets it going: a List, a Resume or
//! a HarnessReset of the session while its harness is up, or a Configure of
//! the transcripts.
//!
//! A subscriber is told `Subscribed` once, then `Changed` and `Failed`; one
//! that has not taken a session's last `Changed` is given its newest alone
//! (`subscribers`).
//!
//! A reset is decided, and marked in progress, under the one lock that holds
//! the Matrix, and each of its calls to the Capsule is applied under it
//! against what landed meanwhile: a Stop or an End supersedes it, and a
//! Resume finds the harness on its way up. The Matrix is written whole only
//! when it tells more than how far each transcript was read.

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

/// One reset in progress, told apart from any begun after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResetInProgress(u64);

/// What the Nexus holds, and what it keeps of the loops that follow and the
/// resets in progress.
struct Working {
    matrix: Matrix,
    /// The Matrix as its file holds it.
    written: Matrix,
    /// The epoch of the loop that follows each session now.
    loops: HashMap<SessionId, u64>,
    /// The reset in progress of each session that has one.
    resetting: HashMap<SessionId, ResetInProgress>,
    /// The last epoch, or reset in progress, given: each is newer than every
    /// one before it.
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

    /// A reset of the session marked in progress, in place of none.
    fn begin_reset(&mut self, session: &SessionId) -> ResetInProgress {
        self.last_epoch += 1;
        let reset = ResetInProgress(self.last_epoch);
        self.resetting.insert(session.clone(), reset);
        reset
    }

    /// Whether the reset is the session's reset in progress still: a Stop or
    /// an End supersedes it.
    fn resetting_still(&self, session: &SessionId, reset: ResetInProgress) -> bool {
        self.resetting.get(session) == Some(&reset)
    }

    /// The reset in progress no more; whether it was, till now.
    fn end_reset(&mut self, session: &SessionId, reset: ResetInProgress) -> bool {
        let still = self.resetting_still(session, reset);
        if still {
            self.resetting.remove(session);
        }
        still
    }

    /// A reset in progress superseded, by a Stop or an End: it goes no
    /// further, and closes what it holds. Whether one was in progress.
    fn supersede_reset(&mut self, session: &SessionId) -> bool {
        self.resetting.remove(session).is_some()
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
    reset: ResetInProgress,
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

/// What a reset path drops, reported as it is dropped.
enum ResetDropped {
    /// A reset kept for the session's next Rested, which failed there.
    Failed(ResetFailed),
    /// A Stop or an End landed while it was in progress: it goes no further.
    Superseded,
    /// A pane a superseded reset started, closed again.
    Reclosed(Pane),
    /// A pane a superseded reset was closing, or started, whose Close was
    /// refused or went unobserved: it may still run, and no session is kept
    /// in it.
    Stray(Pane, Output),
}

impl std::fmt::Display for ResetDropped {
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
                    resetting: HashMap::new(),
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

    /// Follows again every session the Matrix keeps up.
    pub fn begin(&self) {
        let mut working = self.working();
        let up: Vec<SessionId> = working
            .matrix
            .sessions
            .0
            .iter()
            .filter(|kept| kept.observed.pane_option.is_some())
            .map(|kept| kept.observed.session_id.clone())
            .collect();
        for session in up {
            self.follow(&mut working, &session);
        }
    }

    /// The bounds its public socket is served within.
    pub fn bounds(&self) -> Arc<Bounds> {
        Arc::clone(&self.held.bounds)
    }

    /// The Matrix the Nexus holds now.
    pub fn matrix(&self) -> Matrix {
        self.working().matrix.clone()
    }

    /// Every session kept, as it is now.
    pub fn observed(&self) -> Vec<Observed> {
        Self::every(&self.working())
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

    /// The Matrix kept whole where it lives, beside and then renamed, where it
    /// tells more than the file does beyond how far each transcript was read:
    /// the offsets are written with the next change of anything else. A
    /// Matrix that cannot be written is reported, and the Nexus goes on with
    /// it as it is held, to write it at the next change.
    fn keep(&self, working: &mut Working) {
        if !working.matrix.changed_beyond_offsets(&working.written) {
            return;
        }
        match self.held.matrix_file.write(&working.matrix) {
            Ok(()) => working.written = working.matrix.clone(),
            Err(error) => eprintln!("Claude Harness Nexus could not keep its Matrix: {error}"),
        }
    }

    /// What a reset path dropped, on standard error.
    fn reported(session: &SessionId, dropped: ResetDropped) {
        eprintln!(
            "Claude Harness Nexus, the reset of {}: {dropped}",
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
                Ok(Following_Data::Quiet) => match self.quiet(&session, epoch) {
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

    /// A Follow whose time passed with no growth: nothing changes, and the
    /// session is followed again only while its harness is up. One whose
    /// harness is down, adopted so or gone down meanwhile, is followed no
    /// more.
    fn quiet(&self, session: &SessionId, epoch: u64) -> Next {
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
                // Its reset, which began a loop of its own where it brought a
                // pane up, is this loop's end. It has no caller: what it
                // drops is reported.
                if let Err(failed) = self.reset(resetting) {
                    Self::reported(session, ResetDropped::Failed(failed));
                }
                Next::Done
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
        let reset = working.begin_reset(session);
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
            if !working.resetting_still(&session, reset) {
                drop(working);
                Self::reported(&session, ResetDropped::Superseded);
                if let Err(output) = closed {
                    Self::reported(&session, ResetDropped::Stray(pane, output));
                }
                return Ok(());
            }
            if let Err(output) = closed {
                working.end_reset(&session, reset);
                return Err(ResetFailed::Unclosed(output));
            }
            self.paneless(&mut working, &session);
            self.keep(&mut working);
        }
        let started = self.pane_started(&session, Launch::Resume, &placed);
        let mut working = self.working();
        let still = working.end_reset(&session, reset);
        match (still, started) {
            (true, Ok(pane)) => {
                self.paned(&mut working, &session, pane);
                self.keep(&mut working);
                Ok(())
            }
            (true, Err(output)) => Err(ResetFailed::Unstarted(output)),
            (false, Ok(pane)) => {
                drop(working);
                Self::reported(&session, ResetDropped::Superseded);
                match self.pane_closed(pane.clone()) {
                    Ok(()) => Self::reported(&session, ResetDropped::Reclosed(pane)),
                    Err(output) => Self::reported(&session, ResetDropped::Stray(pane, output)),
                }
                Ok(())
            }
            (false, Err(_)) => {
                drop(working);
                Self::reported(&session, ResetDropped::Superseded);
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
    /// answer. A reset in progress is superseded: it closes the pane it is
    /// closing or has started, and nothing more is closed here.
    fn stop(&self, session: &SessionId) -> Result<(), Output> {
        let closing = {
            let mut working = self.working();
            let pane = working
                .kept(session)
                .ok_or(Output::Unknown)?
                .observed
                .pane_option
                .clone();
            let superseded = working.supersede_reset(session);
            working.matrix.resets.0.retain(|waiting| waiting != session);
            self.paneless(&mut working, session);
            self.keep(&mut working);
            pane.filter(|_| !superseded)
        };
        closing.map_or(Ok(()), |pane| self.pane_closed(pane))
    }

    /// A session that has a pane is up already: nothing is started for it,
    /// and a Follow of it that ended is emitted again. One whose reset is in
    /// progress is on its way up: nothing is started for it either.
    fn resume(&self, session: &SessionId) -> Result<(), Output> {
        let placed = {
            let mut working = self.working();
            let kept = working.kept(session).ok_or(Output::Unknown)?;
            let up = kept.observed.pane_option.is_some();
            let placed = Placed::of(kept);
            if working.resetting.contains_key(session) {
                return Ok(());
            }
            if up {
                self.refollowed(&mut working, session);
                return Ok(());
            }
            placed
        };
        let pane = self.pane_started(session, Launch::Resume, &placed)?;
        let mut working = self.working();
        self.paned(&mut working, session, pane);
        self.keep(&mut working);
        Ok(())
    }

    /// Decided under the lock: a session Rested or Dry is reset at once and
    /// answered when it is done; one that is neither is kept for its next
    /// Rested and answered at once. A session without a pane, or whose reset
    /// is in progress, has nothing done.
    fn harness_reset(&self, session: &SessionId) -> Result<(), Output> {
        let resetting = {
            let mut working = self.working();
            let kept = working.kept(session).ok_or(Output::Unknown)?;
            let up = kept.observed.pane_option.is_some();
            let resettable = kept.observed.state.resettable();
            if !up || working.resetting.contains_key(session) {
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
    /// still the answer. A reset in progress is superseded: it closes the
    /// pane it is closing or has started, and nothing more is closed here.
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
            let superseded = working.supersede_reset(session);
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
    /// each Session a pane kept is in. A session whose pane it no longer
    /// lists has none; one whose pane it lists, and whose Follow ended, is
    /// followed again.
    fn list(&self) -> Result<Vec<Observed>, Output> {
        let sessions: Vec<Session> = {
            let working = self.working();
            let mut sessions = vec![working.matrix.configuration.session.clone()];
            for kept in &working.matrix.sessions.0 {
                if let Some(pane) = &kept.observed.pane_option {
                    if !sessions.contains(&pane.session) {
                        sessions.push(pane.session.clone());
                    }
                }
            }
            sessions
        };
        let mut listed: Vec<Pane> = Vec::new();
        for session in sessions {
            listed.extend(
                self.panes_listed(session)?
                    .into_iter()
                    .map(|known| known.pane),
            );
        }
        let mut working = self.working();
        let held: Vec<(SessionId, Pane)> = working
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
            .collect();
        for (session, pane) in held {
            if !listed.contains(&pane) {
                self.paneless(&mut working, &session);
            } else {
                self.refollowed(&mut working, &session);
            }
        }
        self.keep(&mut working);
        Ok(Self::every(&working))
    }

    /// A subscription is answered with a stream, which the public serving
    /// opens; asked for once, it is every session as it is now.
    fn subscribe(&self) -> Result<Vec<Observed>, Output> {
        Ok(self.observed())
    }
}

/// The meta signal: a Configure changes the Matrix and keeps it whole where
/// it lives, under the one lock. A Matrix that cannot be written is
/// `Unconfigured`, and nothing changes, in the file or in memory. New
/// transcripts are followed: each session up whose Follow ended is followed
/// again. A new Follow time is read into the next Follow of each session.
impl<Carrying: Emitter, Calling: Capsuling> claude_harness::meta::Answering
    for Claude<Carrying, Calling>
{
    fn configure(&self, set: &Set) -> Result<Set, claude_harness::meta::Output> {
        let mut working = self.working();
        let mut configured = working.matrix.clone();
        match set {
            Set::Transcripts(transcripts) => {
                configured.configuration.transcripts = transcripts.clone()
            }
            Set::Session(session) => configured.configuration.session = session.clone(),
            Set::FollowTime(milliseconds) => configured.configuration.milliseconds = *milliseconds,
        }
        if configured.changed_beyond_offsets(&working.written) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use capsule::signal::{Milliseconds, PaneId, QuintupleEffort};
    use claude_harness::matrix::Configuration;
    use claude_harness::signal::{Answerable, Input};
    use harness::{Flow, Transcripts};
    use loom::{Aspect, Domain, Faculty};
    use std::collections::VecDeque;
    use std::sync::mpsc::{channel, Receiver, Sender};

    /// An emitter that answers from a script and keeps what it was asked. A
    /// Follow is answered when the test sends its answer, and a Follow whose
    /// sender is gone is unobserved.
    struct Emitting {
        asked: Mutex<Vec<Emission>>,
        mints: Mutex<VecDeque<Result<Outcome, Unobserved>>>,
        follows: Mutex<Receiver<Following_Data>>,
    }

    impl Emitter for Arc<Emitting> {
        fn emit(&self, emission: Emission) -> Result<Outcome, Unobserved> {
            self.asked.lock().unwrap().push(emission.clone());
            if let Emission::Follow(_) = emission {
                let follows = self.follows.lock().unwrap();
                return match follows.recv() {
                    Ok(followed) => Ok(Outcome::Following(followed)),
                    Err(_) => Err(Unobserved::Unanswered),
                };
            }
            self.mints
                .lock()
                .unwrap()
                .pop_front()
                .expect("an answer was scripted for each Mint")
        }
    }

    impl Emitting {
        fn follows(&self) -> Vec<Follow_Data> {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .filter_map(|emission| match emission {
                    Emission::Follow(follow) => Some(follow.clone()),
                    _ => None,
                })
                .collect()
        }

        fn mints(&self) -> usize {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .filter(|emission| matches!(emission, Emission::Mint))
                .count()
        }
    }

    /// A Capsule that answers from a script and keeps what it was asked. The
    /// call held, by its place among the calls, waits to be let go before it
    /// is answered.
    struct Capsule {
        asked: Mutex<Vec<CapsuleInput>>,
        answers: Mutex<VecDeque<Result<CapsuleOutput, Unobserved>>>,
        held: Mutex<Option<(usize, Receiver<()>)>>,
    }

    impl Capsuling for Arc<Capsule> {
        fn call(&self, input: CapsuleInput) -> Result<CapsuleOutput, Unobserved> {
            let place = {
                let mut asked = self.asked.lock().unwrap();
                asked.push(input);
                asked.len() - 1
            };
            let gate = {
                let mut held = self.held.lock().unwrap();
                match held.take() {
                    Some((at, gate)) if at == place => Some(gate),
                    other => {
                        *held = other;
                        None
                    }
                }
            };
            if let Some(gate) = gate {
                let _ = gate.recv();
            }
            self.answers
                .lock()
                .unwrap()
                .pop_front()
                .expect("an answer was scripted for each call to the Capsule")
        }
    }

    impl Capsule {
        fn asked(&self) -> Vec<CapsuleInput> {
            self.asked.lock().unwrap().clone()
        }

        /// The call at this place among the calls held until what is
        /// returned is sent to, or dropped.
        fn hold(&self, place: usize) -> Sender<()> {
            let (release, gate) = channel();
            *self.held.lock().unwrap() = Some((place, gate));
            release
        }
    }

    struct Fixture {
        claude: Claude<Arc<Emitting>, Arc<Capsule>>,
        emitting: Arc<Emitting>,
        capsule: Arc<Capsule>,
        followed: Sender<Following_Data>,
        state: std::path::PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.state);
        }
    }

    fn admission() -> ValidAdmission {
        ValidAdmission {
            deadline: Duration::from_secs(1),
            frame_capacity: 1 << 20,
            retry_delay: Duration::from_millis(5),
        }
    }

    fn configuration() -> Configuration {
        Configuration {
            transcripts: Transcripts("/projects".into()),
            session: Session("main".into()),
            milliseconds: Milliseconds(60_000),
        }
    }

    fn pane(number: &str) -> Pane {
        Pane {
            session: Session("main".into()),
            pane_id: PaneId(number.into()),
        }
    }

    fn thread_name() -> ThreadName {
        ThreadName {
            domain: Domain("Test".into()),
            aspect: Aspect::Spiritual(Faculty("Design".into())),
        }
    }

    fn opus() -> Model {
        Model::Opus(QuintupleEffort::High)
    }

    fn session(id: &str) -> SessionId {
        SessionId(id.into())
    }

    fn start() -> Start_Data {
        Start_Data {
            thread_name: thread_name(),
            model: opus(),
            directory: Directory("/work".into()),
        }
    }

    fn minted(id: &str) -> Result<Outcome, Unobserved> {
        Ok(Outcome::Minting(Minting_Data::Minted(session(id))))
    }

    fn started(number: &str) -> Result<CapsuleOutput, Unobserved> {
        Ok(CapsuleOutput::Started(pane(number)))
    }

    fn closed() -> Result<CapsuleOutput, Unobserved> {
        Ok(CapsuleOutput::Closed)
    }

    /// The Capsule's Start, as this Nexus is to make it for the session.
    fn capsule_start(launch: Launch, directory: &str) -> CapsuleInput {
        CapsuleInput::Start(capsule::signal::Start_Data {
            session: Session("main".into()),
            thread_name: thread_name(),
            harness: Harness::Claude,
            model: opus(),
            directory: Directory(directory.into()),
            launch_option: Some(launch),
        })
    }

    fn events(events: Vec<Event>, offset: i64) -> Following_Data {
        Following_Data::Followed(Following_Data_Followed_Data {
            event_vector: events,
            offset: Offset(offset),
        })
    }

    fn fixture_over(
        label: &str,
        matrix: Option<Matrix>,
        mints: Vec<Result<Outcome, Unobserved>>,
        answers: Vec<Result<CapsuleOutput, Unobserved>>,
    ) -> Fixture {
        let state =
            std::env::temp_dir().join(format!("claude-daemon-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        std::fs::create_dir_all(&state).expect("a state directory");
        let (followed, follows) = channel();
        let emitting = Arc::new(Emitting {
            asked: Mutex::new(Vec::new()),
            mints: Mutex::new(mints.into()),
            follows: Mutex::new(follows),
        });
        let capsule = Arc::new(Capsule {
            asked: Mutex::new(Vec::new()),
            answers: Mutex::new(answers.into()),
            held: Mutex::new(None),
        });
        let claude = Claude::new(
            matrix.unwrap_or_else(|| Matrix::of(configuration())),
            MatrixFile::in_state(&state),
            Arc::clone(&emitting),
            Arc::clone(&capsule),
            admission(),
        );
        Fixture {
            claude,
            emitting,
            capsule,
            followed,
            state,
        }
    }

    fn fixture(
        label: &str,
        mints: Vec<Result<Outcome, Unobserved>>,
        answers: Vec<Result<CapsuleOutput, Unobserved>>,
    ) -> Fixture {
        fixture_over(label, None, mints, answers)
    }

    /// Waits until what the loops do on their own threads has been done.
    fn eventually(what: &str, condition: impl Fn() -> bool) {
        for _ in 0..400 {
            if condition() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it never came to pass: {what}");
    }

    fn state_of(fixture: &Fixture, id: &str) -> Option<State> {
        fixture
            .claude
            .observed()
            .into_iter()
            .find(|observed| observed.session_id == session(id))
            .map(|observed| observed.state)
    }

    fn pane_of(fixture: &Fixture, id: &str) -> Option<Pane> {
        fixture
            .claude
            .observed()
            .into_iter()
            .find(|observed| observed.session_id == session(id))
            .and_then(|observed| observed.pane_option)
    }

    /// A session kept up, its Follow outstanding: a Start answered, in pane 3.
    fn started_fixture(
        label: &str,
        mut answers: Vec<Result<CapsuleOutput, Unobserved>>,
    ) -> Fixture {
        answers.insert(0, started("3"));
        let fixture = fixture(label, vec![minted("s1")], answers);
        assert_eq!(
            Input::Start(start()).answer(&fixture.claude),
            Output::Started(session("s1"))
        );
        eventually("the first Follow", || fixture.emitting.follows().len() == 1);
        fixture
    }

    #[test]
    fn start_mints_a_session_starts_its_pane_with_begin_then_follows_from_the_start() {
        let fixture = started_fixture("start", vec![]);
        assert_eq!(fixture.emitting.asked.lock().unwrap()[0], Emission::Mint);
        // The Capsule's Start: the Session configured, the thread's name, the
        // model with its effort, the directory, Claude, and Begin.
        assert_eq!(
            fixture.capsule.asked(),
            vec![capsule_start(Launch::Begin(session("s1")), "/work")]
        );
        assert_eq!(
            fixture.emitting.follows(),
            vec![Follow_Data {
                transcripts: Transcripts("/projects".into()),
                session_id: session("s1"),
                offset: Offset(0),
                milliseconds: Milliseconds(60_000),
            }]
        );
        assert_eq!(
            fixture.claude.observed(),
            vec![Observed {
                session_id: session("s1"),
                thread_name: thread_name(),
                model: opus(),
                state: State::Dry,
                tokens: Tokens(0),
                pane_option: Some(pane("3")),
            }]
        );
        // The Matrix is kept whole where it lives, before the answer.
        let kept = MatrixFile::in_state(&fixture.state)
            .read()
            .expect("the file");
        assert_eq!(kept, fixture.claude.matrix());
        assert_eq!(kept.sessions.0[0].directory, Directory("/work".into()));
    }

    #[test]
    fn a_start_that_ends_in_no_pane_keeps_nothing_and_follows_nothing() {
        for (answer, expected) in [
            (Ok(CapsuleOutput::Unstarted(1)), Output::Refused(1)),
            (Ok(CapsuleOutput::Unlaunchable), Output::Unlaunchable),
            (
                Ok(CapsuleOutput::Unobserved(Unobserved::Unanswered)),
                Output::Unobserved(Unobserved::Unanswered),
            ),
            (
                Err(Unobserved::Unsubmitted),
                Output::Unobserved(Unobserved::Unsubmitted),
            ),
            (
                Ok(CapsuleOutput::Closed),
                Output::Unobserved(Unobserved::Unanswered),
            ),
        ] {
            let fixture = fixture("refused-start", vec![minted("s1")], vec![answer]);
            assert_eq!(Input::Start(start()).answer(&fixture.claude), expected);
            assert!(fixture.claude.observed().is_empty());
            assert!(fixture.emitting.follows().is_empty());
        }
    }

    #[test]
    fn a_mint_that_failed_or_went_unobserved_starts_no_pane() {
        let fixture = fixture(
            "unminted",
            vec![
                Ok(Outcome::Minting(Minting_Data::Unminted(11))),
                Err(Unobserved::Unanswered),
            ],
            vec![],
        );
        assert_eq!(
            Input::Start(start()).answer(&fixture.claude),
            Output::Refused(11)
        );
        assert_eq!(
            Input::Start(start()).answer(&fixture.claude),
            Output::Unobserved(Unobserved::Unanswered)
        );
        assert_eq!(fixture.emitting.mints(), 2);
        assert!(fixture.capsule.asked().is_empty());
    }

    #[test]
    fn adopt_with_its_pane_follows_from_the_start_and_keeps_it_up() {
        let fixture = fixture("adopt", vec![], vec![]);
        let adopted = Input::Adopt(Adopt_Data {
            session_id: session("old"),
            thread_name: thread_name(),
            model: opus(),
            directory: Directory("/work".into()),
            pane_option: Some(pane("7")),
        })
        .answer(&fixture.claude);
        assert_eq!(adopted, Output::Adopted);
        eventually("its Follow", || fixture.emitting.follows().len() == 1);
        assert_eq!(fixture.emitting.follows()[0].offset, Offset(0));
        assert!(fixture.capsule.asked().is_empty());
        assert_eq!(pane_of(&fixture, "old"), Some(pane("7")));
        fixture
            .followed
            .send(events(
                vec![Event::PromptSubmitted, Event::ContextSize(Tokens(84_210))],
                900,
            ))
            .unwrap();
        eventually("its state read", || {
            state_of(&fixture, "old") == Some(State::Flowing(Flow::Working))
        });
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        assert_eq!(fixture.emitting.follows()[1].offset, Offset(900));
    }

    #[test]
    fn adopt_without_a_pane_reads_its_transcript_once_and_it_rests() {
        let fixture = fixture("adopt-down", vec![], vec![]);
        Input::Adopt(Adopt_Data {
            session_id: session("old"),
            thread_name: thread_name(),
            model: opus(),
            directory: Directory("/work".into()),
            pane_option: None,
        })
        .answer(&fixture.claude);
        eventually("its Follow", || fixture.emitting.follows().len() == 1);
        assert_eq!(fixture.emitting.follows()[0].offset, Offset(0));
        assert_eq!(pane_of(&fixture, "old"), None);
        // Its transcript is read, and its state with it: a session that
        // worked and ended its turn, whose harness is down, is Rested.
        fixture
            .followed
            .send(events(
                vec![
                    Event::PromptSubmitted,
                    Event::ContextSize(Tokens(131_540)),
                    Event::TurnEnded,
                ],
                900,
            ))
            .unwrap();
        eventually("its state read", || {
            state_of(&fixture, "old") == Some(State::Flowing(Flow::Rested))
        });
        assert_eq!(fixture.claude.observed()[0].tokens, Tokens(131_540));
        assert_eq!(fixture.claude.matrix().sessions.0[0].offset, Offset(900));
        // The harness is down: it is followed no more.
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(fixture.emitting.follows().len(), 1);
    }

    #[test]
    fn adopt_without_a_pane_whose_follow_is_quiet_is_followed_no_more() {
        let fixture = fixture("adopt-quiet", vec![], vec![]);
        Input::Adopt(Adopt_Data {
            session_id: session("old"),
            thread_name: thread_name(),
            model: opus(),
            directory: Directory("/work".into()),
            pane_option: None,
        })
        .answer(&fixture.claude);
        eventually("its Follow", || fixture.emitting.follows().len() == 1);
        fixture.followed.send(Following_Data::Quiet).unwrap();
        eventually("its loop ended", || {
            !fixture.claude.working().loops.contains_key(&session("old"))
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(fixture.emitting.follows().len(), 1);
        assert_eq!(state_of(&fixture, "old"), Some(State::Dry));
    }

    #[test]
    fn every_input_that_names_a_session_not_kept_is_unknown() {
        let fixture = fixture("unknown", vec![], vec![]);
        let nobody = session("nobody");
        for input in [
            Input::Stop(nobody.clone()),
            Input::Resume(nobody.clone()),
            Input::HarnessReset(nobody.clone()),
            Input::End(nobody),
        ] {
            assert_eq!(input.answer(&fixture.claude), Output::Unknown, "{input:?}");
        }
        assert!(fixture.capsule.asked().is_empty());
    }

    #[test]
    fn each_event_the_transcript_tells_moves_the_state_and_the_tokens_and_the_offset_is_kept() {
        let fixture = started_fixture("events", vec![]);
        fixture
            .followed
            .send(events(
                vec![Event::PromptSubmitted, Event::ContextSize(Tokens(48_210))],
                120,
            ))
            .unwrap();
        eventually("working", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Working))
        });
        assert_eq!(fixture.claude.observed()[0].tokens, Tokens(48_210));
        // The next Follow is from the offset that was kept.
        eventually("the second Follow", || {
            fixture.emitting.follows().len() == 2
        });
        assert_eq!(fixture.emitting.follows()[1].offset, Offset(120));
        fixture
            .followed
            .send(events(vec![Event::TurnEnded], 200))
            .unwrap();
        eventually("rested", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Rested))
        });
        eventually("the third Follow", || fixture.emitting.follows().len() == 3);
        assert_eq!(fixture.emitting.follows()[2].offset, Offset(200));
        assert_eq!(
            MatrixFile::in_state(&fixture.state)
                .read()
                .unwrap()
                .sessions
                .0[0]
                .offset,
            Offset(200)
        );
    }

    #[test]
    fn work_in_flight_is_kept_with_the_session() {
        let fixture = started_fixture("work", vec![]);
        fixture
            .followed
            .send(events(
                vec![
                    Event::PromptSubmitted,
                    Event::WorkStarted(WorkId("b1".into())),
                    Event::TurnEnded,
                ],
                10,
            ))
            .unwrap();
        eventually("waiting", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Waiting))
        });
        assert_eq!(
            fixture.claude.matrix().sessions.0[0].work_id_vector,
            vec![WorkId("b1".into())]
        );
    }

    #[test]
    fn stop_closes_its_pane_and_the_session_is_without_one_and_rests() {
        let fixture = started_fixture("stop", vec![closed()]);
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 10))
            .unwrap();
        eventually("working", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Working))
        });
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        assert_eq!(
            Input::Stop(session("s1")).answer(&fixture.claude),
            Output::Stopped
        );
        assert_eq!(fixture.capsule.asked()[1], CapsuleInput::Close(pane("3")));
        assert_eq!(pane_of(&fixture, "s1"), None);
        assert_eq!(state_of(&fixture, "s1"), Some(State::Flowing(Flow::Rested)));
        // The Follow that was outstanding answers late, and is dropped
        // unread: what it told is read again from the offset kept.
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 99))
            .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(state_of(&fixture, "s1"), Some(State::Flowing(Flow::Rested)));
        assert_eq!(fixture.claude.matrix().sessions.0[0].offset, Offset(10));
        assert_eq!(fixture.emitting.follows().len(), 2);
        // A session without a pane has none to close.
        assert_eq!(
            Input::Stop(session("s1")).answer(&fixture.claude),
            Output::Stopped
        );
        assert_eq!(fixture.capsule.asked().len(), 2);
    }

    /// Each way a Close can fail, and the answer a Stop or an End gives it.
    fn unclosed() -> Vec<(Result<CapsuleOutput, Unobserved>, Output)> {
        vec![
            (Ok(CapsuleOutput::Unclosed(2)), Output::Refused(2)),
            (
                Ok(CapsuleOutput::Unobserved(Unobserved::Unanswered)),
                Output::Unobserved(Unobserved::Unanswered),
            ),
            (
                Err(Unobserved::Unsubmitted),
                Output::Unobserved(Unobserved::Unsubmitted),
            ),
        ]
    }

    #[test]
    fn a_stop_whose_close_fails_is_answered_so_and_the_pane_is_dropped_still() {
        for (answer, expected) in unclosed() {
            let fixture = started_fixture("stop-unclosed", vec![answer]);
            assert_eq!(Input::Stop(session("s1")).answer(&fixture.claude), expected);
            assert_eq!(fixture.capsule.asked()[1], CapsuleInput::Close(pane("3")));
            assert_eq!(pane_of(&fixture, "s1"), None);
            assert!(!fixture.claude.working().loops.contains_key(&session("s1")));
            assert_eq!(
                MatrixFile::in_state(&fixture.state).read().unwrap(),
                fixture.claude.matrix()
            );
            // Without a pane it is stopped, and closes nothing.
            assert_eq!(
                Input::Stop(session("s1")).answer(&fixture.claude),
                Output::Stopped
            );
            assert_eq!(fixture.capsule.asked().len(), 2);
        }
    }

    #[test]
    fn an_end_whose_close_fails_is_answered_so_and_the_session_leaves_still() {
        for (answer, expected) in unclosed() {
            let fixture = started_fixture("end-unclosed", vec![answer]);
            assert_eq!(Input::End(session("s1")).answer(&fixture.claude), expected);
            assert_eq!(fixture.capsule.asked()[1], CapsuleInput::Close(pane("3")));
            assert!(fixture.claude.observed().is_empty());
            assert!(MatrixFile::in_state(&fixture.state)
                .read()
                .unwrap()
                .sessions
                .0
                .is_empty());
            assert_eq!(
                Input::End(session("s1")).answer(&fixture.claude),
                Output::Unknown
            );
        }
    }

    #[test]
    fn resume_starts_a_pane_with_resume_on_the_session_as_kept_and_follows_from_the_offset() {
        let fixture = started_fixture("resume", vec![closed(), started("5")]);
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 10))
            .unwrap();
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        Input::Stop(session("s1")).answer(&fixture.claude);
        fixture.followed.send(events(vec![], 10)).unwrap();
        assert_eq!(
            Input::Resume(session("s1")).answer(&fixture.claude),
            Output::Resumed
        );
        // The thread's name, the model with its effort and the directory are
        // the session's own, as kept.
        assert_eq!(
            fixture.capsule.asked()[2],
            capsule_start(Launch::Resume(session("s1")), "/work")
        );
        assert_eq!(pane_of(&fixture, "s1"), Some(pane("5")));
        eventually("the Follow after it", || {
            fixture.emitting.follows().len() == 3
        });
        assert_eq!(fixture.emitting.follows()[2].offset, Offset(10));
        // A session that is up has nothing started for it.
        assert_eq!(
            Input::Resume(session("s1")).answer(&fixture.claude),
            Output::Resumed
        );
        assert_eq!(fixture.capsule.asked().len(), 3);
    }

    #[test]
    fn a_resume_the_capsule_refuses_leaves_the_session_without_a_pane() {
        let fixture = started_fixture(
            "resume-refused",
            vec![closed(), Ok(CapsuleOutput::Unstarted(9))],
        );
        Input::Stop(session("s1")).answer(&fixture.claude);
        assert_eq!(
            Input::Resume(session("s1")).answer(&fixture.claude),
            Output::Refused(9)
        );
        assert_eq!(pane_of(&fixture, "s1"), None);
    }

    #[test]
    fn a_harness_reset_of_a_session_that_rests_is_done_at_once() {
        let fixture = started_fixture("reset-now", vec![closed(), started("4")]);
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Reset
        );
        let asked = fixture.capsule.asked();
        assert_eq!(asked.len(), 3);
        assert_eq!(asked[1], CapsuleInput::Close(pane("3")));
        assert_eq!(
            asked[2],
            capsule_start(Launch::Resume(session("s1")), "/work")
        );
        assert!(fixture.claude.matrix().resets.0.is_empty());
        assert_eq!(pane_of(&fixture, "s1"), Some(pane("4")));
        // Its new pane is followed again, from the offset kept.
        eventually("the Follow after it", || {
            fixture.emitting.follows().len() == 2
        });
        assert_eq!(fixture.emitting.follows()[1].offset, Offset(0));
    }

    #[test]
    fn a_harness_reset_of_a_session_that_works_waits_for_its_next_rested() {
        let fixture = started_fixture("reset-later", vec![closed(), started("4")]);
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 10))
            .unwrap();
        eventually("working", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Working))
        });
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Reset
        );
        assert_eq!(fixture.capsule.asked().len(), 1);
        assert_eq!(fixture.claude.matrix().resets.0, vec![session("s1")]);
        // The wait is kept where the Matrix is.
        assert_eq!(
            MatrixFile::in_state(&fixture.state)
                .read()
                .unwrap()
                .resets
                .0,
            vec![session("s1")]
        );
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        fixture
            .followed
            .send(events(vec![Event::TurnEnded], 20))
            .unwrap();
        eventually("the reset", || fixture.capsule.asked().len() == 3);
        let asked = fixture.capsule.asked();
        assert_eq!(asked[1], CapsuleInput::Close(pane("3")));
        assert_eq!(
            asked[2],
            capsule_start(Launch::Resume(session("s1")), "/work")
        );
        eventually("the new pane", || {
            pane_of(&fixture, "s1") == Some(pane("4"))
        });
        assert!(fixture.claude.matrix().resets.0.is_empty());
        // Then it is followed again, from where it was read to.
        eventually("the Follow after it", || {
            fixture.emitting.follows().len() == 3
        });
        assert_eq!(fixture.emitting.follows()[2].offset, Offset(20));
    }

    #[test]
    fn a_deferred_reset_the_capsule_finds_unlaunchable_leaves_no_pane_which_changed_tells() {
        use futures_util::StreamExt;
        let fixture = started_fixture(
            "reset-later-unlaunchable",
            vec![closed(), Ok(CapsuleOutput::Unlaunchable)],
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let Reply::Subscribed(mut stream) = PublicServing::answer(
            &fixture.claude,
            (),
            Input::Subscribe,
            fixture.claude.bounds(),
        ) else {
            panic!("a stream");
        };
        let mut next = || {
            let frame = runtime
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(2), stream.next()).await
                })
                .expect("a frame in time")
                .expect("a frame");
            <Claude<Arc<Emitting>, Arc<Capsule>> as PublicServing>::subscribed(frame)
        };
        let Output::Subscribed(_) = next() else {
            panic!("opened");
        };
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 10))
            .unwrap();
        eventually("working", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Working))
        });
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Reset
        );
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        fixture
            .followed
            .send(events(vec![Event::TurnEnded], 20))
            .unwrap();
        eventually("the reset tried", || fixture.capsule.asked().len() == 3);
        eventually("no pane", || pane_of(&fixture, "s1").is_none());
        assert!(fixture.claude.matrix().resets.0.is_empty());
        assert!(fixture.claude.working().resetting.is_empty());
        // Working, then Rested, then its harness down: a subscriber that
        // took none of them is given the last alone, and no Failed.
        let down = match next() {
            Output::Changed(down) => down,
            other => panic!("a change: {other:?}"),
        };
        assert_eq!(down.pane_option, None);
        assert_eq!(down.state, State::Flowing(Flow::Rested));
    }

    #[test]
    fn a_harness_reset_of_a_session_without_a_pane_does_nothing() {
        let fixture = fixture("reset-down", vec![], vec![]);
        Input::Adopt(Adopt_Data {
            session_id: session("old"),
            thread_name: thread_name(),
            model: opus(),
            directory: Directory("/work".into()),
            pane_option: None,
        })
        .answer(&fixture.claude);
        assert_eq!(
            Input::HarnessReset(session("old")).answer(&fixture.claude),
            Output::Reset
        );
        assert!(fixture.capsule.asked().is_empty());
        assert!(fixture.claude.matrix().resets.0.is_empty());
    }

    #[test]
    fn a_harness_reset_the_capsule_refuses_is_refused_and_one_that_lost_its_start_leaves_no_pane() {
        let fixture = started_fixture(
            "reset-refused",
            vec![
                Ok(CapsuleOutput::Unclosed(4)),
                closed(),
                Ok(CapsuleOutput::Unstarted(8)),
            ],
        );
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Refused(4)
        );
        assert_eq!(pane_of(&fixture, "s1"), Some(pane("3")));
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Refused(8)
        );
        assert_eq!(pane_of(&fixture, "s1"), None);
    }

    /// A HarnessReset of s1, which rests, carried out at once on a thread of
    /// its own: its answer is returned when it is done.
    fn resetting(fixture: &Fixture) -> std::thread::JoinHandle<Output> {
        let claude = fixture.claude.clone();
        std::thread::spawn(move || Input::HarnessReset(session("s1")).answer(&claude))
    }

    #[test]
    fn a_stop_or_an_end_that_lands_while_a_reset_closes_supersedes_it_and_nothing_is_started() {
        for (input, answer) in [
            (Input::Stop(session("s1")), Output::Stopped),
            (Input::End(session("s1")), Output::Ended),
        ] {
            let fixture = started_fixture("reset-closing-superseded", vec![closed()]);
            let release = fixture.capsule.hold(1);
            let reset = resetting(&fixture);
            eventually("the reset's Close", || fixture.capsule.asked().len() == 2);
            assert_eq!(input.answer(&fixture.claude), answer);
            // The reset closes the pane it holds: nothing more is closed.
            assert_eq!(fixture.capsule.asked().len(), 2);
            assert_eq!(pane_of(&fixture, "s1"), None);
            release.send(()).unwrap();
            assert_eq!(reset.join().unwrap(), Output::Reset);
            assert_eq!(
                fixture.capsule.asked(),
                vec![
                    capsule_start(Launch::Begin(session("s1")), "/work"),
                    CapsuleInput::Close(pane("3")),
                ]
            );
            assert_eq!(pane_of(&fixture, "s1"), None);
            assert!(fixture.claude.working().resetting.is_empty());
            assert_eq!(
                MatrixFile::in_state(&fixture.state).read().unwrap(),
                fixture.claude.matrix()
            );
        }
    }

    #[test]
    fn a_stop_that_lands_while_a_reset_starts_its_pane_has_that_pane_closed_again() {
        let fixture = started_fixture(
            "reset-starting-superseded",
            vec![closed(), started("4"), closed()],
        );
        let release = fixture.capsule.hold(2);
        let reset = resetting(&fixture);
        eventually("the reset's Start", || fixture.capsule.asked().len() == 3);
        assert_eq!(pane_of(&fixture, "s1"), None);
        assert_eq!(
            Input::Stop(session("s1")).answer(&fixture.claude),
            Output::Stopped
        );
        assert_eq!(fixture.capsule.asked().len(), 3);
        release.send(()).unwrap();
        assert_eq!(reset.join().unwrap(), Output::Reset);
        // The pane the reset started is closed again: the Stop stands.
        assert_eq!(fixture.capsule.asked()[3], CapsuleInput::Close(pane("4")));
        assert_eq!(fixture.capsule.asked().len(), 4);
        assert_eq!(pane_of(&fixture, "s1"), None);
        assert!(fixture.claude.working().resetting.is_empty());
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(fixture.emitting.follows().len(), 1);
    }

    #[test]
    fn a_harness_reset_or_a_resume_that_lands_while_a_reset_is_in_progress_starts_nothing() {
        let fixture = started_fixture("reset-in-progress", vec![closed(), started("4")]);
        let closing = fixture.capsule.hold(1);
        let reset = resetting(&fixture);
        eventually("the reset's Close", || fixture.capsule.asked().len() == 2);
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Reset
        );
        assert_eq!(fixture.capsule.asked().len(), 2);
        assert!(fixture.claude.matrix().resets.0.is_empty());
        let starting = fixture.capsule.hold(2);
        closing.send(()).unwrap();
        eventually("the reset's Start", || fixture.capsule.asked().len() == 3);
        // Between its Close and its Start the session has no pane; a Resume
        // finds its harness on its way up, and starts no second pane.
        assert_eq!(pane_of(&fixture, "s1"), None);
        assert_eq!(
            Input::Resume(session("s1")).answer(&fixture.claude),
            Output::Resumed
        );
        assert_eq!(fixture.capsule.asked().len(), 3);
        starting.send(()).unwrap();
        assert_eq!(reset.join().unwrap(), Output::Reset);
        assert_eq!(fixture.capsule.asked().len(), 3);
        assert_eq!(pane_of(&fixture, "s1"), Some(pane("4")));
        assert!(fixture.claude.working().resetting.is_empty());
    }

    #[test]
    fn rows_that_move_only_the_offset_are_written_with_the_next_change() {
        let fixture = started_fixture("offset-only", vec![]);
        let written = || {
            MatrixFile::in_state(&fixture.state)
                .read()
                .unwrap()
                .sessions
                .0[0]
                .offset
        };
        fixture
            .followed
            .send(events(vec![Event::ContextSize(Tokens(0))], 50))
            .unwrap();
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        // The next Follow reads from where it was read to; the file is not
        // written for that alone.
        assert_eq!(fixture.emitting.follows()[1].offset, Offset(50));
        assert_eq!(fixture.claude.matrix().sessions.0[0].offset, Offset(50));
        assert_eq!(written(), Offset(0));
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 80))
            .unwrap();
        eventually("the Follow after it", || {
            fixture.emitting.follows().len() == 3
        });
        assert_eq!(written(), Offset(80));
        assert_eq!(
            MatrixFile::in_state(&fixture.state).read().unwrap(),
            fixture.claude.matrix()
        );
    }

    #[test]
    fn end_closes_its_pane_and_the_session_is_kept_no_more() {
        let fixture = started_fixture("end", vec![closed()]);
        assert_eq!(
            Input::End(session("s1")).answer(&fixture.claude),
            Output::Ended
        );
        assert_eq!(fixture.capsule.asked()[1], CapsuleInput::Close(pane("3")));
        assert!(fixture.claude.observed().is_empty());
        assert!(MatrixFile::in_state(&fixture.state)
            .read()
            .unwrap()
            .sessions
            .0
            .is_empty());
        assert_eq!(
            Input::Stop(session("s1")).answer(&fixture.claude),
            Output::Unknown
        );
    }

    #[test]
    fn end_of_a_session_without_a_pane_closes_nothing() {
        let fixture = started_fixture("end-down", vec![closed()]);
        Input::Stop(session("s1")).answer(&fixture.claude);
        assert_eq!(
            Input::End(session("s1")).answer(&fixture.claude),
            Output::Ended
        );
        assert_eq!(fixture.capsule.asked().len(), 2);
        assert!(fixture.claude.observed().is_empty());
    }

    fn known(number: &str) -> Known {
        Known {
            pane: pane(number),
            harness: Harness::Claude,
            thread_name_option: Some(thread_name()),
            model_option: Some(opus()),
        }
    }

    #[test]
    fn list_asks_the_capsule_and_a_session_whose_pane_it_no_longer_lists_has_none() {
        let fixture = fixture(
            "list",
            vec![minted("s1"), minted("s2")],
            vec![
                started("3"),
                started("4"),
                Ok(CapsuleOutput::Listed(vec![known("3")])),
                Ok(CapsuleOutput::Listed(vec![known("3"), known("4")])),
            ],
        );
        Input::Start(start()).answer(&fixture.claude);
        Input::Start(start()).answer(&fixture.claude);
        eventually("both Follows", || fixture.emitting.follows().len() == 2);
        let Output::Listed(listed) = Input::List.answer(&fixture.claude) else {
            panic!("a list");
        };
        assert_eq!(
            listed
                .iter()
                .map(|observed| (observed.session_id.0.as_str(), observed.pane_option.clone()))
                .collect::<Vec<_>>(),
            vec![("s1", Some(pane("3"))), ("s2", None)]
        );
        assert_eq!(
            fixture.capsule.asked()[2],
            CapsuleInput::List(Session("main".into()))
        );
        // Its pane is lost: it has rested, and is followed no more.
        assert_eq!(state_of(&fixture, "s2"), Some(State::Dry));
        // The Capsule lists the panes of the Session each pane kept is in, as
        // well as the one configured now.
        let Output::Listed(_) = Input::List.answer(&fixture.claude) else {
            panic!("a list");
        };
        assert_eq!(
            fixture.capsule.asked()[3],
            CapsuleInput::List(Session("main".into()))
        );
        assert_eq!(fixture.capsule.asked().len(), 4);
    }

    #[test]
    fn list_asks_the_session_of_each_pane_kept_beside_the_one_configured() {
        let fixture = fixture(
            "list-sessions",
            vec![],
            vec![
                Ok(CapsuleOutput::Listed(vec![])),
                Ok(CapsuleOutput::Listed(vec![Known {
                    pane: Pane {
                        session: Session("side".into()),
                        pane_id: PaneId("9".into()),
                    },
                    harness: Harness::Claude,
                    thread_name_option: None,
                    model_option: None,
                }])),
            ],
        );
        Input::Adopt(Adopt_Data {
            session_id: session("old"),
            thread_name: thread_name(),
            model: opus(),
            directory: Directory("/work".into()),
            pane_option: Some(Pane {
                session: Session("side".into()),
                pane_id: PaneId("9".into()),
            }),
        })
        .answer(&fixture.claude);
        let Output::Listed(listed) = Input::List.answer(&fixture.claude) else {
            panic!("a list");
        };
        assert_eq!(
            fixture.capsule.asked(),
            vec![
                CapsuleInput::List(Session("main".into())),
                CapsuleInput::List(Session("side".into())),
            ]
        );
        assert_eq!(
            listed[0]
                .pane_option
                .as_ref()
                .map(|pane| pane.pane_id.0.as_str()),
            Some("9")
        );
    }

    #[test]
    fn a_list_the_capsule_refuses_changes_nothing() {
        let fixture = started_fixture(
            "list-refused",
            vec![Ok(CapsuleOutput::Unlisted(9)), Err(Unobserved::Unsubmitted)],
        );
        let before = fixture.claude.observed();
        assert_eq!(Input::List.answer(&fixture.claude), Output::Refused(9));
        assert_eq!(
            Input::List.answer(&fixture.claude),
            Output::Unobserved(Unobserved::Unsubmitted)
        );
        assert_eq!(fixture.claude.observed(), before);
    }

    #[test]
    fn a_follow_that_could_not_be_read_ends_the_loop_and_a_list_sets_it_going_again() {
        let fixture = started_fixture(
            "refollow",
            vec![Ok(CapsuleOutput::Listed(vec![known("3")]))],
        );
        fixture
            .followed
            .send(Following_Data::Unfollowed(2))
            .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(fixture.emitting.follows().len(), 1);
        Input::List.answer(&fixture.claude);
        eventually("its Follow again", || fixture.emitting.follows().len() == 2);
    }

    /// Waits until the session's loop has ended, then that nothing more is
    /// emitted on its own: an ended loop is set going by what comes in, not
    /// by itself.
    fn ended_and_quiet(fixture: &Fixture, follows: usize) {
        fixture
            .followed
            .send(Following_Data::Unfollowed(2))
            .unwrap();
        eventually("its loop ended", || {
            !fixture.claude.working().loops.contains_key(&session("s1"))
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(fixture.emitting.follows().len(), follows);
    }

    #[test]
    fn a_follow_that_ended_is_emitted_again_by_an_input_or_a_configuration_that_concerns_it() {
        let fixture = started_fixture("refollow-input", vec![closed(), started("4")]);
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 10))
            .unwrap();
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        ended_and_quiet(&fixture, 2);
        // A Resume of a session up starts nothing, and follows it again from
        // the offset kept.
        assert_eq!(
            Input::Resume(session("s1")).answer(&fixture.claude),
            Output::Resumed
        );
        eventually("its Follow after the Resume", || {
            fixture.emitting.follows().len() == 3
        });
        assert_eq!(fixture.emitting.follows()[2].offset, Offset(10));
        assert_eq!(fixture.capsule.asked().len(), 1);
        ended_and_quiet(&fixture, 3);
        // New transcripts are followed.
        claude_harness::meta::Answerable::answer(
            &claude_harness::meta::Input::Configure(Set::Transcripts(Transcripts(
                "/elsewhere".into(),
            ))),
            &fixture.claude,
        );
        eventually("its Follow after the Configure", || {
            fixture.emitting.follows().len() == 4
        });
        assert_eq!(
            fixture.emitting.follows()[3].transcripts,
            Transcripts("/elsewhere".into())
        );
        ended_and_quiet(&fixture, 4);
        // A HarnessReset of a session that works waits for its next Rested,
        // which its Follow, emitted again, reads.
        assert_eq!(
            Input::HarnessReset(session("s1")).answer(&fixture.claude),
            Output::Reset
        );
        eventually("its Follow after the HarnessReset", || {
            fixture.emitting.follows().len() == 5
        });
        fixture
            .followed
            .send(events(vec![Event::TurnEnded], 20))
            .unwrap();
        eventually("the reset", || pane_of(&fixture, "s1") == Some(pane("4")));
        assert!(fixture.claude.matrix().resets.0.is_empty());
    }

    #[test]
    fn a_subscription_opens_on_every_session_and_carries_each_change() {
        use futures_util::StreamExt;
        let fixture = started_fixture("subscribe", vec![]);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let Reply::Subscribed(mut stream) = PublicServing::answer(
            &fixture.claude,
            (),
            Input::Subscribe,
            fixture.claude.bounds(),
        ) else {
            panic!("a subscription is a stream");
        };
        let mut next = || {
            let frame = runtime
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(2), stream.next()).await
                })
                .expect("a frame in time")
                .expect("a frame");
            <Claude<Arc<Emitting>, Arc<Capsule>> as PublicServing>::subscribed(frame)
        };
        let Output::Subscribed(opened) = next() else {
            panic!("opened");
        };
        assert_eq!(opened, fixture.claude.observed());
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 5))
            .unwrap();
        let Output::Changed(first) = next() else {
            panic!("a change");
        };
        assert_eq!(first.state, State::Flowing(Flow::Working));
        // Two changes the subscriber has not taken: it is given the newest
        // alone, and nothing more.
        fixture
            .followed
            .send(events(
                vec![Event::ContextSize(Tokens(7)), Event::ContextSize(Tokens(9))],
                9,
            ))
            .unwrap();
        eventually("both changes", || {
            fixture.claude.observed()[0].tokens == Tokens(9)
        });
        let Output::Changed(newest) = next() else {
            panic!("a change");
        };
        assert_eq!(newest.tokens, Tokens(9));
        assert!(runtime
            .block_on(async {
                tokio::time::timeout(Duration::from_millis(100), stream.next()).await
            })
            .is_err());
    }

    #[test]
    fn a_failed_turn_rests_the_session_and_is_told_as_failed_beside_the_change() {
        use futures_util::StreamExt;
        let fixture = started_fixture("failed", vec![]);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let Reply::Subscribed(mut stream) = PublicServing::answer(
            &fixture.claude,
            (),
            Input::Subscribe,
            fixture.claude.bounds(),
        ) else {
            panic!("a stream");
        };
        let mut next = || {
            let frame = runtime
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(2), stream.next()).await
                })
                .expect("a frame in time")
                .expect("a frame");
            <Claude<Arc<Emitting>, Arc<Capsule>> as PublicServing>::subscribed(frame)
        };
        let Output::Subscribed(_) = next() else {
            panic!("opened");
        };
        let failure = harness::Failure("You've hit your weekly limit".into());
        fixture
            .followed
            .send(events(
                vec![Event::PromptSubmitted, Event::Failed(failure.clone())],
                40,
            ))
            .unwrap();
        eventually("rested", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Rested))
        });
        let Output::Changed(rested) = next() else {
            panic!("a change");
        };
        assert_eq!(rested.state, State::Flowing(Flow::Rested));
        assert_eq!(
            next(),
            Output::Failed(Failed_Data {
                session_id: session("s1"),
                failure,
            })
        );
    }

    #[test]
    fn work_in_the_background_holds_a_turn_that_ended_waiting_until_its_end() {
        let fixture = started_fixture("background", vec![]);
        let work = WorkId("b7k2q9".into());
        fixture
            .followed
            .send(events(
                vec![
                    Event::PromptSubmitted,
                    Event::WorkStarted(work.clone()),
                    Event::TurnEnded,
                ],
                30,
            ))
            .unwrap();
        eventually("waiting", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Waiting))
        });
        assert_eq!(
            fixture.claude.matrix().sessions.0[0].work_id_vector,
            vec![work.clone()]
        );
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        fixture
            .followed
            .send(events(vec![Event::WorkEnded(work)], 60))
            .unwrap();
        eventually("rested", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Rested))
        });
        assert!(fixture.claude.matrix().sessions.0[0]
            .work_id_vector
            .is_empty());
    }

    #[test]
    fn a_quiet_follow_changes_nothing_and_is_emitted_again_while_the_harness_is_up() {
        let fixture = started_fixture("quiet", vec![closed()]);
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 12))
            .unwrap();
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        let before = fixture.claude.matrix();
        fixture.followed.send(Following_Data::Quiet).unwrap();
        eventually("the Follow after the quiet one", || {
            fixture.emitting.follows().len() == 3
        });
        assert_eq!(fixture.claude.matrix(), before);
        assert_eq!(fixture.emitting.follows()[2].offset, Offset(12));
        // Its harness goes down while a Follow is outstanding: that Follow,
        // quiet, is the loop's last.
        assert_eq!(
            Input::Stop(session("s1")).answer(&fixture.claude),
            Output::Stopped
        );
        fixture.followed.send(Following_Data::Quiet).unwrap();
        eventually("its loop ended", || {
            !fixture.claude.working().loops.contains_key(&session("s1"))
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(fixture.emitting.follows().len(), 3);
    }

    #[test]
    fn each_follow_carries_the_follow_time_configured_when_it_is_emitted() {
        let fixture = started_fixture("follow-time", vec![]);
        assert_eq!(
            fixture.emitting.follows()[0].milliseconds,
            Milliseconds(60_000)
        );
        assert_eq!(
            claude_harness::meta::Answerable::answer(
                &claude_harness::meta::Input::Configure(Set::FollowTime(Milliseconds(5_000))),
                &fixture.claude,
            ),
            claude_harness::meta::Output::Configured(Set::FollowTime(Milliseconds(5_000)))
        );
        fixture.followed.send(Following_Data::Quiet).unwrap();
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        assert_eq!(
            fixture.emitting.follows()[1].milliseconds,
            Milliseconds(5_000)
        );
        assert_eq!(
            MatrixFile::in_state(&fixture.state)
                .read()
                .unwrap()
                .configuration
                .milliseconds,
            Milliseconds(5_000)
        );
    }

    #[test]
    fn a_session_that_joins_loses_its_pane_and_ends_are_changes_of_a_subscription() {
        use futures_util::StreamExt;
        let fixture = fixture(
            "subscribe-membership",
            vec![minted("s1")],
            vec![started("3"), closed(), closed()],
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let Reply::Subscribed(mut stream) = PublicServing::answer(
            &fixture.claude,
            (),
            Input::Subscribe,
            fixture.claude.bounds(),
        ) else {
            panic!("a stream");
        };
        let mut next = || {
            let frame = runtime
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(2), stream.next()).await
                })
                .expect("a frame in time")
                .expect("a frame");
            <Claude<Arc<Emitting>, Arc<Capsule>> as PublicServing>::subscribed(frame)
        };
        assert_eq!(next(), Output::Subscribed(vec![]));
        Input::Start(start()).answer(&fixture.claude);
        let Output::Changed(joined) = next() else {
            panic!("joined");
        };
        assert_eq!(joined.pane_option, Some(pane("3")));
        Input::Stop(session("s1")).answer(&fixture.claude);
        let Output::Changed(stopped) = next() else {
            panic!("stopped");
        };
        assert_eq!(stopped.pane_option, None);
        Input::End(session("s1")).answer(&fixture.claude);
        let Output::Changed(ended) = next() else {
            panic!("ended");
        };
        assert_eq!(ended.state, State::Ended);
        // The folded state of a subscriber that follows the changes is empty.
        let folded = [joined, stopped, ended]
            .into_iter()
            .map(Told::Changed)
            .fold(ObservedSessions(vec![]), signal::Following::after);
        assert_eq!(folded, ObservedSessions(vec![]));
    }

    #[test]
    fn configure_changes_the_matrix_and_keeps_it_whole() {
        let fixture = fixture("configure", vec![], vec![]);
        let configure = |set: Set| {
            claude_harness::meta::Answerable::answer(
                &claude_harness::meta::Input::Configure(set),
                &fixture.claude,
            )
        };
        assert_eq!(
            configure(Set::Session(Session("side".into()))),
            claude_harness::meta::Output::Configured(Set::Session(Session("side".into())))
        );
        configure(Set::Transcripts(Transcripts(
            "/example/claude/projects".into(),
        )));
        let matrix = fixture.claude.matrix();
        assert_eq!(matrix.configuration.session, Session("side".into()));
        assert_eq!(
            matrix.configuration.transcripts,
            Transcripts("/example/claude/projects".into())
        );
        assert_eq!(MatrixFile::in_state(&fixture.state).read().unwrap(), matrix);
    }

    #[test]
    fn a_configure_whose_matrix_cannot_be_written_is_unconfigured_and_changes_nothing() {
        let fixture = fixture("unconfigured", vec![], vec![]);
        let before = fixture.claude.matrix();
        std::fs::remove_dir_all(&fixture.state).expect("the state directory removed");
        for set in [
            Set::Session(Session("side".into())),
            Set::Transcripts(Transcripts("/elsewhere".into())),
            Set::FollowTime(Milliseconds(1)),
        ] {
            assert_eq!(
                claude_harness::meta::Answerable::answer(
                    &claude_harness::meta::Input::Configure(set),
                    &fixture.claude,
                ),
                claude_harness::meta::Output::Unconfigured
            );
        }
        assert_eq!(fixture.claude.matrix(), before);
        assert!(!MatrixFile::in_state(&fixture.state).exists());
    }

    #[test]
    fn a_pane_is_started_in_the_session_configured_at_the_time() {
        let fixture = fixture("session", vec![minted("s1")], vec![started("3")]);
        claude_harness::meta::Answerable::answer(
            &claude_harness::meta::Input::Configure(Set::Session(Session("side".into()))),
            &fixture.claude,
        );
        Input::Start(start()).answer(&fixture.claude);
        let CapsuleInput::Start(asked) = &fixture.capsule.asked()[0] else {
            panic!("a start");
        };
        assert_eq!(asked.session, Session("side".into()));
    }

    #[test]
    fn a_nexus_that_starts_again_keeps_its_sessions_and_follows_those_that_were_up() {
        let fixture = started_fixture("restart", vec![started("6"), closed()]);
        fixture
            .followed
            .send(events(vec![Event::PromptSubmitted], 33))
            .unwrap();
        eventually("working", || {
            state_of(&fixture, "s1") == Some(State::Flowing(Flow::Working))
        });
        eventually("its next Follow", || fixture.emitting.follows().len() == 2);
        // A second session, whose pane is closed: kept, and not followed.
        fixture
            .emitting
            .mints
            .lock()
            .unwrap()
            .push_back(minted("s2"));
        Input::Start(start()).answer(&fixture.claude);
        Input::Stop(session("s2")).answer(&fixture.claude);
        let matrix = MatrixFile::in_state(&fixture.state)
            .read()
            .expect("a Matrix");
        assert_eq!(matrix.sessions.0.len(), 2);
        let (_followed, follows) = channel();
        let again = Arc::new(Emitting {
            asked: Mutex::new(Vec::new()),
            mints: Mutex::new(VecDeque::new()),
            follows: Mutex::new(follows),
        });
        let claude = Claude::new(
            matrix,
            MatrixFile::in_state(&fixture.state),
            Arc::clone(&again),
            Arc::clone(&fixture.capsule),
            admission(),
        );
        assert_eq!(claude.observed(), fixture.claude.observed());
        claude.begin();
        eventually("its Follow", || again.follows().len() == 1);
        assert_eq!(again.follows()[0].session_id, session("s1"));
        assert_eq!(again.follows()[0].offset, Offset(33));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(again.follows().len(), 1);
    }

    /// A Capsule on a socket of its own: it settles the greeting, reads the
    /// one query of its exchange and answers it, as `nexus-serving` does.
    mod over_a_socket {
        use super::*;
        use nexus_exchange::{EndingFrameReading, ValueRestoring, ValueWriting};
        use signal::{Conclusion, Contracted, Delivery, Dispatch, HandshakeReceipt};
        use std::os::unix::net::UnixListener;

        enum Greeting {
            Settled,
            Refused,
        }

        struct Capsuled {
            socket: PathBuf,
            served: std::thread::JoinHandle<Option<CapsuleInput>>,
            directory: PathBuf,
        }

        fn capsule_serving(
            label: &str,
            greeting: Greeting,
            answers: Vec<CapsuleOutput>,
        ) -> Capsuled {
            let directory =
                std::env::temp_dir().join(format!("claude-capsule-{label}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&directory);
            std::fs::create_dir_all(&directory).expect("a directory");
            let socket = directory.join("capsule.sock");
            let listener = UnixListener::bind(&socket).expect("a socket");
            let served = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().ok()?;
                let timeout = Duration::from_secs(2);
                let capacity = FrameCapacity::from(1_usize << 20);
                let body = stream.read_frame_or_end(capacity).ok()??;
                let Dispatch::<CapsuleInput>::Greet(greeted) = body.restored().ok()? else {
                    return None;
                };
                let receipt = match greeting {
                    Greeting::Settled => HandshakeReceipt::Greeted(greeted.contract_digest),
                    Greeting::Refused => {
                        HandshakeReceipt::ContractMismatch(CapsuleInput::greeting().contract_digest)
                    }
                };
                stream
                    .write_value(
                        &Delivery::<CapsuleOutput>::Greeted(receipt),
                        timeout,
                        capacity,
                    )
                    .ok()?;
                let body = stream.read_frame_or_end(capacity).ok()??;
                let Dispatch::<CapsuleInput>::Query(query) = body.restored().ok()? else {
                    return None;
                };
                for answer in answers {
                    stream
                        .write_value(&Delivery::Answer(answer), timeout, capacity)
                        .ok()?;
                }
                stream
                    .write_value(
                        &Delivery::<CapsuleOutput>::End(Conclusion::Completed),
                        timeout,
                        capacity,
                    )
                    .ok()?;
                Some(query)
            });
            Capsuled {
                socket,
                served,
                directory,
            }
        }

        fn lane(socket: &std::path::Path) -> CapsuleLane {
            CapsuleLane::new(socket.to_path_buf(), admission())
        }

        #[test]
        fn a_call_is_greeted_with_the_capsules_contract_and_its_one_answer_is_read() {
            let capsule = capsule_serving(
                "answered",
                Greeting::Settled,
                vec![CapsuleOutput::Started(pane("3"))],
            );
            let asked = capsule_start(Launch::Begin(session("s1")), "/work");
            assert_eq!(
                lane(&capsule.socket).call(asked.clone()),
                Ok(CapsuleOutput::Started(pane("3")))
            );
            assert_eq!(capsule.served.join().unwrap(), Some(asked));
            let _ = std::fs::remove_dir_all(capsule.directory);
        }

        #[test]
        fn a_capsule_on_another_contract_is_called_no_more_and_nothing_was_done() {
            let capsule = capsule_serving("refused", Greeting::Refused, vec![]);
            assert_eq!(
                lane(&capsule.socket).call(CapsuleInput::List(Session("main".into()))),
                Err(Unobserved::Unsubmitted)
            );
            let _ = capsule.served.join();
            let _ = std::fs::remove_dir_all(capsule.directory);
        }

        #[test]
        fn a_capsule_that_is_not_there_was_not_called() {
            let directory =
                std::env::temp_dir().join(format!("claude-capsule-absent-{}", std::process::id()));
            assert_eq!(
                lane(&directory.join("capsule.sock"))
                    .call(CapsuleInput::List(Session("main".into()))),
                Err(Unobserved::Unsubmitted)
            );
        }

        #[test]
        fn a_capsule_whose_connection_ends_before_its_answer_may_have_been_called() {
            let capsule = capsule_serving("unanswered", Greeting::Settled, vec![]);
            // No answer and a completed end: nothing was answered.
            assert_eq!(
                lane(&capsule.socket).call(CapsuleInput::List(Session("main".into()))),
                Err(Unobserved::Unanswered)
            );
            let _ = capsule.served.join();
            let _ = std::fs::remove_dir_all(capsule.directory);
        }
    }
}
