# Upgrades

## 1.2.0 — the repin of 82n3: Ethos Zero 52.0.1, Signal 18, Nexus 0.18, Translator sub-crates `ff0629a` (root 0.14.0 `6c878ba`), Capsule 1.3.1

**Move all peers together; a 1.1.8 peer does not greet.** Every greeting
moves, and the old values are refused with the new digest. The greeting is now
the `Input`'s digest composed with the `Output`'s
(`<X as Greeting>::GREETING`); the per-file `DIGEST` constants are gone. The
new values are printed from this build (a probe crate on this workspace's
lock, `<claude_harness::signal::Input as Greeting>::GREETING` and the others).
Every member is 1.2.0. The tests, claude-harness-nexus-tests, are a repository
of their own and take this repin in theirs, at 0.2.0.

| Greeting | 1.1.8 | 1.2.0 |
|---|---|---|
| public socket | `7020226852824623144` | `6725063809296361532` |
| meta socket | `8580158156383025873` | `6180509897925633680` |
| the Capsule, as this Nexus greets it | `3201765465725208255` | `1933157206963538476` (the Capsule 1.3.1's own) |

**The Matrix file is read as it is, and no subversion is cut.** Nothing in the
Matrix's shape moves: `Configuration`, `Sessions`, `Kept` and `Resets` are the
same archive, and the file carries no digest. A file of 1.1.8 reads, and no
upgrade is written; a file of an earlier format is refused, as before
(ruling csz3). The Matrix's contract digests
(`<Configuration as Contracted>::CONTRACT_DIGEST` and the others) are new at
this Ethos Zero; the file does not carry them.

- **ethos-zero 52.0.1 (E, `ffd49c2`)**: the flake input, now named by
  revision and locked to it, and the generated-contract check that
  regenerates each committed contract. All four generated files are
  regenerated at E: every type bears `Contracted`, each `Input` bears
  `Greeting`, and the emission's request `Follow_Data` is named `Follow`
  (`Mint` is as it was); the daemon and the translator's emitter follow. No
  hand-written `impl Contracted` or `Greeting` stood, and no hand-written type
  is named by a declaration, so none is added.
- **signal 18.0.0 (S, `1ba7c85`)**; nexus 0.18.0, nexus-exchange and
  nexus-querying 0.12.0, nexus-serving 0.13.0 (N, `b066d9d`); translator
  sub-crates together at `ff0629a` (in place of T's `e4daca9`, after Direction's
  wjf4 and oorq):
  translator-client 0.10.0, translator-contract 0.7.0, translator-serving
  0.15.2; tokio 1.54.2.
- **The translator root is held at `6c878ba` (0.14.0)**, the revision N and
  the sub-crates themselves name: the root's source is the same at `6c878ba`,
  `e4daca9`, `a889e54` and `ff0629a`, and a root at another revision gives two
  translators in the graph.
- **harness-nexus-library 1.1.0 (`66a018e`)**, in place of 1.0.2 (`1baa0d9`);
  **signal-message-nexus `865d0e4`** (`message` 0.2.0, `loom` 1.3.0), in place
  of message-nexus `78a777c`, which no crate is taken from any more;
  **capsule-nexus 1.3.1 (`f779ba5`)**, in place of 1.2.5 (`e536d5d`).
- datom-codec `f95ddde` and protos `e1d7e96` stay; the lock holds one of
  each, one signal (18.0.0) and one translator. `Cargo.lock`, `Cargo.nix`,
  `crate-hashes.json` and `flake.lock` are regenerated.

## 1.1.8 — a revision: Capsule 1.2.5 and message-nexus 0.2.0, one revision of each in the lock

**Nothing moves together.** No contract, no file format and no greeting
changes: the Matrix file of 1.1.7 is read as it is, and a 1.1.7 peer and a
1.1.8 peer speak the same wire. Every member is 1.1.8. The tests are
claude-harness-nexus-tests 0.1.6.

| Greeting | 1.1.7 | 1.1.8 |
|---|---|---|
| public socket | `7020226852824623144` | `7020226852824623144` (unchanged) |
| meta socket | `8580158156383025873` | `8580158156383025873` (unchanged) |
| the Capsule, as this Nexus greets it | `3201765465725208255` | `3201765465725208255` (unchanged) |

- **The Capsule's contract, `message` and `loom` are repinned.** The workspace
  dependencies take capsule-nexus 1.2.5 and message-nexus 0.2.0 in place of
  1.2.4 and 0.1.0; `Cargo.lock` holds one `capsule-contract`, one `message`
  and one `loom`, each at a single revision. The Nexus's code is unchanged.
  `Cargo.lock`, `Cargo.nix` and `crate-hashes.json` are regenerated.
- **Pins.** capsule-nexus `e536d5d` (was `e2edf14`), message-nexus `78a777c`
  (was `2192306`); unchanged: harness-nexus-library `1baa0d9`, signal
  `f8483cd`, nexus `7708f8f`, translator `ec49803` and `1c5c8f1`,
  datom-codec `f95ddde`, protos `e1d7e96`.

## 1.1.7 — a revision: harness-nexus 1.6.0, what Claude's transcript tells, read exactly

**Nothing moves together.** No contract, no file format and no greeting
changes: the Matrix file of 1.1.6 is read as it is, and a 1.1.6 peer and a
1.1.7 peer speak the same wire. Every member is 1.1.7. The tests are
claude-harness-nexus-tests 0.1.5.

| Greeting | 1.1.6 | 1.1.7 |
|---|---|---|
| public socket | `7020226852824623144` | `7020226852824623144` (unchanged) |
| meta socket | `8580158156383025873` | `8580158156383025873` (unchanged) |
| the Capsule, as this Nexus greets it | `3201765465725208255` | `3201765465725208255` (unchanged) |

- **A monitor is exactly its three keys.** A `user` row's `toolUseResult` is
  a monitor's start only where it is an object of `taskId`, `persistent` and
  `timeoutMs` alone; an object that holds these and another key beside them
  was `WorkStarted` before and is none now.
- **The failure is `message.content[0].text`.** A `Failed` row whose
  `message.content` is a plain string took the whole string as its failure;
  now only the first item's `text` is read, and a plain string has none, so
  the failure is empty. A row with no readable `message` is as it was: no
  `Failed`.
- **Pins.** Unchanged: capsule-nexus `e2edf14`, message-nexus `2192306`,
  harness-nexus-library `1baa0d9`, signal `f8483cd`, nexus `7708f8f`,
  translator `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`.

## 1.1.6 — a revision: the rows of background work read as real transcripts write them (audit 6nbp N8)

**Nothing moves together.** No contract, no file format and no greeting
changes: the Matrix file of 1.1.5 is read as it is, and a 1.1.5 peer and a
1.1.6 peer speak the same wire. Every member is 1.1.6. The tests are
claude-harness-nexus-tests 0.1.3.

| Greeting | 1.1.5 | 1.1.6 |
|---|---|---|
| public socket | `7020226852824623144` | `7020226852824623144` (unchanged) |
| meta socket | `8580158156383025873` | `8580158156383025873` (unchanged) |
| the Capsule, as this Nexus greets it | `3201765465725208255` | `3201765465725208255` (unchanged) |

- **N8, no prefix rule.** The translator ended every task id of a notice
  except those opening `__orphan_summary__:` or `s`; the `s` was a meaning
  held in a literal, and any started work whose id began with `s` would never
  have ended, its session Waiting for good and a deferred reset never firing.
  Now an enqueued `<task-notification>` that holds a `<status>` ends every
  `<task-id>` in it (`UNSTARTED` is gone). Work is started only by the
  `toolUseResult` rows the code reads (a shell's `backgroundTaskId`, a
  subagent's `agentId` with `async_launched`, a monitor's `taskId` with
  `persistent` and `timeoutMs`). An end of an id the session never started,
  `__orphan_summary__:shell` and the ids of a copy of the session among
  them, changes nothing: the harness library's `State::after` removes from
  the work in flight only what is there (library 1.0.2, unchanged), so no
  code of the Nexus is added for it.
- **Found from real transcripts** (4399 Claude Code files, 2.1.284 to
  2.1.353): the Failed row (`assistant`, `isApiErrorMessage`, `stop_reason`
  not `tool_use`, which is the turn's end) is as the code reads it; the
  `s…` ids are artifact watches that never carry a status; a monitor result
  is exactly `taskId`, `persistent` and `timeoutMs`; no Workflow row exists.
  DESIGN.md says so in place of "pending the research".
- **Pins.** Unchanged: capsule-nexus `e2edf14`, message-nexus `2192306`,
  harness-nexus-library `1baa0d9`, signal `f8483cd`, nexus `7708f8f`,
  translator `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`.

## 1.1.5 — a revision: harness-nexus 1.5.0; every Failed told; nothing for the tests alone

**Nothing moves together.** No contract, no file format and no greeting
changes: the Matrix file of 1.1.4 is read as it is, and a 1.1.4 peer and a
1.1.5 peer speak the same wire. Every member is 1.1.5. To harness-nexus 1.5.0
(claude-harness-nexus 0.5.0 stands), and the fixes of audit 6nbp N11 and N12.

| Greeting | 1.1.4 | 1.1.5 |
|---|---|---|
| public socket | `7020226852824623144` | `7020226852824623144` (unchanged) |
| meta socket | `8580158156383025873` | `8580158156383025873` (unchanged) |
| the Capsule, as this Nexus greets it | `3201765465725208255` | `3201765465725208255` (unchanged) |

- **A row writes no file.** The Matrix file is written only where the Matrix
  holds what cannot be read again: a session kept or kept no more, its pane,
  a reset kept or done, a configuration (`Matrix::changed_beyond_rows`, in
  place of `changed_beyond_offsets`). A session's state, tokens, work in
  flight and offset move the Matrix in memory alone and are written with the
  next of those, whole. At the start every session's rows after the offset
  written are read again (`Claude::begin` follows each session kept: one up
  is followed on, one down once, as an adopted one without a pane). A 1.1.4
  file holds what 1.1.4 wrote, the rows written with it; read again from its
  offset, nothing changes.
- **A List tells every session.** Each Herdr `Session` answers for its own
  panes: one the Capsule refuses or leaves unanswered has its sessions told
  as they were (reported on standard error), and the List is `Listed` with
  every session kept, where 1.1.4 answered the first refusal. After it, each
  session up whose Follow ended is followed again.
- **The Follow time bounds only a Follow let go.** Growth was answered at
  once already; the time is now documented, and shown, as set long (an hour
  in README's examples). The translator remembers a transcript once found,
  by its transcripts and session, and watches that file alone from then; it
  searches again only where the file is gone or cannot be read.
- **What agreed is kept.** A Stop or an End that crosses a reset holds; an
  immediate reset that cannot bring the harness up is refused (an
  `Unlaunchable` passed on); a loop that ended is followed again by the next
  List, Resume, HarnessReset or Configure.Transcripts, and nothing sooner.
  Harness-nexus 1.5.0's Send across a reset is Codex's: this Nexus has no
  Send.
- **N12, every Failed reaches a subscriber.** A newer `Failed` no longer
  replaces one a subscriber has not taken; the newest alone holds for
  `Changed` only.
- **N11, nothing for the tests alone.** `Claude::sessions_followed`,
  `Claude::in_progress`, `Claude::matrix`, `Claude::observed` and
  `Subscribers::subscriptions_held` are gone: the tests read what the Nexus
  tells through its signal, what it emits and calls, and its file. The
  literals: Claude's transcript words are each written once, in
  `claude::transcript` (a typed `Message`, its `Content` and `Item`, take the
  place of `"content"` and `"text"` written twice, and each row kind is
  matched once); `DEPTH` and `.jsonl` are Claude's layout, words of its
  interface, written there; the inotify read's room is the kernel's measure
  (`libc::inotify_event` and `NAME_MAX`) in place of 4096; the `.next` and
  `.created-<pid>` staging names are gone, each writer staging in a file
  `tempfile` names; `MATRIX_FILE_NAME` is this Nexus's own interface word,
  written once, in the wire.
- **Pins.** Unchanged: capsule-nexus `e2edf14`, message-nexus `2192306`,
  harness-nexus-library `1baa0d9`, signal `f8483cd`, nexus `7708f8f`,
  translator `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`.
  New: `tempfile` 3.27.0 (with `fastrand` and `once_cell`) in the wire, and
  `libc` 0.2 (already in the lock) in the contract under `claude`.

## 1.1.4 — a revision: one writer's staging, a failed deferred reset followed still, Resume in progress, List against what changed

**Nothing moves together.** No contract, no file format and no greeting
changes: the Matrix file of 1.1.3 is read as it is, and a 1.1.3 peer and a
1.1.4 peer speak the same wire. Every member is 1.1.4. The fixes of audit 6nbp
N1, N5, N6 and N7, to harness-nexus 1.4.0 and claude-harness-nexus 0.5.0.

| Greeting | 1.1.3 | 1.1.4 |
|---|---|---|
| public socket | `7020226852824623144` | `7020226852824623144` (unchanged) |
| meta socket | `8580158156383025873` | `8580158156383025873` (unchanged) |
| the Capsule, as this Nexus greets it | `3201765465725208255` | `3201765465725208255` (unchanged) |

- **N5, the configuration tool leaves the Nexus's staging file alone.**
  `MatrixFile::create` first looks for a Matrix file, and where one is there
  it writes nothing and answers `Present`. Otherwise it stages its archive
  under a name of its own, `<file>.created-<its process id>`, opened only
  where nothing has that name, never the `<file>.next` the Nexus's `write`
  stages in; then it hard-links it into place (the kernel still refuses where
  a file came there meanwhile) and removes its own name. One `Staging` type in
  the wire says where each writer stages.
- **N1, a deferred reset whose Close fails leaves the session followed.** The
  loop that began it goes on while the loop is current and the session's
  harness is up, as after a `Quiet` Follow, so no loop entry is left with no
  loop behind it; the failure is reported on standard error, as before. Where
  the reset brought a pane up, or left none, the loop ends as before.
- **N6, a Resume is marked in progress as a reset is.** The resets in progress
  become the resets and Resumes in progress (`Claude::in_progress`, in place
  of `Claude::resets_in_progress`): one per session, decided under the lock.
  A Resume or a HarnessReset that lands while one is in progress starts
  nothing, so two Resumes never start two panes. A Stop or an End that lands
  meanwhile supersedes the Resume: the pane its Start brought up is closed
  again, and what it drops is reported, by the one path that applies the
  Start of a reset or a Resume (`raised`). A superseded Resume answers
  `Resumed`, as a superseded reset answers `Reset`.
- **N7, a List applies the Capsule's answer against what changed.** It
  remembers the panes held when it asked, and under the second lock clears
  only such a pane the Capsule did not list; a pane a Resume or a reset
  started meanwhile is left as it is.
- **Pins.** Unchanged: capsule-nexus `e2edf14`, message-nexus `2192306`,
  harness-nexus-library `1baa0d9`, signal `f8483cd`, nexus `7708f8f`,
  translator `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`.

## 1.1.3 — the real message contract and Loom library, from message-nexus

**Move all peers together; a 1.1.2 peer does not greet.** Capsule 1.2.4 takes
its `message` and `loom` from message-nexus, and this Nexus follows it: the
Matrix file is unchanged and is read as it is, and no code of the Nexus
changes, so this is a revision. Every member is 1.1.3. The public socket
greets with `7020226852824623144` and the meta socket with
`8580158156383025873`, and the Capsule is greeted with `3201765465725208255`
(each printed from this build's `DIGEST`); the old values are refused with the
new digest. Move with Capsule 1.2.4.

| Greeting | 1.1.2 | 1.1.3 |
|---|---|---|
| public socket | `-6230798714045053707` | `7020226852824623144` |
| meta socket | `8367832338293513020` | `8580158156383025873` |
| the Capsule, as this Nexus greets it | `-3614506294519479433` | `3201765465725208255` |

- **The stand-ins give way to the real crates.** `capsule` is capsule-nexus
  1.2.4 (`e2edf143424337cc974f2da8ff99a016830988f7`, branch `notion-capsule`);
  `loom` 1.2.0 and `message` 0.1.0 are taken from message-nexus
  (`github.com/LiGoldragon/message-nexus`, rev
  `2192306ef1e1ab3716307fce382aa509b62f86fa`), in place of the stand-in crates
  of capsule-nexus 1.2.3. `ThreadName` is the same type, moved whole; `Message`
  is the real one (`Order`, `Question`, `Verbatim`, `Paraphrased`, `Notice`,
  `Result`, each a `Letter`), which this Nexus names only through the Capsule's
  contract. The lock holds one of each crate.
- **Greetings.** The public signal's digest composes the loom's, which moves;
  the meta digest composes the signal's and moves with it. The generated
  contract code is unchanged (checked against Ethos Zero 41, `ab7a180`, by the
  flake's generated-contract checks).
- **Pins.** capsule-nexus `e2edf14`, message-nexus `2192306`;
  harness-nexus-library `1baa0d9`, signal `f8483cd`, nexus `7708f8f`,
  translator `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`,
  as before.

## 1.1.2 — a revision: a Follow time of zero or less is not kept

**Nothing moves together.** No contract, no file format and no greeting
changes: the Matrix file of 1.1.0 and 1.1.1 is read as it is (one whose Follow
time is zero or less is refused, which the 1.1 line allowed), and a 1.1.1 peer
and a 1.1.2 peer speak the same wire. Every member is 1.1.2. To harness-nexus
1.4.0, as it bears on this Nexus, with claude-harness-nexus 0.5.0 otherwise.

| Greeting | 1.1.1 | 1.1.2 |
|---|---|---|
| public socket | `-6230798714045053707` | `-6230798714045053707` (unchanged) |
| meta socket | `8367832338293513020` | `8367832338293513020` (unchanged) |
| the Capsule, as this Nexus greets it | `-3614506294519479433` | `-3614506294519479433` (unchanged) |

- **`Configure.FollowTime` of zero or less is `Unconfigured`.** Nothing
  changes, in the file or in memory; the Nexus says so on standard error.
- **A first configuration that has one does not start the Nexus.** The Matrix
  file is refused when it is read (`MatrixFileError::FollowTimeNotKept`), so
  the Nexus does not start and says why on stderr; and the configuration tool
  refuses to write it, writing nothing.
- **One place says what is kept.** `claude_harness::FollowTime::is_kept`
  (above zero) is used by the Configure, the file's reading and its creation.
- The pins are unchanged: harness-nexus-library `1baa0d9`, capsule-nexus
  `7710542` (Capsule 1.2.3), signal `f8483cd`, nexus `7708f8f`, translator
  `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`.

## 1.1.1 — a revision: the tests move to claude-harness-nexus-tests

**Nothing moves together.** No contract, no file format and no behaviour
changes: the Matrix file of 1.1.0 is read as it is, and a 1.1.0 peer and a
1.1.1 peer speak the same wire. Every member is 1.1.1. Audit A4, vision
testing: a repository's tests live in a repository of their own, apart from
the code they test.

| Greeting | 1.1.0 | 1.1.1 |
|---|---|---|
| public socket | `-6230798714045053707` | `-6230798714045053707` (unchanged) |
| meta socket | `8367832338293513020` | `8367832338293513020` (unchanged) |
| the Capsule, as this Nexus greets it | `-3614506294519479433` | `-3614506294519479433` (unchanged) |

- **The tests move.** Every `#[cfg(test)]` module (the daemon's, its
  subscribers', the wire's, the Matrix file's, the transcript's and the
  minting's), `crates/translator/tests/` and `proof/live-claude.sh` are
  removed, and are in claude-harness-nexus-tests, which takes these crates by
  git at a pinned commit and runs every one of them, each scenario in a
  sandbox of its own. The dev-dependencies of the translator and the wire go
  with them.
- **What the tests need, exposed.** Three readings of what the Nexus holds,
  which its tests read inside the crate before:
  `Claude::sessions_followed()`, every session a loop follows now;
  `Claude::resets_in_progress()`, every session whose harness reset is in
  progress; and `Subscribers::subscriptions_held()`, how many subscriptions
  are held. The transcript's `found` stays private: its test reads it
  through `follow`.
- **The gate.** `checks.default` keeps `cargo fmt`, each member built with
  every feature and linted by clippy over every target, its documentation,
  `Cargo.nix`, the crate pins and the generated contracts; the member checks
  are the base's own check on every feature, which runs no test.
- The pins are unchanged: harness-nexus-library `1baa0d9`, capsule-nexus
  `7710542` (Capsule 1.2.3), signal `f8483cd`, nexus `7708f8f`, translator
  `ec49803` and `1c5c8f1`, datom-codec `f95ddde`, protos `e1d7e96`.

## 1.1.0 — a subversion: the Follow time, Unconfigured, one writer, the newest alone, Failed and background work

**Move all peers together; a Matrix file of an earlier format is refused.** The
Matrix file's format changes (its configuration gains the Follow time), so this
is a subversion. The 1.0 line ran only in test places, so nothing is upgraded:
the Nexus does not start on an earlier file, and the place gets a new file from
`claude-harness-configuration`. The meta signal changes, so its greeting changes; the public
signal's Ethos is unchanged, and so is its greeting. The emission changes, so
the Nexus and its translator move together, as the pair launches them. Every
member is 1.1.0. To Notion claude-harness-nexus 0.5.0 and harness-nexus 1.3.0,
fixing what was left of the tranche 2 audit's Claude section.

| Greeting | 1.0.3 | 1.1.0 |
|---|---|---|
| public socket | `-6230798714045053707` | `-6230798714045053707` (unchanged) |
| meta socket | `-5858623103051324263` | `8367832338293513020` |
| the Capsule, as this Nexus greets it | `-3614506294519479433` | `-3614506294519479433` (unchanged) |

- **The Follow time** (audit A2, Claude 2; Notion 0.5.0). The emission's
  `Follow.{ Transcripts SessionId Offset Milliseconds }` carries the time it
  may wait (`Milliseconds` from the Capsule's signal), and `Following` gains
  `Quiet`. The translator waits on its inotify watch for that time at most:
  growth by a whole line answers `Followed` at once, the time passing with no
  growth answers `Quiet`, which changes nothing and keeps no offset. The
  Nexus emits Follow again only while the session is kept and its harness is
  up (it has a pane); otherwise the loop ends. A Follow of a stopped or ended
  session no longer waits for good, so no loop, connection, translator thread
  or inotify instance leaks. No other mechanism ends a Follow. The meta
  `Set` gains `FollowTime.Milliseconds`
  (`claude-harness-meta 'Configure.FollowTime.60000'`), and the Matrix's
  `Configuration` is `{ Transcripts Session Milliseconds }`.
- **A Matrix file of an earlier format is refused.** There is no upgrade of
  the 1.0 file. A file that does not restore as the current `Matrix` is
  refused at open, the Nexus does not start and says why on stderr, and the
  place gets a new file from `claude-harness-configuration`, with the Follow
  time set there (`Configure.FollowTime` sets another, running). No time is
  written in code and none is borrowed, such as the pair's frame deadline. The
  nexus library offers no file that begins with the digest of the type it
  holds, so an earlier file is told only by failing to restore. A 1.0 Nexus
  cannot read a 1.1 file.
- **`Unconfigured`** (D5). A meta `Configure` whose Matrix cannot be written
  answers `Unconfigured`, a bare output after `Configured`; nothing changes,
  in the file or in memory.
- **One writer of the Matrix file** (Claude 9). Only the Nexus writes it.
  `claude-harness-configuration` writes one only where there is none, the
  first configuration (archived beside, then hard-linked into place, which the
  kernel refuses where a file is there), and otherwise refuses and says so; it
  no longer replaces the configuration of a file that is there. Its datom
  takes the Follow time third: `'{ /home/li/.claude/projects main 60000 }'`.
- **What a subscriber is told** (Claude 7, `SUBSCRIBER_CAPACITY`).
  `Subscribed` once, then `Changed` and `Failed`. A subscriber that has not
  yet taken a session's last `Changed` is given that session's newest alone
  (its last `Failed` likewise), so nothing queues and no number bounds it; a
  subscriber is never handed every session anew. The shared `nexus`
  Publisher cannot do this (it keeps changes in order up to a capacity and
  re-sends the state as `Lagged`), so the subscribers are kept in this
  repository (`crates/daemon/src/subscribers.rs`); `nexus-serving` carries
  the stream unchanged, and no shared change was made. `SUBSCRIBER_CAPACITY`
  is gone. `futures-util`, already in the lock, is now a dependency of the
  Nexus crate (it was a dev-dependency).
- **Failed** (D4). An `assistant` row with `isApiErrorMessage` true and
  `stop_reason` not `tool_use` is the turn's end and gives the library's
  `Event::Failed`, its text `message.content[0].text`; its synthetic usage
  counts no tokens. The Nexus publishes `Failed.{ SessionId Failure }` to
  subscribers beside the `Changed`. An error row with `stop_reason`
  `tool_use`, a broken stream Claude recovers from, means nothing.
- **Background work** (D3). A `user` row's `toolUseResult` starts work:
  `backgroundTaskId` (a shell), `status` `async_launched` with `agentId` (a
  subagent), `taskId` with `persistent` and `timeoutMs` (a monitor); a
  `queue-operation` `enqueue` whose content is a `<task-notification>` holding
  a `<status>` ends each `<task-id>` in it, skipping `__orphan_summary__:` and
  `s` ids. They give `WorkStarted.WorkId` and `WorkEnded.WorkId`, kept in
  `Kept`'s `⟦ WorkId ⟧`, so a turn that ends with work in flight is Waiting.
- **Pins.** Unchanged: harness-nexus-library 1.0.2 at `1baa0d9`;
  `capsule-contract`, `loom` and `message` 1.2.3 at capsule-nexus `7710542`;
  the translator libraries at `1c5c8f1` and shared-translator at `ec49803`.
  The contracts are regenerated with Ethos Zero `ab7a180`, as before:
  `meta.rs`, `matrix.rs` and `emission.rs` change, `signal.rs` does not.
- **Tests.** Updated in place: the rows for a failed turn and for background
  work; a quiet Follow (the transcript absent, a partial line, another
  session's growth, no time at all); a quiet Follow emitted again while up
  and the loop's end once down; an adopted session without a pane, quiet,
  followed no more; the Follow time read into each Follow; `Unconfigured`
  changing nothing; a subscriber given each session's newest alone, and
  `Failed` beside the `Changed`; a 1.0 file refused and left as it is; the tool refusing a file that is
  there; the meta datoms of `FollowTime` and `Unconfigured`.

## 1.0.3 — a revision: the strict transitions, resets under one lock, and the Matrix written on change

**Move all peers together, and the Capsule to 1.2.1 or later; a 1.0.2 peer
does not greet.** The Matrix's format is unchanged (no type in it moved, and
its file reads as before), so this is a revision. The contracts' own Ethos is
unchanged, but each greeting covers the Capsule's contract it imports, which
moved at Capsule 1.2.1:

| Greeting | 1.0.2 | 1.0.3 |
|---|---|---|
| public socket | `-4365662980378967752` | `-6230798714045053707` |
| meta socket | `-3797420828375796492` | `-5858623103051324263` |
| the Capsule, as this Nexus greets it | `3492370245616432822` | `-3614506294519479433` |

Every member is 1.0.3.

- **Pins** (tranche 2 audit, A1 and Claude 1): harness-nexus-library 1.0.2
  at `1baa0d9` (from 1.0.0 at `27361f3`), whose `State::after` follows the
  diagram of harness-nexus 1.3.0 strictly; `capsule-contract`, `loom` and
  `message` 1.2.3 at capsule-nexus `7710542` (from 1.2.0 at `8209436`), which
  pins the same library and the translator libraries at `1c5c8f1`, as here.
  One version of each is in the lock. No test of this Nexus relied on a loose
  transition, so none changed with the diagram.
- **Resets under one lock** (Claude 5; Notion claude-harness-nexus 0.4.0). A
  reset, at once or kept for the next Rested, is decided and marked in
  progress under the lock that holds the Matrix; its Close and its Start are
  applied under it against what landed meanwhile. A `Stop` or an `End` takes
  the Matrix to its end at once and supersedes a reset in progress, which
  starts nothing more and closes again a pane it started; the `Stop` or `End`
  then closes nothing itself. A `Resume` or a `HarnessReset` that lands while
  a reset is in progress starts nothing. `HarnessReset` answers `Reset` when
  the reset is done or kept. A kept reset whose Start fails leaves the pane
  `None`, told by the `Changed` of its Close, not `Failed`. What a reset path
  drops (a kept reset that failed, a reset superseded, a pane closed again, a
  pane whose Close failed) is reported on standard error.
- **The Matrix written on change** (A3, Claude 6). The file is written only
  when the Matrix tells more than the file beyond the offsets; a Follow that
  moved only the offset costs no write, and its offset is written with the
  next change of anything else. If the Nexus dies between, it reads those
  rows again from the offset written; they changed nothing the first time and
  change nothing again, so only the reading is repeated.
- **Tests.** A Stop or End during a reset's Close, a Stop during its Start, a
  HarnessReset and a Resume during a reset, the `Changed` of a kept reset the
  Capsule finds unlaunchable, a Follow that moves only the offset, and the
  Matrix's comparison beyond the offsets.

## 1.0.2 — a revision: Stop and End change the Matrix, and an ended Follow is set going again

**Nothing to move.** The Matrix and both contracts are unchanged: the public
socket still greets with `-4365662980378967752` and the meta socket with
`-3797420828375796492`, before and after; the Capsule is greeted with
`3492370245616432822` as before. Every member is 1.0.2.

- **Stop and End, whatever the Close answers** (tranche 2 audit, Claude 3). A
  `Stop` takes the session's pane to `None` and an `End` takes the session out
  of `Sessions` even when the Capsule answers `Unclosed` or goes unobserved;
  the refusal is still the answer (`Refused.n`, `Unobserved`), as the
  Capsule's own abandoning does. A pane already gone no longer holds its
  session un-Stoppable and un-Endable until a `List`.
- **An ended Follow, set going again** (Claude 4). A Follow that is refused or
  unobserved still ends its loop. It is set going again, while the session
  has a pane, by a `List` that still lists the pane (as before), a `Resume` of
  the session, a `HarnessReset` of it that waits for its next Rested, and a
  meta `Configure` of the transcripts. Nothing restarts a loop on its own end,
  so no timer is needed and nothing spins.
- **Tests.** A Stop and an End whose Close is `Unclosed`, unanswered or
  unsubmitted answer so and change the Matrix; an ended Follow is quiet, and
  is emitted again by a Resume, a Configure of the transcripts and a waiting
  HarnessReset, whose reset then fires.

## 1.0.1 — a revision: to Notion claude-harness-nexus 0.3.0

**Move all peers together; a 1.0.0 peer does not greet.** The Matrix is
unchanged (its file reads as before); the public signal gains an output, so
both greetings change. Every member is 1.0.1. The Capsule must be at 1.2.0
(capsule-nexus 1.5.0) or later.

- **`Unlaunchable`**, a bare output of the Claude signal. A Capsule's
  `Unlaunchable`, answered to a Start whose model has no Latest there, is
  answered `Unlaunchable` from a `Start`, a `Resume` and a `HarnessReset`
  carried out at once; it was `Refused.0`, and `UNLAUNCHABLE` is gone. A
  `HarnessReset` carried out later, at the session's next Rested, has no
  caller: its `Unlaunchable` is reported on standard error, as a failed
  deferred reset is, the session stays without a pane, and `Resume` brings it
  up.
- **Pins**: the Capsule's `capsule-contract`, `loom` and `message` at
  capsule-nexus 1.2.0 (`8209436`, 1.2.0 each, from 1.1.2); translator-client
  0.9.0 (unchanged), translator-contract 0.6.0 and translator-serving 0.14.0
  at translator `1c5c8f1` (from `d59fb48`); shared-translator stays at
  `ec49803`. One version of each is in the lock.
- **Contracts**: the signal's Ethos adds `Unlaunchable` after `Unknown`, and
  its generated module is regenerated; the meta, matrix and emission modules
  are as they were.
- **Greetings.** The public socket greets with `-4365662980378967752` and the
  meta socket with `-3797420828375796492`; the 1.0.0 greetings
  (`6754213575370146147`, `140230331346069026`) are refused with the new
  digest. The Capsule is greeted with its own public signal, now
  `3492370245616432822`.
- **Tests.** The mapping of the Capsule's `Unlaunchable` is tested for a
  `Start`, and for a deferred reset, which leaves no pane and waits no more;
  the signal's datom round trip covers `Unlaunchable`.

## 1.0.0 — a new version line: the rewrite from Notion claude-harness-nexus 0.2.0

**A new Nexus, not an upgrade of the one before it** (0.8.x). It is built from
the vision alone and keeps nothing of the earlier implementation: its crates,
its hook, its stores, its sockets and its configuration are all new. Move
nothing across; start it with `claude-harness-configuration` and
`claude-harness-pair`.

- **Members**: `claude-harness-contract` (lib `claude_harness`),
  `claude-harness-nexus-wire`, `claude-harness-nexus` (the Nexus) and
  `claude-harness-nexus-translator`, each 1.0.0.
- **Contracts**: Notion's four Ethos blocks (signal, meta, matrix, emission),
  exactly as written, generated together with Ethos Zero 41 (`ab7a180`).
- **Imports**: harness-nexus-library 1.0.0 (`27361f3`); the Capsule's `Pane`,
  `Session`, `Model`, `Directory` and `Harness`, its `loom` and its `message`,
  from capsule-nexus `91de1dc`.
- **The envelope**: the bare signal, with the identity `Enveloping`; no
  `Call.{ Caller … }`, no `Failed` string.
- **The Capsule is called by Signal**, Nexus to Nexus, from the Nexus itself
  (`nexus-querying`, one connection for each call), and not through its
  translator: vision translator 0 draws a Nexus's call to another as signal,
  directly, never a translator. Its socket is `capsule.sock` in the place's
  runtime directory; the Notion's meta `Set` has no field for it.
  The Capsule must be at 1.1.1 or later, whose public socket takes its signal
  bare.
- **The Matrix is kept**: one signal file in the state directory, rewritten
  whole before each answer that changed it. A session outlives a restart.
- **Following**: a loop per session with a pane, one Follow outstanding, each
  event applied with `State::after`; a subscription is a stream of
  `Subscribed` and `Changed`. `Failed` is declared and produced by nothing:
  no row of Claude's transcript is a failure.
- **Pins**: nexus `7708f8f`, signal `f8483cd`, translator `d59fb48`
  (contract, serving, client) and `ec49803` (shared translator), datom-codec
  `f95ddde`, protos `e1d7e96`.
