//! Each emission, made of the transcript and the minting, and turned into the
//! outcome the Nexus matches on.

use super::transcript;
use crate::emission::{
    Emission, Emitted, Follow_Data, Following_Data, Following_Data_Followed_Data, Mint,
    Minting_Data, Outcome,
};
use harness::SessionId;
use nexus::Unobserved;
use std::time::Duration;
use translator_contract::Emittable;

/// A fresh session id, as Claude's own are: a version 4 UUID, written as
/// its 36 characters.
fn uuid_version_four() -> Result<String, rustix::io::Errno> {
    let mut bytes = [0u8; 16];
    let mut filled = 0;
    while filled < bytes.len() {
        filled +=
            rustix::rand::getrandom(&mut bytes[filled..], rustix::rand::GetRandomFlags::empty())?;
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

impl Emittable for Mint {
    type Outcome = <Self as Emitted>::Outcome;

    /// A fresh id, or `Unminted` with the operating system's error number
    /// where it could not be drawn.
    fn emit(&self) -> Result<Minting_Data, Unobserved> {
        Ok(match uuid_version_four() {
            Ok(id) => Minting_Data::Minted(SessionId(id)),
            Err(error) => Minting_Data::Unminted(i64::from(error.raw_os_error())),
        })
    }
}

impl Emittable for Follow_Data {
    type Outcome = <Self as Emitted>::Outcome;

    /// The transcript's rows after the offset, as events, once it grows by a
    /// whole line; `Quiet` where its time passes first, a time below zero
    /// passing at once. A transcript that cannot be read is `Unfollowed` with
    /// the operating system's error number.
    fn emit(&self) -> Result<Following_Data, Unobserved> {
        let time = Duration::from_millis(u64::try_from(self.milliseconds.0).unwrap_or(0));
        Ok(
            match transcript::follow(&self.transcripts.0, &self.session_id.0, self.offset, time) {
                Ok(Some(followed)) => Following_Data::Followed(Following_Data_Followed_Data {
                    event_vector: followed.events,
                    offset: followed.offset,
                }),
                Ok(None) => Following_Data::Quiet,
                Err(error) => {
                    Following_Data::Unfollowed(i64::from(error.raw_os_error().unwrap_or(0)))
                }
            },
        )
    }
}

/// Ethos Zero generates the carrier and its outcomes, not the dispatch.
impl Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        match self {
            Emission::Mint => Mint {}.emit().map(Outcome::Minting),
            Emission::Follow(emission) => emission.emit().map(Outcome::Following),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minted_id_is_a_version_four_uuid_and_each_is_new() {
        let Ok(Minting_Data::Minted(first)) = Mint {}.emit() else {
            panic!("minted");
        };
        let Ok(Minting_Data::Minted(second)) = Mint {}.emit() else {
            panic!("minted");
        };
        assert_ne!(first, second);
        for SessionId(id) in [first, second] {
            let groups: Vec<&str> = id.split('-').collect();
            assert_eq!(
                groups.iter().map(|group| group.len()).collect::<Vec<_>>(),
                vec![8, 4, 4, 4, 12]
            );
            assert!(id
                .chars()
                .all(|character| character == '-' || character.is_ascii_hexdigit()));
            assert!(id.chars().all(|character| !character.is_ascii_uppercase()));
            assert_eq!(groups[2].chars().next(), Some('4'));
            assert!(matches!(
                groups[3].chars().next(),
                Some('8' | '9' | 'a' | 'b')
            ));
        }
    }
}
