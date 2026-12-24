//! The sound of the film, read ahead by a second mpv without picture or loudspeaker.

use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};
use std::{ptr, thread};

use maggi_mpv::{MemoryProfile, Mpv, MpvConfig, MpvEvent};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};

use crate::engine::RATE;
use crate::error::{Error, Result};
use crate::protocol::Job;

/// Bytes of a piece of sound, a quarter of a second.
const PIECE: usize = RATE / 4 * 2;
/// Pieces that wait at most. mpv pauses when nobody takes them.
const WAITING: usize = 40;
/// How long the server may take to send anything.
const PATIENCE: Duration = Duration::from_secs(40);

enum Message {
    Samples(Vec<f32>),
    /// The pipe is closed, everything has arrived.
    End,
    /// mpv is through with the file, or could not read it.
    Finished(Option<String>),
}

/// Sound from one place of the film on.
pub struct Sound {
    mpv: Option<Mpv>,
    messages: Receiver<Message>,
    pipe: String,
    problem: Option<String>,
    ended: bool,
}

impl Sound {
    pub fn open(job: &Job, start: f64, center: bool) -> Result<Self> {
        let (sender, messages) = mpsc::sync_channel(WAITING);
        let pipe = pipe_name()?;
        let server = serve(&pipe).map_err(Error::Helper)?;
        let samples = sender.clone();
        thread::Builder::new()
            .name("sound".into())
            .spawn(move || receive(server, &samples))
            .map_err(Error::Helper)?;

        let mut config = MpvConfig::new(&job.mpv, &job.cache);
        config.user_agent.clone_from(&job.user_agent);
        config.memory = MemoryProfile::LOW;
        config.extra = arguments(&pipe, job, center);
        let failed = |error: maggi_mpv::Error| Error::Sound(error.to_string());
        // Not on the thread that reads events: it must never wait.
        let (ends, end) = mpsc::channel();
        let sound = Self {
            mpv: Some(
                Mpv::spawn(&config, move |event| {
                    let error = match event {
                        MpvEvent::EndFile { error, .. } => error,
                        MpvEvent::Closed => None,
                        _ => return,
                    };
                    let _ = ends.send(error);
                })
                .map_err(failed)?,
            ),
            messages,
            pipe,
            problem: None,
            ended: false,
        };
        thread::spawn(move || {
            if let Ok(error) = end.recv() {
                let _ = sender.send(Message::Finished(error));
            }
        });
        if let Some(mpv) = &sound.mpv {
            mpv.load(&job.url, &job.headers, start).map_err(failed)?;
        }
        Ok(sound)
    }

    /// Adds about `seconds` of sound. Returns false at the end of the film.
    pub fn read(&mut self, buffer: &mut Vec<f32>, seconds: f64) -> Result<bool> {
        let enough = buffer.len() + (seconds * RATE as f64) as usize;
        let mut deadline = Instant::now() + PATIENCE;
        while !self.ended && buffer.len() < enough {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.messages.recv_timeout(left) {
                Ok(Message::Samples(samples)) => {
                    buffer.extend_from_slice(&samples);
                    deadline = Instant::now() + PATIENCE;
                }
                Ok(Message::End) => self.ended = true,
                Ok(Message::Finished(problem)) => {
                    self.problem = problem;
                    self.finish();
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(Error::Sound("no sound arrives".into()));
                }
                Err(RecvTimeoutError::Disconnected) => self.ended = true,
            }
        }
        match self.problem.take() {
            Some(problem) if self.ended => Err(Error::Sound(problem)),
            _ => Ok(!self.ended),
        }
    }

    /// mpv closes the pipe only when it leaves. Meanwhile somebody has to read the rest.
    fn finish(&mut self) {
        if let Some(mpv) = self.mpv.take() {
            let pipe = self.pipe.clone();
            thread::spawn(move || {
                drop(mpv);
                release(&pipe);
            });
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.finish();
    }
}

fn arguments(pipe: &str, job: &Job, center: bool) -> Vec<String> {
    let mut arguments: Vec<String> = [
        "--vid=no",
        "--sid=no",
        "--keep-open=no",
        "--ao=pcm",
        "--ao-pcm-waveheader=no",
        "--audio-format=s16",
        "--audio-channels=mono",
        "--volume=100",
        "--replaygain=no",
        "--hr-seek=yes",
    ]
    .map(str::to_owned)
    .into();
    arguments.push(format!("--audio-samplerate={RATE}"));
    arguments.push(format!("--ao-pcm-file={pipe}"));
    if let Some(place) = job.audio {
        arguments.push(format!("--aid={}", place + 1));
    }
    if center {
        // Films keep the dialogue there, apart from music and noise. In a test this
        // halved the number of misunderstood words.
        arguments.push("--af=lavfi=[pan=mono|c0=FC]".into());
    }
    arguments
}

fn pipe_name() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| Error::Helper(e.into()))?;
    let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(r"\\.\pipe\maggi-stream-sound-{name}"))
}

/// The end of the pipe that reads.
fn serve(name: &str) -> io::Result<OwnedHandle> {
    let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` is a NUL-terminated string that outlives the call.
    let raw = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            (PIECE * 4) as u32,
            0,
            ptr::null(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` was just created and is owned here.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// Frees a thread that still waits for mpv to open the pipe.
fn release(name: &str) {
    let _ = OpenOptions::new().write(true).open(name);
}

fn receive(server: OwnedHandle, samples: &SyncSender<Message>) {
    // SAFETY: the handle is valid and was opened for synchronous use.
    // It also returns when mpv was faster, and the pipe can be read just the same.
    unsafe { ConnectNamedPipe(server.as_raw_handle(), ptr::null_mut()) };
    let mut pipe = File::from(server);
    let mut piece = vec![0; PIECE];
    let mut filled = 0;
    // Without a connection the first read fails.
    loop {
        match pipe.read(&mut piece[filled..]) {
            Ok(read) if read > 0 => filled += read,
            // The other side has gone.
            _ => break,
        }
        if filled == PIECE {
            if samples.send(Message::Samples(floats(&piece))).is_err() {
                return;
            }
            filled = 0;
        }
    }
    let _ = samples.send(Message::Samples(floats(&piece[..filled])));
    let _ = samples.send(Message::End);
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
        .collect()
}
