#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    unused_extern_crates,
    clippy::type_complexity
)]
#[rustfmt::skip]
extern crate alloc;
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Observed {
    pub session_id: harness::SessionId,
    pub thread_name: loom::ThreadName,
    pub model: capsule::signal::Model,
    pub state: harness::State,
    pub tokens: harness::Tokens,
    pub pane_option: core::option::Option<capsule::signal::Pane>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Start_Data {
    pub thread_name: loom::ThreadName,
    pub model: capsule::signal::Model,
    pub directory: capsule::signal::Directory,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Adopt_Data {
    pub session_id: harness::SessionId,
    pub thread_name: loom::ThreadName,
    pub model: capsule::signal::Model,
    pub directory: capsule::signal::Directory,
    pub pane_option: core::option::Option<capsule::signal::Pane>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Input {
    Start(Start_Data),
    Adopt(Adopt_Data),
    Stop(harness::SessionId),
    Resume(harness::SessionId),
    HarnessReset(harness::SessionId),
    End(harness::SessionId),
    List,
    Subscribe,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Failed_Data {
    pub session_id: harness::SessionId,
    pub failure: harness::Failure,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Output {
    Started(harness::SessionId),
    Adopted,
    Stopped,
    Resumed,
    Reset,
    Ended,
    Listed(alloc::vec::Vec<Observed>),
    Subscribed(alloc::vec::Vec<Observed>),
    Changed(Observed),
    Failed(Failed_Data),
    Unknown,
    Unlaunchable,
    Refused(i64),
    Unobserved(nexus::Unobserved),
}
#[rustfmt::skip]
#[allow(clippy::result_large_err, clippy::ptr_arg, clippy::borrowed_box)]
pub trait Answering {
    fn start(
        &self,
        start: &Start_Data,
    ) -> core::result::Result<harness::SessionId, Output>;
    fn adopt(&self, adopt: &Adopt_Data) -> core::result::Result<(), Output>;
    fn stop(&self, session_id: &harness::SessionId) -> core::result::Result<(), Output>;
    fn resume(
        &self,
        session_id: &harness::SessionId,
    ) -> core::result::Result<(), Output>;
    fn harness_reset(
        &self,
        session_id: &harness::SessionId,
    ) -> core::result::Result<(), Output>;
    fn end(&self, session_id: &harness::SessionId) -> core::result::Result<(), Output>;
    fn list(&self) -> core::result::Result<alloc::vec::Vec<Observed>, Output>;
    fn subscribe(&self) -> core::result::Result<alloc::vec::Vec<Observed>, Output>;
}
#[rustfmt::skip]
pub trait Answerable {
    type Answer;
    fn answer<Nexus: Answering>(&self, nexus: &Nexus) -> Self::Answer;
}
#[rustfmt::skip]
impl Answerable for Input {
    type Answer = Output;
    fn answer<Nexus: Answering>(&self, nexus: &Nexus) -> Output {
        match self {
            Input::Start(carried) => {
                nexus.start(carried).map_or_else(|refusal| refusal, Output::Started)
            }
            Input::Adopt(carried) => {
                nexus.adopt(carried).map_or_else(|refusal| refusal, |()| Output::Adopted)
            }
            Input::Stop(carried) => {
                nexus.stop(carried).map_or_else(|refusal| refusal, |()| Output::Stopped)
            }
            Input::Resume(carried) => {
                nexus
                    .resume(carried)
                    .map_or_else(|refusal| refusal, |()| Output::Resumed)
            }
            Input::HarnessReset(carried) => {
                nexus
                    .harness_reset(carried)
                    .map_or_else(|refusal| refusal, |()| Output::Reset)
            }
            Input::End(carried) => {
                nexus.end(carried).map_or_else(|refusal| refusal, |()| Output::Ended)
            }
            Input::List => nexus.list().map_or_else(|refusal| refusal, Output::Listed),
            Input::Subscribe => {
                nexus.subscribe().map_or_else(|refusal| refusal, Output::Subscribed)
            }
        }
    }
}
#[rustfmt::skip]
impl ::signal::Contracted for Observed {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1154882614861326087i64),
        &[
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::loom::ThreadName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Model as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::State as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::Tokens as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Pane as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Input {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(4511239700451756163i64),
        &[
            <::loom::ThreadName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Model as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Directory as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::loom::ThreadName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Model as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Directory as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Pane as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Greeting for Input {
    const GREETING: ::signal::ContractDigest = ::signal::Handshake::composed(
        <Input as ::signal::Contracted>::CONTRACT_DIGEST,
        &[<Output as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Output {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-8907811970886434447i64),
        &[
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <Observed as ::signal::Contracted>::CONTRACT_DIGEST,
            <Observed as ::signal::Contracted>::CONTRACT_DIGEST,
            <Observed as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <::nexus::Unobserved as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
