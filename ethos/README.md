The Signal, meta Signal, Emission, Library and Memory roots use the forms of
ethos-zero 31.1.0 (6e67995). Their Rust types live in
`claude-harness-library/src/generated/`:

```sh
ethos-zero 'Generate.{ [ «ethos/signal.ethos» «ethos/meta.ethos» «ethos/emission.ethos» «ethos/library.ethos» «ethos/memory.ethos» ] «claude-harness-library/src/generated» }'
```

The ordinary contract carries Report and Listening, the meta contract Configure,
and the Emission carries Follow and Install. Memory's Watch keeps its original
rkyv layout. Subscribe and Prepare still belong to signal-harness and
signal-claude-prepare. The binary envelopes, caller identity and domain trace are generated from
library.ethos. Started carries UnixEpochNanoseconds. The generated check
recreates all five modules with the pinned generator and compares them to
the committed files.
