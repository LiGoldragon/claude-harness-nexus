# claude-harness-nexus

The Claude Harness Nexus 1.0.3: the Nexus that keeps the sessions of Claude
Code, each in a pane of the Capsule's Herdr session, their state read from
Claude's transcripts, and the translator that is the only part to read them.
Drawn whole from Notion claude-harness-nexus 0.2.0, brought to 0.3.0 (with
harness-nexus 1.2.0, translator 0.2.0 and capsule-nexus 1.5.0), and its resets
carried as 0.4.0 keeps them (harness-nexus 1.3.0); nothing of the
implementation it replaces is kept.

## By hand

```sh
claude-harness 'Start.{
  { Harness Spiritual.Design }
  Fable.ExtraHigh
  /home/li/primary }'
Started.0b9f3c1e-5a7d-4e2b-9c41-7d2a6f8e1b30
claude-harness 'Adopt.{
  5c81d2f7-3a06-4e9b-b1d4-08f7a2c6e935
  { Capsule Spiritual.Design }
  Opus.High
  /home/li/primary
  Some.{ main 7 } }'
Adopted
claude-harness List
Listed.[
  { 0b9f3c1e-5a7d-4e2b-9c41-7d2a6f8e1b30
    { Harness Spiritual.Design }
    Fable.ExtraHigh
    Dry
    0
    Some.{ main 3 } }
  { 5c81d2f7-3a06-4e9b-b1d4-08f7a2c6e935
    { Capsule Spiritual.Design }
    Opus.High
    Flowing.Rested
    84210
    Some.{ main 7 } } ]
claude-harness 'HarnessReset.5c81d2f7-3a06-4e9b-b1d4-08f7a2c6e935'
Reset
claude-harness 'Stop.0b9f3c1e-5a7d-4e2b-9c41-7d2a6f8e1b30'
Stopped
claude-harness 'Resume.0b9f3c1e-5a7d-4e2b-9c41-7d2a6f8e1b30'
Resumed
claude-harness Subscribe
Subscribed.[ … ]
Changed.{ … }
```

```sh
claude-harness-meta 'Configure.Transcripts./example/claude/projects'
Configured.Transcripts./example/claude/projects
claude-harness-meta 'Configure.Session.main'
Configured.Session.main
```

## The workspace

| Crate | What it holds |
|---|---|
| `crates/contract` | `claude-harness-contract` (lib `claude_harness`): the public `signal`, the `meta` signal, the `matrix` and the `emission`, each generated whole from its Ethos; under `claude`, every Claude word: the transcript follower, its rows read into events, and the minting of a session's id |
| `crates/wire` | the Nexus's name and sockets, the Capsule's name and the path of its socket in a place, and the Matrix and the file it is kept in |
| `crates/daemon` | `claude-harness-nexus`: the Matrix behind a mutex, answered over the two sockets, a loop per session that is up, the Capsule called by Signal, every other effect an emission |
| `crates/translator` | `ClaudeHarnessTranslator` and the bins `claude-harness`, `claude-harness-meta`, `claude-harness-translator`, `claude-harness-pair`, `claude-harness-place` and `claude-harness-configuration` |
| (dependencies) | `harness`: harness-nexus-library 1.0.2 at `1baa0d9`; `capsule`, `loom` and `message`: the Capsule's contract and its stand-ins, from capsule-nexus 1.2.3 at `7710542` |

The Nexus makes no string and works on none, and holds no serde, no JSON and
no transcript: it links the contract without `claude`.

## Starting it

The Capsule Nexus must be running in the same place, at 1.2.1 or later: this
Nexus calls its public socket, `capsule.sock` in the place's runtime
directory, with the bare Capsule signal.

The Nexus does not start without its Matrix: an archive of
`claude_harness::matrix` in `claude-harness-matrix.signal`, in the place's
state directory. Write its configuration with the translator's tool, then
start the pair:

```sh
claude-harness-configuration "$state/claude-harness-matrix.signal" \
  '{ /home/li/.claude/projects main }'
claude-harness-pair '{ main <runtime> <state> }' claude-harness-nexus claude-harness-translator 70000 8388608 25 1048576 64
```

The two fields are the directory Claude keeps its transcripts under (each
session's is `<project directory>/<session id>.jsonl`) and the Herdr session a
pane is started in from now on; both are changed while running by
`claude-harness-meta`.

## Proof

`cargo test --workspace --all-features` runs the tests against a fake Capsule,
a fake emitter, a Capsule on a socket of its own and transcript files; no live
Claude. `proof/live-claude.sh` is the live proof, on a herdr session of four
random letters, a Capsule pair and this Nexus's pair; it starts a Claude
session on `Haiku.Low`, lists, subscribes, stops, resumes, resets and ends it.
It has not been run.
