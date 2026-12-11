use std::{ffi::OsString, fmt, net::Ipv4Addr, path::PathBuf};

use vens_escl::uuid::Uuid;

use crate::capture::{Output, SideNames};

pub const DEFAULT_PORT: u16 = 8090;
/// Identifies a bridge started without `--uuid`; a second bridge on the same network needs its own.
pub const DEFAULT_UUID: Uuid = Uuid::from_bytes([
    0x9f, 0xf2, 0x39, 0x66, 0x94, 0xee, 0x48, 0xd8, 0x92, 0x84, 0x1e, 0x1e, 0x09, 0xff, 0x72, 0x71,
]);
const AVAHI_SERVICE: &str = "avahi-service";

pub const USAGE: &str = "usage: vensd [--port <port>] [--listen <ipv4>] [--address <ipv4>] [--uuid <uuid>] [--consume <folder> [--images] [--side-names <front>,<back>]]
       vensd avahi-service [--port <port>] [--uuid <uuid>]

  vensd
      serve eSCL clients and run each job on the scanner
  vensd avahi-service
      print an Avahi service file that advertises the bridge

options:
  --port <port>      listen on this TCP port (default 8090)
  --listen <ipv4>    listen and receive scanner messages only on this local address (default: all addresses)
  --address <ipv4>   reach the scanner at this address instead of a broadcast search
  --uuid <uuid>      identify the bridge with this UUID (default 9ff23966-94ee-48d8-9284-1e1e09ff7271)
  --consume <folder> keep the scanner reserved and save a PDF when you press Scan
  --images           with --consume, save one JPEG per side instead of a PDF, named <local time>_<sheet>_<side>.jpg
  --side-names <front>,<back>
                     with --images, name the sides with these words (default front,back)
  --help             show this help
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Serve {
        port: u16,
        listen: Option<Ipv4Addr>,
        target: Ipv4Addr,
        uuid: Uuid,
    },
    Capture {
        folder: PathBuf,
        output: Output,
        port: u16,
        listen: Option<Ipv4Addr>,
        target: Ipv4Addr,
        uuid: Uuid,
    },
    AvahiService {
        port: u16,
        uuid: Uuid,
    },
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageError {
    NotUnicode,
    UnknownSubcommand(String),
    UnknownOption(String),
    MissingValue(&'static str),
    InvalidPort(String),
    InvalidAddress(String),
    InvalidUuid(String),
    InvalidSideNames(String),
    NeedsConsume(&'static str),
    ForeignOption {
        option: &'static str,
        subcommand: &'static str,
    },
}

impl fmt::Display for UsageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUnicode => formatter.write_str("an argument isn't valid Unicode"),
            Self::UnknownSubcommand(word) => write!(formatter, "{word} isn't a subcommand"),
            Self::UnknownOption(word) => write!(formatter, "{word} isn't an option"),
            Self::MissingValue(option) => write!(formatter, "{option} needs a value"),
            Self::InvalidPort(word) => {
                write!(formatter, "{word} isn't a port number from 1 to 65535")
            }
            Self::InvalidAddress(word) => write!(formatter, "{word} isn't an IPv4 address"),
            Self::InvalidUuid(word) => write!(formatter, "{word} isn't a hyphenated UUID"),
            Self::InvalidSideNames(word) => write!(
                formatter,
                "{word} isn't two different side names of letters, digits, - or _, separated by a comma"
            ),
            Self::NeedsConsume(option) => write!(formatter, "{option} needs --consume"),
            Self::ForeignOption { option, subcommand } => {
                write!(formatter, "{option} doesn't apply to {subcommand}")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subcommand {
    Serve,
    AvahiService,
}

fn value(
    words: &mut impl Iterator<Item = OsString>,
    option: &'static str,
) -> Result<String, UsageError> {
    words
        .next()
        .ok_or(UsageError::MissingValue(option))?
        .into_string()
        .map_err(|_| UsageError::NotUnicode)
}

/// Reads the arguments after the program name.
///
/// # Errors
///
/// Names the first argument that the command can't use.
pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Invocation, UsageError> {
    let mut words = arguments.into_iter();
    let mut subcommand = Subcommand::Serve;
    let mut port = DEFAULT_PORT;
    let mut listen = None;
    let mut target = Ipv4Addr::BROADCAST;
    let mut uuid = DEFAULT_UUID;
    let mut consume = None;
    let mut images = false;
    let mut side_names = None;
    let mut first = true;
    while let Some(word) = words.next() {
        let word = word.into_string().map_err(|_| UsageError::NotUnicode)?;
        match word.as_str() {
            "--help" => return Ok(Invocation::Help),
            "--port" => {
                let text = value(&mut words, "--port")?;
                port = text
                    .parse::<u16>()
                    .ok()
                    .filter(|port| *port != 0)
                    .ok_or(UsageError::InvalidPort(text))?;
            }
            "--listen" if subcommand == Subcommand::AvahiService => {
                return Err(UsageError::ForeignOption {
                    option: "--listen",
                    subcommand: AVAHI_SERVICE,
                });
            }
            "--listen" => {
                let text = value(&mut words, "--listen")?;
                let address: Ipv4Addr =
                    text.parse().map_err(|_| UsageError::InvalidAddress(text))?;
                listen = Some(address);
            }
            "--address" if subcommand == Subcommand::AvahiService => {
                return Err(UsageError::ForeignOption {
                    option: "--address",
                    subcommand: AVAHI_SERVICE,
                });
            }
            "--address" => {
                let text = value(&mut words, "--address")?;
                target = text.parse().map_err(|_| UsageError::InvalidAddress(text))?;
            }
            "--uuid" => {
                let text = value(&mut words, "--uuid")?;
                uuid = Uuid::parse(&text).ok_or(UsageError::InvalidUuid(text))?;
            }
            "--consume" if subcommand == Subcommand::AvahiService => {
                return Err(UsageError::ForeignOption {
                    option: "--consume",
                    subcommand: AVAHI_SERVICE,
                });
            }
            "--consume" => {
                let folder = words
                    .next()
                    .filter(|folder| {
                        !folder.is_empty()
                            && !folder.to_str().is_some_and(|text| text.starts_with("--"))
                    })
                    .ok_or(UsageError::MissingValue("--consume"))?;
                consume = Some(PathBuf::from(folder));
            }
            "--images" => images = true,
            "--side-names" => {
                let text = value(&mut words, "--side-names")?;
                side_names =
                    Some(parse_side_names(&text).ok_or(UsageError::InvalidSideNames(text))?);
            }
            AVAHI_SERVICE if first => subcommand = Subcommand::AvahiService,
            option if option.starts_with('-') => {
                return Err(UsageError::UnknownOption(word));
            }
            _ => return Err(UsageError::UnknownSubcommand(word)),
        }
        first = false;
    }
    let saving = consume.is_some() && subcommand != Subcommand::AvahiService;
    let output = output(saving, images, side_names)?;
    Ok(match (subcommand, consume) {
        (Subcommand::Serve, Some(folder)) => Invocation::Capture {
            folder,
            output,
            port,
            listen,
            target,
            uuid,
        },
        (Subcommand::Serve, None) => Invocation::Serve {
            port,
            listen,
            target,
            uuid,
        },
        (Subcommand::AvahiService, _) => Invocation::AvahiService { port, uuid },
    })
}

/// Reads `front,back` as two different, non-empty names that are safe in a file name.
fn parse_side_names(text: &str) -> Option<SideNames> {
    let (front, back) = text.split_once(',')?;
    let safe = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|letter| letter.is_alphanumeric() || letter == '-' || letter == '_')
    };
    (safe(front) && safe(back) && front != back).then(|| SideNames {
        front: front.to_owned(),
        back: back.to_owned(),
    })
}

/// Chooses what a press saves; the image options only mean something when a press saves at all.
fn output(saving: bool, images: bool, side_names: Option<SideNames>) -> Result<Output, UsageError> {
    match (images, side_names) {
        (true, _) if !saving => Err(UsageError::NeedsConsume("--images")),
        (false, Some(_)) => Err(UsageError::NeedsConsume("--side-names")),
        (true, names) => Ok(Output::Images(names.unwrap_or_default())),
        (false, None) => Ok(Output::Pdf),
    }
}
