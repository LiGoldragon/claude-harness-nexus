## 0.8.1 — Claude observations on nexus

The daemon, translator and domain library ship together at 0.8.1. Claude now
uses the shared Nexus listener, subscription-state and emission outcome types;
it no longer runs a process manager or depends on process-library.

Both witnesses, hooks and transcript rows, publish every event as Changed
except a TurnEnded received while the turn is already Rested or Waiting.
Two prompt submissions therefore produce two Changed frames.

The subscriber and Prepare contracts, framing, socket names and Place arguments
are unchanged. Records still uses the original 0.8.0 archive and filename;
observations, watch offsets, hooks, hook client and row count reopen in place.
The trace now records calls, row batches, changes and preparation outcomes in
a versioned domain archive. claude-harness-trace reads that archive. No process
trace is written or converted; existing process trace files remain untouched.

Paired bootstrap and the shared exchange wire are not part of this release.
They belong to the next version, coordinated with Flow's client move.
