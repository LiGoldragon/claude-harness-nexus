//! Reads this release's domain trace as Signal and prints each record as Datom.

use std::fs::File;
use std::io::BufReader;
use std::process::ExitCode;

use claude_harness_library::{TRACE_VERSION, Trace};
use datom_codec::Datomizable;
use protos::{Protosizable, Textualizable};
use transport::{Framed, Place, Placed};

fn main() -> ExitCode {
    let place = match Place::from_arguments() {
        Ok(place) => place,
        Err(unplaced) => {
            eprintln!("{unplaced:?}");
            return ExitCode::from(2);
        }
    };
    let mut archive = match File::open(place.path(Placed::Trace(TRACE_VERSION))) {
        Ok(file) => BufReader::new(file),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    loop {
        match Trace::read_from(&mut archive) {
            Ok(Some(trace)) => println!("{}", trace.datomize(vec![]).protosize().textualize()),
            Ok(None) => return ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
    }
}
