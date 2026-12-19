# Upgrades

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
