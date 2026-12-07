//! The third level of read-only (knowledge/decision-mail.md): a stream between the IMAP client
//! and the socket. A command reaches the socket only when its whole line was judged a reading one,
//! so a writing command fails here, whatever the library above would send. Nothing of a line is
//! ever logged, since the line of `LOGIN` carries the app password.
//!
//! A line that ends with a literal is held back too (RFC 9051, 4.3): a server that refuses the literal reads the
//! bytes after the line as commands of their own, so its data and the rest of its command could not be judged as
//! the reading command they belong to. No reading command of the app sends one.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// The longest command line the guard holds before judging it. A reading command is far shorter.
const LONGEST_LINE: usize = 16 * 1024;

#[derive(Debug)]
pub struct ReadOnly<S> {
    inner: S,
    /// Bytes of the line being written, not judged yet.
    line: Vec<u8>,
    /// Judged bytes waiting for the socket.
    out: Vec<u8>,
}

impl<S> ReadOnly<S> {
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            line: Vec::new(),
            out: Vec::new(),
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for ReadOnly<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for ReadOnly<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(self.take(buf).map(|()| buf.len()))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.poll_drain(cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut self.inner).poll_flush(cx),
            other => other,
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.poll_drain(cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut self.inner).poll_shutdown(cx),
            other => other,
        }
    }
}

impl<S: AsyncWrite + Unpin> ReadOnly<S> {
    /// Judges what the client writes, line by line, and queues what may pass for the socket.
    fn take(&mut self, buf: &[u8]) -> io::Result<()> {
        let mut rest = buf;
        while !rest.is_empty() {
            rest = self.take_line(rest)?;
        }
        Ok(())
    }

    /// Holds bytes until their line is whole, judges it and queues it. Returns what follows the line.
    fn take_line<'b>(&mut self, bytes: &'b [u8]) -> io::Result<&'b [u8]> {
        let Some(end) = bytes.iter().position(|byte| *byte == b'\n') else {
            self.line.extend_from_slice(bytes);
            if self.line.len() > LONGEST_LINE {
                self.line.clear();
                return Err(refused("Eine zu lange Befehlszeile wurde zurückgehalten."));
            }
            return Ok(&[]);
        };
        self.line.extend_from_slice(&bytes[..=end]);
        let line = std::mem::take(&mut self.line);
        if !reads(&line) {
            return Err(refused("Ein schreibender Befehl wurde zurückgehalten."));
        }
        if ends_with_literal(&line) {
            return Err(refused(
                "Ein Befehl mit einem Literal wurde zurückgehalten.",
            ));
        }
        self.out.extend_from_slice(&line);
        Ok(&bytes[end + 1..])
    }

    fn poll_drain(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while !self.out.is_empty() {
            match Pin::new(&mut self.inner).poll_write(cx, &self.out) {
                Poll::Ready(Ok(0)) => return Poll::Ready(Err(io::ErrorKind::WriteZero.into())),
                Poll::Ready(Ok(written)) => {
                    self.out.drain(..written);
                }
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => return Poll::Pending,
            }
        }
        Poll::Ready(Ok(()))
    }
}

/// Whether a command line only reads: the commands of RFC 9051 that change nothing on the server.
/// `SELECT` is left out since it opens a folder for writing, and `FETCH` passes only with
/// `BODY.PEEK`, since `BODY[…]` and `RFC822` mark a mail as read.
pub fn reads(line: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(line) else {
        return false;
    };
    let text = text.trim_end_matches(['\r', '\n']);
    let Some((_tag, command)) = text.split_once(' ') else {
        return false;
    };
    let (mut name, mut args) = command.split_once(' ').unwrap_or((command, ""));
    let uid = name.eq_ignore_ascii_case("UID");
    if uid {
        (name, args) = args.split_once(' ').unwrap_or((args, ""));
    }
    match name.to_ascii_uppercase().as_str() {
        "CAPABILITY" | "NOOP" | "LOGOUT" | "LOGIN" | "ID" | "LIST" | "STATUS" | "EXAMINE" => !uid,
        "SEARCH" => true,
        "FETCH" => fetch_reads(args),
        _ => false,
    }
}

fn fetch_reads(args: &str) -> bool {
    let args = args.to_ascii_uppercase();
    if args.contains("BODY[") || args.contains("BINARY[") {
        return false;
    }
    args.match_indices("RFC822").all(|(at, word)| {
        let after = &args[at + word.len()..];
        after.starts_with(".SIZE") || after.starts_with(".HEADER")
    })
}

/// Whether a line ends with a literal, `{12}`, `{12+}` or `{12-}`.
fn ends_with_literal(line: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(line) else {
        return false;
    };
    text.trim_end_matches(['\r', '\n'])
        .strip_suffix('}')
        .and_then(|text| text.rsplit_once('{'))
        .is_some_and(|(_, length)| length.trim_end_matches(['+', '-']).parse::<u64>().is_ok())
}

/// The error of a command that was held back. The text names the command only, never its arguments.
fn refused(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, why.to_owned())
}
