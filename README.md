# claude-harness-nexus

The Claude Harness Nexus 1.2.0: the Nexus that keeps the sessions of Claude
Code, each in a pane of the Capsule's Herdr session, their state read from
Claude's transcripts, and the translator that is the only part to read them.
Drawn whole from Notion claude-harness-nexus 0.2.0, brought to 0.3.0 (with
harness-nexus 1.2.0, translator 0.2.0 and capsule-nexus 1.5.0), its resets
carried as 0.4.0 keeps them, and to 0.5.0 (harness-nexus 1.3.0): each Follow
carries its own time; and to harness-nexus 1.5.0: a row writes no file, and
a List tells every session whatever one Herdr session answers. Nothing of the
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
Failed.{ … }
```

```sh
claude-harness-meta 'Configure.Transcripts./example/claude/projects'
Configured.Transcripts./example/claude/projects
claude-harness-meta 'Configure.Session.main'
Configured.Session.main
claude-harness-meta 'Configure.FollowTime.3600000'
Configured.FollowTime.3600000
```

A `Configure` whose Matrix file cannot be written answers `Unconfigured`, and
changes nothing; so does a `Configure.FollowTime` of zero or less, which is not
kept. A `List` is answered `Listed` with every session: a Herdr session the
Capsule does not list, refusing or giving no answer, has its sessions told as
they were.

## The workspace

| Crate | What it holds |
|---|---|
| `crates/contract` | `claude-harness-contract` (lib `claude_harness`): the public `signal`, the `meta` signal, the `matrix` and the `emission`, each generated whole from its Ethos; under `claude`, every Claude word: the transcript follower, its rows read into events, and the minting of a session's id |
| `crates/wire` | the Nexus's name and sockets, the Capsule's name and the path of its socket in a place, and the Matrix and the file it is kept in |
| `crates/daemon` | `claude-harness-nexus`: the Matrix behind a mutex, answered over the two sockets, a loop per session that is up, the Capsule called by Signal, every other effect an emission |
| `crates/translator` | `ClaudeHarnessTranslator` and the bins `claude-harness`, `claude-harness-meta`, `claude-harness-translator`, `claude-harness-pair`, `claude-harness-place` and `claude-harness-configuration` |
| (dependencies) | `harness`: harness-nexus-library 1.1.0 at `66a018e`; `capsule`: the Capsule's contract, from capsule-nexus 1.3.1 at `f779ba5`; `loom` and `message`: the Loom's library 1.3.0 and the message contract 0.2.0, from signal-message-nexus at `865d0e4`; `signal` 18.0.0 at `1ba7c85`, `nexus` 0.18.0 at `b066d9d`, the translator root at `6c878ba` and its client, contract and serving at `ff0629a`, Ethos Zero 52.0.1 at `ffd49c2` |

The Nexus makes no string and works on none, and holds no serde, no JSON and
no transcript: it links the contract without `claude`.

## Starting it

The Capsule Nexus must be running in the same place, at 1.2.1 or later: this
Nexus calls its public socket, `capsule.sock` in the place's runtime
directory, with the bare Capsule signal.

The Nexus does not start without its Matrix: an archive of
`claude_harness::matrix` in `claude-harness-matrix.signal`, in the place's
state directory. Write the first one with the translator's tool, then start
the pair:

```sh
claude-harness-configuration "$state/claude-harness-matrix.signal" \
  '{ /home/li/.claude/projects main 3600000 }'
claude-harness-pair '{ main <runtime> <state> }' claude-harness-nexus claude-harness-translator 70000 8388608 25 1048576 64
```

The three fields are the directory Claude keeps its transcripts under (each
session's is `<project directory>/<session id>.jsonl`), the Herdr session a
pane is started in from now on, and the Follow time, in milliseconds. Growth
is answered at once, whatever the time: the time bounds only how long a
Follow outlasts a session let go, stopped, reset or ended, and a quiet
session wakes once each time it passes, so it is set long (an hour, above).
It is above zero. A first configuration whose Follow time is zero or less is
refused by the tool, and a file that has one is refused when the Nexus starts.
The tool writes a file only where there is none, and refuses where one is
there: from then on the Nexus alone writes it, and each is changed while
running by `claude-harness-meta`. A file of an earlier format (a 1.0 file) is
refused when the Nexus starts: it does not start, it says why on stderr, and
the place gets a new file from this tool, the Follow time set there.

## Proof

The tests live apart, in
[claude-harness-nexus-tests](https://github.com/LiGoldragon/claude-harness-nexus-tests),
which takes these crates by git at a pinned commit: the Nexus against a
scripted Capsule and emitter, a Capsule on a socket of its own, transcript
files and the package's configuration tool, each scenario in a sandbox of its
own; no live Claude. Its `proof/live-claude.sh` is the live proof, on a herdr
session of four random letters, a Capsule pair and this Nexus's pair; it
starts a Claude session on `Haiku.Low`, lists, subscribes, stops, resumes,
resets and ends it. It has not been run.

This repository's `checks.default` is its gate: `cargo fmt`, each member
built with every feature and linted by clippy over every target
(`-D warnings`), its documentation built, `Cargo.nix` and the crate pins
checked, and each generated contract compared with what Ethos Zero
52.0.1 generates (the flake input is named by revision).
