# Upgrades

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
