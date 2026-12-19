# Claude Harness Nexus 1.0.3

Drawn whole from Notion claude-harness-nexus 0.2.0 (with harness-nexus 1.2.0,
translator 0.2.0 and capsule-nexus 1.4.0), a new version line: nothing of the
implementation it replaces is kept. Brought to Notion claude-harness-nexus
0.3.0 (capsule-nexus 1.5.0) in 1.0.1. In 1.0.3, on harness library 1.0.2
(harness-nexus 1.3.0) and Capsule 1.2.3, its resets are carried under one lock
as Notion claude-harness-nexus 0.4.0 keeps them.

## One Nexus, one translator, and the Capsule

The Nexus is a Matrix and the answers over it. It matches on the variants of
its contracts and makes no string: a session's id, a thread's name, a
directory, a transcripts path pass through it unworked. Two kinds of effect
leave it.

```mermaid
flowchart LR
    w["the world: datom"] <--> t["the translator"]
    t <-- "signal, emissions: Mint, Follow" --> n["the Nexus: the Matrix"]
    t -- "inotify, then reads" --> r["Claude's transcripts under the transcripts"]
    n <-- "signal, directly: Start, Close, List" --> c["the Capsule Nexus"]
    c -- "its translator" --> h["herdr, and Claude's command line in a pane"]
```

- What touches the world, the minting of a session's id and the reading of a
  transcript, is an **emission** to the Nexus's translator, which holds every
  word of it.
- What begins and ends a pane is a **call to the Capsule Nexus by Signal**.
  Vision translator 0 draws a Nexus's call to another Nexus as "signal,
  directly, never a translator", so the call is made from the Nexus
  (`CapsuleLane`, over `nexus-querying`: one connection for each call,
  greeted with the digest of the Capsule's own signal, one query, its answer
  read to the exchange's end), and not as an emission. A call whose socket
  cannot be reached, whose greeting is refused or whose query cannot be written
  whole is `Unobserved.Unsubmitted`: nothing was done. A call that ends
  after the query was written without an answer is `Unobserved.Unanswered`.
  The Capsule's socket is `capsule.sock` in the place's runtime directory; the
  Notion's meta `Set` names only the transcripts and the Session, so the path
  is derived from the place, not configured.

The contracts are `crates/contract/ethos/{signal,meta,matrix,emission}.ethos`,
generated together into `crates/contract/src/generated/`: the Notion's four
Ethos blocks, exactly. The bare signal is the call on each socket
(`Enveloping` is the identity).

## The Matrix

One value behind a mutex, kept whole in one signal file
(`claude-harness-matrix.signal`, an archive of `matrix_file::Matrix`) in the
place's state directory: the `Configuration` (`Transcripts` and `Session`), the
`Sessions` (each `Kept`: its `Observed`, its `Directory`, the `Offset` read of
its transcript, its work in flight) and the `Resets` waiting for a session's
next Rested. A session outlives a restart of the Nexus. The file is written
whole, beside and then renamed, under the lock, whenever the Matrix tells more
than the file beyond how far each transcript was read: before each answer that
changed it, and after each Follow whose events changed a session or brought a
reset due. A Follow that moved only the offset is not written; its offset is
written with the next change of anything else. A Nexus that stops before then
reads those rows again from the offset written, and since they changed nothing
the first time, applied to the same state they change nothing again: only the
reading is repeated. A file that cannot be written is reported on standard
error and the Nexus goes on with the Matrix it holds, writing it at the next
change: the meta signal has no `Unconfigured` to say so with.

The Nexus starts only from a Matrix file, which `claude-harness-configuration`
writes (keeping the sessions of a file that is there). A session kept up, with
a pane, is followed again when the Nexus starts.

A session is **up** when its `Observed` has a pane, and its harness is down
when it has none.

## Each input, its calls

| Input | The Capsule | Emissions | In the Matrix | Answer |
|---|---|---|---|---|
| `Start` | `Start` in the configured `Session`, the thread's name, `Claude`, the model with its effort, the directory, `Some.Begin.<id>` | `Mint` first, then the session's Follow | joins: Dry, with its pane, offset 0 | `Started`; `Unlaunchable`; `Refused.n` |
| `Adopt` | none | the session's Follow, from offset 0 | joins: Dry, with the pane given or none | `Adopted` |
| `Stop` | `Close` where it has a pane and no reset in progress | none | pane `None`, before the Close; its state rests (`State::down`); no Follow; a reset kept or in progress is dropped | `Stopped`; `Refused.n` |
| `Resume` | `Start` with `Some.Resume.<id>`, the thread's name, model and directory as kept; none where it has a pane or a reset in progress | then Follow from the offset kept; with a pane, a Follow that ended, again | its new pane | `Resumed`; `Unlaunchable`; `Refused.n` |
| `HarnessReset` | Rested or Dry, with a pane: `Close`, then `Start` with `Resume`, at once; Working, Waiting or Blocked: none now; a reset in progress: none | its Follow, again; waiting, a Follow that ended, again | its id joins `Resets` until its next Rested; its new pane, or `None` where the Start fails; no pane: nothing | `Reset`, when done or kept; `Unlaunchable`; `Refused.n` |
| `End` | `Close` where it has a pane and no reset in progress | none | leaves, before the Close; a last `Changed` tells it `Ended`; a reset kept or in progress is dropped | `Ended`; `Refused.n` |
| `List` | `List`, of the configured `Session` and of the `Session` of each pane kept | none | a pane the Capsule no longer lists: `None`, rested; a pane it lists whose Follow ended: followed again | `Listed`; `Refused.n` |
| `Subscribe` | none | none | none | `Subscribed`, then `Changed` |

An input that names a session not kept answers `Unknown`, before any call. A
refusal from the Capsule is `Refused.<its status>`; the Capsule's
`Unlaunchable`, answered to a Start whose model has no Latest there, is passed
on as `Unlaunchable`, from a `Start`, a `Resume` or a `HarnessReset` carried
out at once. A `HarnessReset` carried out later, at the session's next Rested,
has no caller to answer: its `Unlaunchable` is reported on standard error, as
any failed deferred reset is, and the session stays without a pane. A call
with no outcome is `Unobserved` with what the lane says.

A `Resume` of a session that already has a pane starts nothing (a second pane
would be a second Claude on one session); a `Stop` or an `End` of one that has
none closes nothing. A `Stop` or an `End` whose `Close` is refused or goes
unobserved answers so, as the Capsule's own abandoning does, and changes the
Matrix all the same.

A `HarnessReset` closes the pane and starts the other; between them the
session has no pane. If the new pane is refused the session stays without one,
the refusal is the answer, and `Resume` brings it up. The Matrix and every
subscriber are told of both steps: a reset kept for later that cannot bring
the harness up leaves its pane `None`, which the `Changed` of its first step
told, and no `Failed`.

A reset is decided under the lock that holds the Matrix, and marked in
progress there, at once or by the loop that reads the session's next Rested.
Its Close and its Start are made without the lock, and what each answered is
applied under it, against what landed meanwhile:

- A `Stop` or an `End` that lands while a reset is in progress takes the pane
  to `None`, or the session out, at once, and supersedes the reset: the reset
  goes no further, starts nothing after its Close, and closes again a pane its
  Start brought up. The `Stop` or `End` closes nothing itself, since the reset
  closes what it holds, and answers `Stopped` or `Ended`; a reset carried out
  at once that it superseded answers `Reset`.
- A `Resume` that lands while a reset is in progress starts nothing: the
  harness is on its way up. A `HarnessReset` then does nothing either.
- What a reset path drops is reported on standard error: a kept reset that
  failed, a reset superseded, a pane it started and closed again, and a pane
  whose Close failed, which may still run with no session kept in it.

## Following

```mermaid
flowchart TB
    u["a session has a pane"] --> f["its loop emits Follow: transcripts, session, offset"]
    f --> t["the translator waits until the transcript is longer than the offset, reads to the last whole line"]
    t --> e["Followed: its events, the new offset"]
    e --> s["each event: State::after, tokens from ContextSize; work in flight kept in Kept"]
    s --> p["each change of state, tokens or pane: Changed to every subscriber"]
    s --> f
```

A session's loop is a thread of its own, holding one Follow outstanding. Each
loop has an epoch; a Stop, an End, a Resume, a HarnessReset or a List that
finds the pane gone makes it stale, and a Follow that answers late is dropped
unread, to be read again from the offset kept. A Follow that is `Unfollowed`,
or unobserved, ends the loop (reported on standard error). The next event that
can make following possible again sets it going, while the session has a
pane: a `List` that finds the pane still listed, a `Resume` or a waiting
`HarnessReset` of the session, or a `Configure` of the transcripts. Nothing
sets it going on its own end, so a Follow that is refused again waits for the
next of them. An adopted session without a
pane is followed once from offset 0, its state read, and then rested.

A `HarnessReset` that waits is done by the loop that applies the event
bringing the session to Rested: it closes the pane and starts another, which
begins a loop of its own, and this one ends.

## Subscribing

`Subscribe` is answered with a stream: `Reply::Subscribed(Publisher::open())`.
The state is `ObservedSessions`, every session as it is; a change is one
`Observed`, which replaces the session it is of, joins it, or (state `Ended`)
removes it. `Opened` and `Lagged` are `Subscribed`; each change is `Changed`.
The Publisher keeps the last 256 changes (`SUBSCRIBER_CAPACITY`, the Nexus's
own: the Notion sets none). `Failed` is declared and produced by nothing: no
row of Claude's transcript is a failure.

## The translator

`Mint` is a fresh version 4 UUID, 16 bytes from the kernel's random source,
written in 36 characters, as Claude's own ids are. It is `Unminted` with the
operating system's error number where the kernel gave none.

`Follow` finds the transcript as `<Transcripts>/<project directory>/<session
id>.jsonl` (the transcripts and each directory directly under them are
searched), waiting on the kernel (inotify) for the file or its directories to
be created; waits until it is longer than the offset by a whole line; reads to
the last newline; reads each line into a row type of the translator's own:

| Row | Event |
|---|---|
| `user`, its text opening with `[Request interrupted by user` | `Interrupted` |
| `user`, its `turnPosition` not null | `PromptSubmitted` |
| `system`, subtype `stop_hook_summary`, `preventedContinuation` false | `TurnEnded` |
| `assistant`, with `message.usage` | `ContextSize`: `input_tokens` + `cache_creation_input_tokens` + `cache_read_input_tokens` |

and drops every other row, and every row with `isSidechain` true. The harness
library's `Event` has no `Started` or `Compacted`: a compaction row is dropped,
and the context it leaves is told by the next assistant row. A transcript that
cannot be read is `Unfollowed` with the operating system's error number.

## Sockets, bounds

The shared serving does both sockets. The bare contract is the call on each.
The public socket's transport bounds are the pair's admission; nobody is kept
out of it. The meta socket carries `Configure` only.

## Not done

- The Capsule's socket is derived from the place, not configured: a Capsule
  in another place cannot be called. The Notion's meta `Set` has two fields;
  a third needs a design.
- The Capsule pinned here (`7710542`, 1.2.3) takes its signal bare, and the
  Nexus greets with its digest. A live call needs the Capsule at 1.2.1 or
  later.
- A Follow that waits for a transcript that never comes holds a translator
  thread and the Nexus's loop until a row ends it.
- No live Claude has been run against it.
