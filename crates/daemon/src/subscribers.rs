//! What a subscriber is told, as vision harness-nexus 1.3.0 draws it:
//! `Subscribed` once, every session kept as it is when the subscription
//! opens, then `Changed` and `Failed`. A subscriber that has not yet taken a
//! session's last `Changed` is given that session's newest alone, and its
//! last `Failed` likewise: what waits for a subscriber is one of each, for
//! each session, so nothing queues and no number bounds it. No subscriber
//! slows the Nexus or another subscriber, and none is handed every session
//! anew for being slow.
//!
//! The Publisher every Nexus shares, in `nexus`, keeps each change in order
//! and hands a subscriber that falls a capacity behind the whole state
//! again; it cannot give a session's newest alone without a change to it, so
//! this Nexus keeps its subscribers here. `nexus-serving` carries the stream
//! as it carries any.

use claude_harness::signal::{Failed_Data, Observed};
use futures_util::stream::{self, StreamExt};
use harness::{SessionId, State};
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
    fn session(&self) -> &SessionId {
        match self {
            Self::Changed(observed) => &observed.session_id,
            Self::Failed(failed) => &failed.session_id,
        }
    }

    /// Whether it tells what `earlier` told, newer: the same kind, of the
    /// same session.
    fn replaces(&self, earlier: &Told) -> bool {
        let same_kind = matches!(
            (self, earlier),
            (Self::Changed(_), Self::Changed(_)) | (Self::Failed(_), Self::Failed(_))
        );
        same_kind && self.session() == earlier.session()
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

/// What one subscriber has not taken yet, oldest first: one `Changed` and
/// one `Failed` of each session at most. Closed once the Nexus is gone.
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

    /// Kept for the subscriber, in place of what it has not taken of the
    /// same kind and session.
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

#[cfg(test)]
mod tests {
    use super::*;
    use capsule::signal::{Model, QuintupleEffort};
    use harness::{Failure, Flow, Tokens};
    use loom::{Aspect, Domain, Faculty, ThreadName};

    fn observed(id: &str, tokens: i64) -> Observed {
        Observed {
            session_id: SessionId(id.into()),
            thread_name: ThreadName {
                domain: Domain("Test".into()),
                aspect: Aspect::Spiritual(Faculty("Design".into())),
            },
            model: Model::Opus(QuintupleEffort::High),
            state: State::Flowing(Flow::Working),
            tokens: Tokens(tokens),
            pane_option: None,
        }
    }

    fn failed(id: &str, failure: &str) -> Told {
        Told::Failed(Failed_Data {
            session_id: SessionId(id.into()),
            failure: Failure(failure.into()),
        })
    }

    fn frames(
        stream: signal::Stream<ObservedSessions, Told>,
    ) -> Vec<Frame<ObservedSessions, Told>> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(stream.collect::<Vec<_>>())
    }

    #[test]
    fn a_subscriber_behind_is_given_each_sessions_newest_alone_in_the_order_first_told() {
        let subscribers = Subscribers::of(ObservedSessions(vec![observed("a", 0)]));
        let stream = subscribers.open();
        for tokens in 1..=1000 {
            subscribers.tell(Told::Changed(observed("a", tokens)));
            subscribers.tell(Told::Changed(observed("b", tokens)));
        }
        subscribers.tell(failed("a", "first"));
        subscribers.tell(failed("a", "second"));
        drop(subscribers);
        assert_eq!(
            frames(stream),
            vec![
                Frame::Opened(ObservedSessions(vec![observed("a", 0)])),
                Frame::Changed(Told::Changed(observed("a", 1000))),
                Frame::Changed(Told::Changed(observed("b", 1000))),
                Frame::Changed(failed("a", "second")),
            ]
        );
    }

    #[test]
    fn a_subscription_opens_on_what_was_told_before_it_and_a_failure_changes_no_session() {
        let subscribers = Subscribers::of(ObservedSessions(Vec::new()));
        subscribers.tell(Told::Changed(observed("a", 5)));
        subscribers.tell(failed("a", "gone"));
        let mut ended = observed("b", 0);
        subscribers.tell(Told::Changed(ended.clone()));
        ended.state = State::Ended;
        subscribers.tell(Told::Changed(ended));
        let stream = subscribers.open();
        drop(subscribers);
        assert_eq!(
            frames(stream),
            vec![Frame::Opened(ObservedSessions(vec![observed("a", 5)]))]
        );
    }

    #[test]
    fn a_subscription_dropped_is_let_go_at_the_next_change() {
        let subscribers = Subscribers::of(ObservedSessions(Vec::new()));
        let stream = subscribers.open();
        assert_eq!(locked(&subscribers.held).subscribers.len(), 1);
        drop(stream);
        subscribers.tell(Told::Changed(observed("a", 1)));
        assert!(locked(&subscribers.held).subscribers.is_empty());
    }
}
