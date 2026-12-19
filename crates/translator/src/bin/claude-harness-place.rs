use nexus_exchange::{
    Admission, FrameCapacityBytes, FrameDeadlineMilliseconds, RetryDelayMilliseconds,
};
use shared_translator::{
    FrameCapacity, FrameWriting, PeerIdentity, ProcessId, Signalizable, UserId,
};
use std::{env, io};
use translator_serving::{
    Budgeting, DepthLimit, InstanceId, NexusBootstrap, NodeLimit, TextLimits, TranslatorBootstrap,
    ValidTextBudget,
};

fn integer(value: Option<String>, name: &str) -> Result<i64, Box<dyn std::error::Error>> {
    value
        .ok_or_else(|| name.to_owned())?
        .parse()
        .map_err(Into::into)
}

enum Target {
    Core(PeerIdentity),
    Translator,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let place_text = arguments.next().ok_or("PLACE")?;
    let target = arguments.next().ok_or("TARGET (Core or Translator)")?;
    let target = match target.as_str() {
        "Core" => Target::Core(PeerIdentity {
            user_id: UserId(integer(arguments.next(), "PEER_USER_ID")?),
            process_id: ProcessId(integer(arguments.next(), "PEER_PROCESS_ID")?),
        }),
        "Translator" => Target::Translator,
        _ => return Err("TARGET must be Core or Translator".into()),
    };
    let admission = Admission {
        frame_deadline_milliseconds: FrameDeadlineMilliseconds(integer(
            arguments.next(),
            "FRAME_DEADLINE_MILLISECONDS",
        )?),
        frame_capacity_bytes: FrameCapacityBytes(integer(
            arguments.next(),
            "FRAME_CAPACITY_BYTES",
        )?),
        retry_delay_milliseconds: RetryDelayMilliseconds(integer(
            arguments.next(),
            "RETRY_DELAY_MILLISECONDS",
        )?),
    };
    claude_harness_nexus_wire::ValidAdmission::try_from(&admission)
        .map_err(|message| format!("invalid admission: {message}"))?;
    let place = shared_translator::decode::<shared_translator::Place>(
        &place_text,
        &mut ValidTextBudget::MAXIMUM.budget(),
    )
    .map_err(|error| format!("{error:?}"))?;
    shared_translator::placement::validate_place_name(&place.place_name.0)?;
    let mut output = io::stdout();
    match target {
        Target::Core(peer_identity) => {
            let instance_id = InstanceId(arguments.next().ok_or("INSTANCE_ID")?);
            output.write_frame(
                &NexusBootstrap {
                    place,
                    admission,
                    peer_identity,
                    instance_id,
                }
                .signalize()?,
                FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES),
            )?
        }
        Target::Translator => {
            let text_limits = TextLimits {
                node_limit: NodeLimit(integer(arguments.next(), "TEXT_NODE_LIMIT")?),
                depth_limit: DepthLimit(integer(arguments.next(), "TEXT_DEPTH_LIMIT")?),
            };
            output.write_frame(
                &TranslatorBootstrap {
                    place,
                    admission,
                    text_limits,
                }
                .signalize()?,
                FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES),
            )?;
        }
    }
    if arguments.next().is_some() {
        return Err("unexpected bootstrap argument".into());
    }
    Ok(())
}
