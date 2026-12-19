# Claude Harness Nexus 1.2.0

Drawn whole from Notion claude-harness-nexus 0.2.0 (with harness-nexus 1.2.0,
translator 0.2.0 and capsule-nexus 1.4.0), a new version line: nothing of the
implementation it replaces is kept. Brought to Notion claude-harness-nexus
0.3.0 (capsule-nexus 1.5.0) in 1.0.1. In 1.0.3, on harness library 1.0.2
(harness-nexus 1.3.0) and Capsule 1.2.3, its resets are carried under one lock
as Notion claude-harness-nexus 0.4.0 keeps them. In 1.1.0, to Notion
claude-harness-nexus 0.5.0 and harness-nexus 1.3.0: each Follow carries its own
time and ends `Quiet`, meta answers `Unconfigured`, the Nexus alone writes its
Matrix file, a subscriber is given each session's newest alone, and Claude's
rows for a failed turn and for background work are read. In 1.1.1 its tests
move to claude-harness-nexus-tests, and nothing it does changes. In 1.1.2, on
harness-nexus 1.4.0, a Follow time of zero or less is not kept: `Configure` of
one is `Unconfigured`, and a first configuration that has one does not start
the Nexus. In 1.1.3, on Capsule 1.2.4, the Loom's library and the message
contract are the real ones, from message-nexus 0.1.0, in place of the Capsule's
stand-ins: the Nexus's code is unchanged, and its greeting of the Capsule moves.
In 1.1.4 the configuration tool stages its first file under a name of its own,
after it finds no Matrix file there; a deferred reset whose Close fails leaves
the session followed; a Resume is marked in progress as a reset is; and a List
applies the Capsule's answer only to the panes held when it asked. In 1.1.5,
to harness-nexus 1.5.0: a row writes no file, the Matrix file being written
only for what cannot be read again, and at the start every session's rows
after the offset written are read again; a List tells every session, a Herdr
session that refuses or gives no answer having its sessions told as they
were; the Follow time bounds only a Follow let go, so it is set long, and a
transcript once found is not searched for again; every `Failed` reaches a
subscriber; and nothing of the Nexus is there for its tests alone. In 1.1.6
the rows of a failed turn and of background work are read as real transcripts
were found to write them (4399 transcripts read): a task's
notice ends every task id in it, with no prefix rule, and an end of an id the
session never started changes nothing. In 1.1.7, to harness-nexus 1.6.0, what
Claude's transcript tells is read exactly: a monitor's result is its `taskId`,
`persistent` and `timeoutMs` alone, and a `Failed` row's failure is
`message.content[0].text` alone. In 1.1.8 the pins move to Capsule 1.2.5 and
message-nexus 0.2.0, one revision of each in the lock, and nothing the Nexus
does changes. In 1.2.0 the Nexus moves onto Ethos Zero 52.0.1, Signal 18, Nexus
0.18, the translator at 0.14.1 (sub-crates at `ff0629a`, the root held at
`6c878ba`), harness-nexus-library 1.1.0, signal-message-nexus (`message` 0.2.0,
`loom` 1.3.0) and Capsule 1.3.1: every generated type bears its own
`Contracted` digest, each `Input` bears a `Greeting` composed of its own and
its `Output`'s, and the emission's `Follow` request is named `Follow` (it was
`Follow_Data`). The wire moves, so every peer moves with it; the Matrix file's
shape does not, and no subversion is cut.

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
  greeted with the Capsule's own greeting (`<capsule::signal::Input as Greeting>::GREETING`), one query, its answer
  read to the exchange's end), and not as an emission. A call whose socket
  cannot be reached, whose greeting is refused or whose query cannot be written
  whole is `Unobserved.Unsubmitted`: nothing was done. A call that ends
  after the query was written without an answer is `Unobserved.Unanswered`.
  The Capsule's socket is `capsule.sock` in the place's runtime directory; the
  Notion's meta `Set` names the transcripts, the Session and the Follow time,
  not the Capsule, so the path is derived from the place, not configured.

The contracts are `crates/contract/ethos/{signal,meta,matrix,emission}.ethos`,
generated together into `crates/contract/src/generated/`: the Notion's four
Ethos blocks, exactly. The bare signal is the call on each socket
(`Enveloping` is the identity).

## The Matrix

One value behind a mutex, kept whole in one signal file
(`claude-harness-matrix.signal`, an archive of `matrix_file::Matrix`) in the
place's state directory: the `Configuration` (`Transcripts`, `Session` and the
Follow time in `Milliseconds`), the
`Sessions` (each `Kept`: its `Observed`, its `Directory`, the `Offset` read of
its transcript, its work in flight) and the `Resets` waiting for a session's
next Rested. A session outlives a restart of the Nexus. The file's name is a
word of this Nexus's own interface, the name the place's file is known by to
the configuration tool and to every Nexus of this program reading that place,
which changes only when the program does; it is written once, in the wire
(`MATRIX_FILE_NAME`).

```mermaid
flowchart LR
    c["what cannot be read again: a session kept or kept no more, its pane, a reset kept or done, a Configure"] -- "the Matrix, whole as it then is" --> f["the Matrix file"]
    r["a row: a session's state, tokens, work in flight, offset"] -- "the Matrix in memory alone" --> m["no file is written"]
    f -- "at the start: each session's rows after the offset written, read again" --> s["the same state"]
```

The file is written whole, beside and then renamed, under the lock, only
where the Matrix holds what cannot be read again
(`Matrix::changed_beyond_rows`): a session kept or kept no more, its harness
up or down (its pane), a reset kept or done, a configuration. What a row
tells, a session's state, its tokens, its work in flight and its offset,
moves the Matrix in memory alone, and is written with the next of those,
whole as the Matrix then is. When the Nexus starts, every session's rows
after the offset written are read again (`Claude::begin`), so each comes to
the same state: one whose harness is up is followed on, one whose harness is
down is followed once and rests. A subscriber is told those changes again,
the newest of each session; nothing is written to spare it. A file that
cannot be written after an input or a Follow is reported on standard error
and the Nexus goes on with the Matrix it holds, writing it at the next
change. A `Configure` whose Matrix cannot be written answers `Unconfigured`,
and nothing changes, in the file or in memory.

**One writer.** The Nexus alone writes its Matrix file. It starts only from
one, which `claude-harness-configuration` writes where there is none, the
first configuration. The tool first looks: where a file is there it writes
nothing, refuses and says so. Otherwise it archives the Matrix in a file of
its own beside the path and links it to the path, which the kernel refuses
where a file came there meanwhile. Each writer, the Nexus's rewrite and the
tool's creation, stages in a file the temporary-file library (`tempfile`)
names as it makes it, made only where nothing has that name and removed where
it does not become the file: no staging name is written in this code, so a
tool run against a live Nexus neither truncates nor removes the file the
Nexus is writing, nor any other file beside the Matrix. Every change after is
a `Configure` on meta.

**A file of an earlier format is refused.** Nothing is upgraded: the 1.0 line
ran only in test places, so there is no file to keep. The Nexus reads its
Matrix when it starts, as the current format alone; a file that does not
restore as one (a 1.0 file, whose configuration has no Follow time, or any
other) is refused, the Nexus does not start and says why on stderr, and the
place gets a new file from `claude-harness-configuration`, the Follow time set
there (above zero: a file whose Follow time is zero or less is refused too). No time is written in code, and none is borrowed from the admission or
anywhere else. The file carries no marker of its format, and the nexus
library offers no file that begins with the digest of the type it holds, so an
earlier file is told only by failing to restore as the current one.

A session is **up** when its `Observed` has a pane, and its harness is down
when it has none.

## Each input, its calls

| Input | The Capsule | Emissions | In the Matrix | Answer |
|---|---|---|---|---|
| `Start` | `Start` in the configured `Session`, the thread's name, `Claude`, the model with its effort, the directory, `Some.Begin.<id>` | `Mint` first, then the session's Follow | joins: Dry, with its pane, offset 0 | `Started`; `Unlaunchable`; `Refused.n` |
| `Adopt` | none | the session's Follow, from offset 0 | joins: Dry, with the pane given or none | `Adopted` |
| `Stop` | `Close` where it has a pane and no reset or Resume in progress | none | pane `None`, before the Close; its state rests (`State::down`); no Follow; a reset kept, or a reset or Resume in progress, is dropped | `Stopped`; `Refused.n` |
| `Resume` | `Start` with `Some.Resume.<id>`, the thread's name, model and directory as kept; none where it has a pane or a reset or Resume in progress | then Follow from the offset kept; with a pane, a Follow that ended, again | its new pane | `Resumed`; `Unlaunchable`; `Refused.n` |
| `HarnessReset` | Rested or Dry, with a pane: `Close`, then `Start` with `Resume`, at once; Working, Waiting or Blocked: none now; a reset or Resume in progress: none | its Follow, again; waiting, a Follow that ended, again | its id joins `Resets` until its next Rested; its new pane, or `None` where the Start fails; no pane: nothing | `Reset`, when done or kept; `Unlaunchable`; `Refused.n` |
| `End` | `Close` where it has a pane and no reset or Resume in progress | none | leaves, before the Close; a last `Changed` tells it `Ended`; a reset kept, or a reset or Resume in progress, is dropped | `Ended`; `Refused.n` |
| `List` | `List`, of the configured `Session` and of the `Session` of each pane kept, each answering for its own panes | none | applied under the lock to the panes held when it asked: such a pane a `Session` that answered no longer lists is `None`, rested; the panes of a `Session` that refused or gave no answer are as they were; a pane started since is left as it is; each session up whose Follow ended is followed again | `Listed`, every session |
| `Subscribe` | none | none | none | `Subscribed`, then `Changed` and `Failed` |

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
A `Resume` of a session without a pane is decided, and marked in progress, the
same way; a session has one reset or Resume in progress at most. Each Close
and Start is made without the lock, and what it answered is applied under it,
against what landed meanwhile (one path applies the Start of either):

- A `Stop` or an `End` that lands while a reset or a Resume is in progress
  takes the pane to `None`, or the session out, at once, and supersedes it: it
  goes no further, a reset starts nothing after its Close, and the pane its
  Start brought up is closed again. The `Stop` or `End` closes nothing itself,
  since what is in progress closes what it holds, and answers `Stopped` or
  `Ended`; a reset carried out at once that it superseded answers `Reset`, and
  a Resume `Resumed`.
- A `Resume` that lands while a reset or a Resume is in progress starts
  nothing: the harness is on its way up, so two Resumes never start two panes.
  A `HarnessReset` then does nothing either.
- A reset kept for the session's next Rested whose Close fails leaves the
  pane, and the loop that began it, as they were: the loop goes on following
  the session while its harness is up, and the failure is reported.
- What a reset or a Resume drops is reported on standard error: a kept reset
  that failed, one superseded, a pane it started and closed again, and a pane
  whose Close failed, which may still run with no session kept in it.

A `List` asks the Capsule without the lock and applies its answer under it, to
the panes the sessions held when it asked: a pane started meanwhile, by a
Resume or a reset, is not among them, and is left as it is. Each Herdr
`Session` answers for its own panes alone: one the Capsule does not list,
refusing it or giving no answer, has its sessions told as they were (reported
on standard error), and the List is answered `Listed` with every session
kept, whatever one `Session` answered.

A reset that a `Stop` or an `End` crosses is undone by neither: once both are
done the session is down, or kept no more. A reset carried out at once that
cannot bring the harness up is refused with what the Capsule gave (its
`Unlaunchable` passed on as `Unlaunchable`, as Notion claude-harness-nexus
0.5.0 has it), the session staying down, which `Changed` tells. Harness-nexus
1.5.0's Send that crosses a reset, and a turn begun by the Nexus's own Send,
are Codex's: this Nexus has no Send, a message to a Claude thread going from
the Message Nexus to the Capsule directly.

## Following

```mermaid
flowchart TB
    u["a session has a pane, or is adopted"] --> f["its loop emits Follow: transcripts, session, offset, Follow time"]
    f --> t["the translator waits, for the Follow time at most, until the transcript is longer than the offset by a whole line"]
    t --> e["Followed: its events, the new offset"]
    t --> q["Quiet: the time passed with no growth; nothing changes, no offset is kept"]
    e --> s["each event: State::after, tokens from ContextSize; work in flight kept in Kept"]
    s --> p["each change of state, tokens or pane: Changed; each Failed event: Failed"]
    s -- "its harness is up" --> f
    q -- "its harness is up" --> f
    q -- "its harness is down, or it is kept no more" --> x["the loop ends"]
```

A session's loop is a thread of its own, holding one Follow outstanding. Each
Follow carries the Follow time configured when it is emitted
(`Configure.FollowTime`), and the translator answers it within that time:
`Followed` at once when the transcript grows by a whole line, whatever the
time, `Quiet` when the time passes first. The loop emits Follow again only
while the session is kept and its harness is up (it has a pane); otherwise it
ends. So the Follow time bounds only how long a Follow outlasts a session let
go, stopped, reset or ended: the loop, its connection, the translator's
thread and its inotify instance end within one Follow time of the harness
going down. Nothing is seen later for a longer time, so the time is set long
(an hour, say): a quiet session wakes once each time it passes, and its
transcript, once found, is not searched for again. Nothing else ends a
Follow.

The Follow time is above zero. A `Configure.FollowTime` of zero or less is
answered `Unconfigured` (reported on standard error), and nothing changes, in
the file or in memory. A Matrix file whose configuration has one is refused
when it is read, so the Nexus does not start on it, and the configuration tool
refuses to write one. What is above zero is written once, in the contract
(`FollowTime::is_kept`), and the three places use it.

Each loop has an epoch; a Stop, an End, a Resume, a HarnessReset or a List that
finds the pane gone makes it stale, and a Follow that answers late is dropped
unread, to be read again from the offset kept. A Follow that is `Unfollowed`,
or unobserved, ends the loop (reported on standard error): the session is
followed no more, its harness still up. The next `List`, `Resume`,
`HarnessReset` or `Configure.Transcripts` sets it going again, while the
session has a pane, and nothing sooner: nothing sets it going on its own end,
so a Follow that is refused again waits for the next of them. An adopted session without a pane is followed once from offset
0, its state read, and then rested; one whose transcript does not grow within
the Follow time is quiet, and followed no more.

A `HarnessReset` that waits is done by the loop that applies the event
bringing the session to Rested: it closes the pane and starts another, which
begins a loop of its own, and this one ends. Where its Close fails the pane is
kept and this loop goes on, so a session whose harness is up is followed
still.

## Subscribing

`Subscribe` is answered with a stream, `Reply::Subscribed(Subscribers::open())`
(`crates/daemon/src/subscribers.rs`). Its first frame is `Subscribed`, once on
the connection: `ObservedSessions`, every session as it is. Then each change
is `Changed` (one `Observed`, which replaces the session it is of, joins it,
or, state `Ended`, removes it) and each failure `Failed.{ SessionId Failure }`,
which changes no session. A subscriber that has not yet taken a session's last
`Changed` is given that session's newest alone, in the place the first of them
took: of the changes, one waits for each session, and no number bounds them.
Each `Failed` reaches it, in order: a failure tells an error its harness
exposed, which no later one tells again, so none replaces another. No
subscriber slows the Nexus or another, and none is handed every session anew
(`Lagged` is never made). Everything is told under the lock that changes the Matrix, and a
subscription opens under the subscribers' own lock, so it misses nothing and
is told nothing twice. A subscription is held by its stream alone, and let go
at the next change once its connection ends.

The Publisher every Nexus shares (`nexus`) keeps changes in order up to a
capacity and hands a subscriber that falls behind the whole state again; it
cannot give a session's newest alone without a change to it, so this Nexus
keeps its subscribers itself until the nexus library's mailbox, which
harness-nexus 1.5.0 asks for, is there. `nexus-serving` carries the stream
unchanged.

## The translator

`Mint` is a fresh version 4 UUID, 16 bytes from the kernel's random source,
written in 36 characters, as Claude's own ids are. It is `Unminted` with the
operating system's error number where the kernel gave none.

`Follow` finds the transcript as `<Transcripts>/<project directory>/<session
id>.jsonl` (the transcripts and each directory directly under them are
searched), waiting on the kernel (inotify) for the file or its directories to
be created, and remembers it, by its transcripts and session, for the
translator's life: every later Follow of the session watches that file alone,
and the search is made again only where the file is no longer there or can
no longer be read. It waits until the transcript is longer than the offset by
a whole line; reads to the last newline; reads each line into a row type of
the translator's own:

| Row | Event |
|---|---|
| `user`, its text opening with `[Request interrupted by user` | `Interrupted` |
| `user`, its `toolUseResult` holding `backgroundTaskId` (a shell command, or one moved to the background) | `WorkStarted`, that id |
| `user`, its `toolUseResult` `status` `async_launched` (a subagent) | `WorkStarted`, its `agentId` |
| `user`, its `toolUseResult` an object of `taskId`, `persistent` and `timeoutMs` alone (a monitor; an object with any other key beside them is none) | `WorkStarted`, its `taskId` |
| `user`, its `turnPosition` not null | `PromptSubmitted` |
| `system`, subtype `stop_hook_summary`, `preventedContinuation` false | `TurnEnded` |
| `assistant`, `isApiErrorMessage` true, `message.stop_reason` not `tool_use` | `Failed`, its failure `message.content[0].text`: it is the turn's end. A `content` that is a plain string has no `content[0]`: the failure is empty, never the string. A row with no readable `message` tells no `Failed` |
| `assistant`, `isApiErrorMessage` true, `stop_reason` `tool_use` | none: a broken stream Claude recovers from |
| `assistant`, with `message.usage` | `ContextSize`: `input_tokens` + `cache_creation_input_tokens` + `cache_read_input_tokens` |
| `queue-operation`, `enqueue`, its `content` a `<task-notification>` holding a `<status>` | `WorkEnded`, for each `<task-id>` in it |

and drops every other row, and every row with `isSidechain` true. A
`<task-notification>` with no `<status>` tells progress, not an end: such are
Monitor progress (`<event>`), the artifact watches' own notices (ids that begin
`s`, which no row the translator reads starts, and which never carry a status)
and the lifecycle notices that have no `<task-id>`. A status is one of
`completed`, `failed`, `killed` or `stopped`, and each ends. No id is told by
its spelling: the work started is told by the rows above alone (a shell's
`b…`, a subagent's `a…`, a monitor's `b…`, as Claude Code allots them), and the
end of an id that was never started, such as `__orphan_summary__:shell`, which
Claude's own note calls an internal scan marker, or an id begun in a copy of
the session, is no work in flight and changes nothing: the harness library's
`State::after` drops from the work in flight only what is there, and moves a
state only by an end that empties it. Work a subagent began starts in its own
file, which is not followed, and ends in the main one: that end is of no work
in flight, and moves nothing. A subagent told completed again after a
continuation is such an end too. A `Failed`
moves the state as a turn's end does; the Nexus tells it to subscribers as
`Failed` beside the `Changed`. The harness library's `Event` has no `Started`
or `Compacted`: a compaction row is dropped, and the context it leaves is told
by the next assistant row. A transcript that cannot be read is `Unfollowed`
with the operating system's error number. The whole Follow, the transcript's
creation waited for included, is bounded by its time: one inotify instance
watches the directories and then the file, polled for what is left of the
time, and a wake that brought no whole line of this session waits on for the
rest of it.

Every word of Claude's own interface the translator reads, a row's field and
kind, the words an interruption opens with, `tool_use`, the tags of a task's
notice, the transcript's extension and the one directory, the project's, it
lies below the transcripts in, is written once, in `claude::transcript`, the
translator's function for a Follow (capsule-nexus 1.4.0: "a word of a
program's own interface … written once, in the translator's function for that
call"). A read of inotify events is given room for one event of the longest
name, as the kernel's own interface measures it (`inotify_event` and
`NAME_MAX`): no capacity of this code's.

## Sockets, bounds

The shared serving does both sockets. The bare contract is the call on each.
The public socket's transport bounds are the pair's admission; nobody is kept
out of it. The meta socket carries `Configure` only, answered `Configured` or
`Unconfigured`: the latter where the Matrix file cannot be written, or the
Follow time is zero or less.

## Its tests

The tests live in claude-harness-nexus-tests, and nothing of the Nexus is
there for them alone: they read what the Nexus tells through its own signal
(each answer, a `List`, a `Subscribe`'s sessions and its stream), what it
emits to a scripted translator and calls a scripted Capsule with, and the
Matrix file it writes.

## Not done

- The Capsule's socket is derived from the place, not configured: a Capsule
  in another place cannot be called. The Notion's meta `Set` does not name it.
- The Capsule pinned here (`f779ba5`, 1.3.1) takes its signal bare, and the
  Nexus greets it with `1933157206963538476`. A live call needs the Capsule at
  1.3.1.
- No live Claude has been run against it.
- The subscribers' mailbox is still this Nexus's own (`subscribers`):
  harness-nexus 1.5.0 has it written once, in the nexus library, which does
  not offer it yet.
- Claude Code's `Workflow` tool: no row of it was found in any transcript, so
  no start of one is read. The rows read were found from 4399 transcripts, in
  Claude Code 2.1.284 to 2.1.353; the ids' spelling is observed, not read from
  source, which is a Bun bundle, and it is told by no code here.
- The transcripts the translator remembers are kept for its life, one path
  for each session it followed: it is not told of a Stop or an End.
