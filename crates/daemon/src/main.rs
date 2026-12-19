use claude_harness_nexus::{
    AcceptedPublic, CapsuleLane, Claude, MetaConnection, PublicConnection, TranslatorLane,
};
use claude_harness_nexus_wire::matrix_file::MatrixFile;
use nexus_serving::{
    BootstrapReading, ConnectionServing, Listeners, Listening, MetaServing, NexusBootstrap,
};
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let place = {
        let mut input = std::io::stdin().lock();
        let bootstrap = NexusBootstrap::read_bootstrap(&mut input)?;
        drop(input);
        nix::unistd::close(0)?;
        bootstrap
    };
    let admission = claude_harness_nexus_wire::ValidAdmission::try_from(&place.admission)
        .map_err(|message| format!("invalid Nexus bootstrap admission: {message}"))?;
    shared_translator::placement::validate_place_name(&place.place.place_name.0)?;
    shared_translator::placement::Preparable::prepare_for_start(&place.place)
        .map_err(|error| format!("place preparation failed: {error}"))?;
    // The Nexus does not start without its Matrix: the file in its place's
    // state directory, whose configuration names the transcripts, the
    // Session the panes are started in and the Follow time. A file of an
    // earlier format is refused, and the Nexus does not start: the place gets
    // a new file from claude-harness-configuration.
    let matrix_file = MatrixFile::in_state(&shared_translator::placement::state_path(&place.place));
    let matrix = matrix_file
        .read()
        .map_err(|error| format!("Claude Harness Nexus has no configuration: {error}"))?;
    let listeners = Listeners::<claude_harness_nexus_wire::ClaudeHarnessNexus>::bind(
        &place.place,
        admission,
        place.peer_identity,
    )?;
    let claude = Claude::new(
        matrix,
        matrix_file,
        TranslatorLane::new(listeners.paths(), admission),
        CapsuleLane::new(
            claude_harness_nexus_wire::capsule_socket(&place.place),
            admission,
        ),
        admission,
    );
    // The sessions kept up when the Nexus last ran are followed again.
    claude.begin();
    // Both sockets' connections run on this runtime; the accepting stays on
    // threads of its own.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let listeners = Arc::new(listeners);

    let meta_listeners = Arc::clone(&listeners);
    let meta_claude = Arc::new(claude.clone());
    let meta_runtime = runtime.handle().clone();
    std::thread::spawn(move || loop {
        match meta_listeners.accept_meta() {
            Ok(stream) => {
                meta_runtime.spawn(MetaConnection::serve(
                    stream,
                    Arc::clone(&meta_claude),
                    meta_listeners.admission(),
                ));
            }
            Err(error) => {
                eprintln!("Claude Harness Nexus meta listener failed permanently: {error}");
                std::process::exit(1);
            }
        }
    });

    // The Matrix is read: the public socket opens, which its accepting waits
    // for.
    let public = listeners.stage_public()?;
    listeners.publish_public(public);
    let bounds = claude.bounds();
    loop {
        let accepted: AcceptedPublic = match listeners.accept_public(&claude) {
            Ok(accepted) => accepted,
            Err(error) => {
                return Err(format!(
                    "Claude Harness Nexus public listener failed permanently: {error}"
                )
                .into());
            }
        };
        runtime.spawn(PublicConnection::serve(
            accepted.stream,
            (),
            claude.clone(),
            Arc::clone(&bounds),
        ));
    }
}
