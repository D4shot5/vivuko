use std::io::{self, Read, Write};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use vivuko_diag::Result;

use crate::failure::failed;

pub(crate) const LIMIT: Duration = Duration::from_secs(60);

type Printed = (Vec<u8>, Vec<u8>);

pub(crate) fn finish(
    name: &str,
    command: &mut Command,
    input: &str,
    limit: Duration,
) -> Result<Output> {
    let failure = |error: io::Error| failed(format!("cannot run {name}: {error}"));
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failure)?;
    let printed = exchange(&mut child, input.to_owned()).recv_timeout(limit);
    if !matches!(printed, Ok(Ok(_))) {
        child.kill().map_err(failure)?;
    }
    let status = child.wait().map_err(failure)?;
    let (stdout, stderr) = printed
        .map_err(|_| {
            failed(format!(
                "{name} did not end within {limit:?} and was killed"
            ))
        })?
        .map_err(failure)?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn exchange(child: &mut Child, input: String) -> Receiver<io::Result<Printed>> {
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let errors = thread::spawn(move || read(stderr));
        let written = stdin.map_or(Ok(()), |mut stdin| stdin.write_all(input.as_bytes()));
        let printed = written.and_then(|()| {
            let text = read(stdout)?;
            let errors = errors
                .join()
                .map_err(|_| io::Error::other("the thread that reads stderr failed"))??;
            Ok((text, errors))
        });
        drop(sender.send(printed));
    });
    receiver
}

fn read(pipe: Option<impl Read>) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if let Some(mut pipe) = pipe {
        pipe.read_to_end(&mut bytes)?;
    }
    Ok(bytes)
}
