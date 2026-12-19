//! What a subscriber is told, as vision harness-nexus 1.5.0 draws it:
//! `Subscribed` once, every session kept as it is when the subscription
//! opens, then `Changed` and `Failed`. A subscriber that has not yet taken a
//! session's last `Changed` is given that session's newest alone: of the
//! changes, what waits for a subscriber is one for each session, so they do
//! not queue and no number bounds them. Each `Failed` reaches it: a failure
//! tells an error its harness exposed, which no later one tells again, so
//! none replaces another. No subscriber slows the Nexus or another
//! subscriber, and none is handed every session anew for being slow.
//!
//! The Publisher every Nexus shares, in `nexus`, keeps each change in order
//! and hands a subscriber that falls a capacity behind the whole state
//! again; it cannot give a session's newest alone without a change to it, so
//! this Nexus keeps its subscribers here. `nexus-serving` carries the stream
//! as it carries any.

use claude_harness::signal::{Failed_Data, Observed};
use futures_util::stream::{self, StreamExt};
use harness::State;
use signal::{Following, Frame};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use tokio::sync::Notify;

/// Every session kept, as a subscriber holds them: the state a subscription
/// opens on, which each change to one session folds into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedSessions(pub Vec<Observed>);

/// What a subscriber is told after `Subscribed`: a session that changed, or
/// the error a session's harness exposed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Changed(Observed),
    Failed(Failed_Data),
}

impl Told {
    /// Whether it tells what `earlier` told, newer: a change of the same
    /// session. A failure replaces nothing, and nothing replaces it.
    fn replaces(&self, earlier: &Told) -> bool {
        match (self, earlier) {
            (Self::Changed(now), Self::Changed(then)) => now.session_id == then.session_id,
            _ => false,
        }
    }
}

impl Following for ObservedSessions {
    type Change = Told;

    /// A change replaces the session it is of, or joins it; a session that
    /// ended leaves. A failure changes no session: its change is told apart.
    fn after(state: Self, change: Told) -> Self {
        let Told::Changed(change) = change else {
            return state;
        };
        let mut sessions = state.0;
        let held = sessions
            .iter()
            .position(|observed| observed.session_id == change.session_id);
        match (held, change.state == State::Ended) {
            (Some(index), true) => {
                sessions.remove(index);
            }
            (Some(index), false) => sessions[index] = change,
            (None, true) => {}
            (None, false) => sessions.push(change),
        }
        Self(sessions)
    }
}

fn locked<Value>(mutex: &Mutex<Value>) -> MutexGuard<'_, Value> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What one subscriber has not taken yet, oldest first: one `Changed` of
/// each session at most, and every `Failed`. Closed once the Nexus is gone.
struct Untaken {
    told: Vec<Told>,
    open: bool,
}

/// What a subscriber's stream finds when it looks.
enum Taken {
    Told(Told),
    Nothing,
    Closed,
}

/// One subscription: what it has not taken, and what wakes its stream.
struct Subscriber {
    untaken: Mutex<Untaken>,
    woken: Notify,
}

impl Subscriber {
    fn new() -> Self {
        Self {
            untaken: Mutex::new(Untaken {
                told: Vec::new(),
                open: true,
            }),
            woken: Notify::new(),
        }
    }

    /// Kept for the subscriber: a change in place of the change of the same
    /// session it has not taken, a failure after what it holds.
    fn tell(&self, told: Told) {
        {
            let mut untaken = locked(&self.untaken);
            match untaken
                .told
                .iter_mut()
                .find(|earlier| told.replaces(earlier))
            {
                Some(earlier) => *earlier = told,
                None => untaken.told.push(told),
            }
        }
        self.woken.notify_one();
    }

    /// Its stream finishes once it has taken what it holds.
    fn close(&self) {
        locked(&self.untaken).open = false;
        self.woken.notify_one();
    }

    fn take(&self) -> Taken {
        let mut untaken = locked(&self.untaken);
        match (untaken.told.is_empty(), untaken.open) {
            (false, _) => Taken::Told(untaken.told.remove(0)),
            (true, true) => Taken::Nothing,
            (true, false) => Taken::Closed,
        }
    }

    /// The next frame of its stream, waited for, or `None` once it is closed
    /// and has taken everything.
    async fn next(self: Arc<Self>) -> Option<(Frame<ObservedSessions, Told>, Arc<Self>)> {
        loop {
            match self.take() {
                Taken::Told(told) => return Some((Frame::Changed(told), self)),
                Taken::Closed => return None,
                Taken::Nothing => self.woken.notified().await,
            }
        }
    }
}

/// The sessions as subscribers hold them, and every subscription open.
struct Held {
    sessions: ObservedSessions,
    subscribers: Vec<Weak<Subscriber>>,
}

/// The subscribers of one Nexus. A subscription is held by its stream alone:
/// once the stream is dropped, its subscriber is let go at the next change.
pub struct Subscribers {
    held: Mutex<Held>,
}

impl Subscribers {
    pub fn of(sessions: ObservedSessions) -> Self {
        Self {
            held: Mutex::new(Held {
                sessions,
                subscribers: Vec::new(),
            }),
        }
    }

    /// Told to every subscriber open, and folded into the sessions a
    /// subscription opens on, under one lock.
    pub fn tell(&self, told: Told) {
        let mut held = locked(&self.held);
        let sessions = std::mem::replace(&mut held.sessions, ObservedSessions(Vec::new()));
        held.sessions = ObservedSessions::after(sessions, told.clone());
        held.subscribers
            .retain(|subscriber| match subscriber.upgrade() {
                Some(subscriber) => {
                    subscriber.tell(told.clone());
                    true
                }
                None => false,
            });
    }

    /// A subscription: every session as it is now, then what is told after,
    /// opened under the lock telling is done under, so it misses nothing and
    /// is told nothing twice.
    pub fn open(&self) -> signal::Stream<ObservedSessions, Told> {
        let (subscriber, sessions) = {
            let mut held = locked(&self.held);
            let subscriber = Arc::new(Subscriber::new());
            held.subscribers.push(Arc::downgrade(&subscriber));
            (subscriber, held.sessions.clone())
        };
        let frames: Pin<
            Box<dyn futures_util::Stream<Item = Frame<ObservedSessions, Told>> + Send>,
        > = Box::pin(
            stream::iter([Frame::Opened(sessions)])
                .chain(stream::unfold(subscriber, Subscriber::next)),
        );
        signal::Stream::from(frames)
    }
}

impl Drop for Subscribers {
    /// Every subscription finishes once it has taken what it holds.
    fn drop(&mut self) {
        for subscriber in &locked(&self.held).subscribers {
            if let Some(subscriber) = subscriber.upgrade() {
                subscriber.close();
            }
        }
    }
}
