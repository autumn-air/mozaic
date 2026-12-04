use std::io::{self, Read, Write};

pub mod hold;

const OUTPUT: u8 = 0;
const EXITED: u8 = 1;
const INPUT: u8 = 2;
const RESIZE: u8 = 3;
const END: u8 = 4;
const SHELL: u8 = 5;
const REPLAY: u8 = 6;
const NO_CODE: i32 = i32::MIN;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromHolder {
    Shell(u32),
    Replay(Vec<u8>),
    Output(Vec<u8>),
    Exited(Option<i32>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToHolder {
    Input(Vec<u8>),
    Resize { columns: u16, rows: u16 },
    End,
}

fn write_frame(to: &mut impl Write, tag: u8, payload: &[u8]) -> io::Result<()> {
    let length = u32::try_from(payload.len()).map_err(io::Error::other)?;
    let mut frame = Vec::with_capacity(5 + payload.len());
    frame.push(tag);
    frame.extend_from_slice(&length.to_le_bytes());
    frame.extend_from_slice(payload);
    to.write_all(&frame)?;
    to.flush()
}

fn read_frame(from: &mut impl Read) -> io::Result<Option<(u8, Vec<u8>)>> {
    let mut head = [0; 5];
    match from.read_exact(&mut head) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    let [tag, length @ ..] = head;
    let mut payload = vec![0; u32::from_le_bytes(length) as usize];
    from.read_exact(&mut payload)?;
    Ok(Some((tag, payload)))
}

fn malformed(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("a malformed {what} frame"),
    )
}

impl FromHolder {
    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        match self {
            FromHolder::Shell(pid) => write_frame(to, SHELL, &pid.to_le_bytes()),
            FromHolder::Replay(bytes) => write_frame(to, REPLAY, bytes),
            FromHolder::Output(bytes) => write_frame(to, OUTPUT, bytes),
            FromHolder::Exited(code) => {
                write_frame(to, EXITED, &code.unwrap_or(NO_CODE).to_le_bytes())
            }
        }
    }

    pub fn read(from: &mut impl Read) -> io::Result<Option<Self>> {
        let Some((tag, payload)) = read_frame(from)? else {
            return Ok(None);
        };
        match tag {
            SHELL => {
                let pid = u32::from_le_bytes(payload.try_into().map_err(|_| malformed("shell"))?);
                Ok(Some(FromHolder::Shell(pid)))
            }
            REPLAY => Ok(Some(FromHolder::Replay(payload))),
            OUTPUT => Ok(Some(FromHolder::Output(payload))),
            EXITED => {
                let code = i32::from_le_bytes(payload.try_into().map_err(|_| malformed("exit"))?);
                Ok(Some(FromHolder::Exited((code != NO_CODE).then_some(code))))
            }
            _ => Err(malformed("holder")),
        }
    }
}

impl ToHolder {
    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        match self {
            ToHolder::Input(bytes) => write_frame(to, INPUT, bytes),
            ToHolder::Resize { columns, rows } => {
                let [c0, c1] = columns.to_le_bytes();
                let [r0, r1] = rows.to_le_bytes();
                write_frame(to, RESIZE, &[c0, c1, r0, r1])
            }
            ToHolder::End => write_frame(to, END, &[]),
        }
    }

    pub fn read(from: &mut impl Read) -> io::Result<Option<Self>> {
        let Some((tag, payload)) = read_frame(from)? else {
            return Ok(None);
        };
        match (tag, payload.as_slice()) {
            (INPUT, _) => Ok(Some(ToHolder::Input(payload))),
            (RESIZE, &[c0, c1, r0, r1]) => Ok(Some(ToHolder::Resize {
                columns: u16::from_le_bytes([c0, c1]),
                rows: u16::from_le_bytes([r0, r1]),
            })),
            (END, []) => Ok(Some(ToHolder::End)),
            _ => Err(malformed("daemon")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_read_back_as_written_and_a_clean_end_reads_as_none() {
        let mut wire = Vec::new();
        let sent = [
            ToHolder::Input(b"ls\r".to_vec()),
            ToHolder::Resize {
                columns: 120,
                rows: 40,
            },
            ToHolder::End,
        ];
        for frame in &sent {
            frame.write(&mut wire).unwrap();
        }
        let mut reading = wire.as_slice();
        for frame in &sent {
            assert_eq!(ToHolder::read(&mut reading).unwrap().as_ref(), Some(frame));
        }
        assert_eq!(ToHolder::read(&mut reading).unwrap(), None);

        let mut wire = Vec::new();
        let sent = [
            FromHolder::Shell(4242),
            FromHolder::Output(vec![0x1b, b'[', b'H']),
            FromHolder::Exited(Some(130)),
            FromHolder::Exited(None),
        ];
        for frame in &sent {
            frame.write(&mut wire).unwrap();
        }
        let mut reading = wire.as_slice();
        for frame in &sent {
            assert_eq!(
                FromHolder::read(&mut reading).unwrap().as_ref(),
                Some(frame)
            );
        }
        assert_eq!(FromHolder::read(&mut reading).unwrap(), None);
    }

    #[test]
    fn a_frame_cut_short_or_of_the_wrong_kind_is_an_error() {
        let mut wire = Vec::new();
        ToHolder::Input(b"echo hi".to_vec())
            .write(&mut wire)
            .unwrap();
        assert!(ToHolder::read(&mut &wire[..wire.len() - 2]).is_err());
        assert!(FromHolder::read(&mut wire.as_slice()).is_err());
    }
}
