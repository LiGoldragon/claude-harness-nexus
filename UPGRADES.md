# Upgrades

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
