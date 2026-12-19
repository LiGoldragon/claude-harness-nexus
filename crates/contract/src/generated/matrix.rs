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
pub struct Configuration {
    pub transcripts: harness::Transcripts,
    pub session: capsule::signal::Session,
    pub milliseconds: capsule::signal::Milliseconds,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Sessions(pub alloc::vec::Vec<Kept>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Kept {
    pub observed: super::signal::Observed,
    pub directory: capsule::signal::Directory,
    pub offset: harness::Offset,
    pub work_id_vector: alloc::vec::Vec<harness::WorkId>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Resets(pub alloc::vec::Vec<harness::SessionId>);
#[rustfmt::skip]
impl ::signal::Contracted for Configuration {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6689148171179800041i64),
        &[
            <::harness::Transcripts as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Session as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Milliseconds as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Sessions {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-2426923956863711732i64),
        &[<Kept as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Kept {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(5933611082700525827i64),
        &[
            <super::signal::Observed as ::signal::Contracted>::CONTRACT_DIGEST,
            <::capsule::signal::Directory as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::Offset as ::signal::Contracted>::CONTRACT_DIGEST,
            <::harness::WorkId as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Resets {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6418661946285948092i64),
        &[<::harness::SessionId as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
