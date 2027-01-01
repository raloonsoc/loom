use std::{
    error::Error,
    io::{self, Cursor, Read},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use loom_audio::{
    Codecs, Command, Engine, EngineOptions, OpenedTrack, OutputError, Rendition, StreamError,
    StreamTiming, TrackSource,
};
use loom_domain::{
    PlaybackEvent, PlaybackQueue, PlaybackState, StreamHealth, StreamInterruption, StreamQuality,
    Track,
};

use crate::fakes::{FakeOutput, Pace, RAMP_SAMPLE_RATE, track};

type TestResult = Result<(), Box<dyn Error>>;

const EVENT_TIMEOUT: Duration = Duration::from_secs(5);
const QUIET_WINDOW: Duration = Duration::from_millis(160);
const FAST_TIMING: StreamTiming = StreamTiming {
    progress_interval: Duration::from_millis(15),
    buffering_delay: Duration::from_millis(45),
    loading_buffering_delay: Duration::from_millis(60),
    stalled_delay: Duration::from_millis(120),
    rebuffer_duration: Duration::from_millis(40),
    reconnect_base_delay: Duration::from_millis(30),
    stable_playback_duration: Duration::from_millis(500),
    native_open_timeout: Duration::from_secs(5),
    max_reconnect_attempts: 2,
    output_idle_delay: Duration::from_secs(10),
    next_track_lead: Duration::from_secs(10),
};
const WAV_HEADER_LENGTH: usize = 44;
const BYTES_PER_SAMPLE: usize = 2;
const PCM_FORMAT_TAG: u16 = 1;
const MONO: u16 = 1;
const FMT_CHUNK_SIZE: u32 = 16;
const RIFF_HEADER_REMAINDER: u32 = 36;
const BITS_PER_SAMPLE: u16 = 16;

fn fast_engine<S: TrackSource + 'static>(
    source: S,
) -> Result<(Engine, Receiver<PlaybackEvent>), Box<dyn Error>> {
    let (output, _device) = FakeOutput::ramp(Pace::Fast)?;
    let mut output = Some(output);
    Ok(Engine::spawn_with(
        move |_| output.take().ok_or(OutputError::NoDevice),
        source,
        Arc::new(Codecs::default()),
        EngineOptions {
            timing: FAST_TIMING,
            native: None,
        },
    )?)
}

fn single_track_queue(song: &Track) -> Result<PlaybackQueue, Box<dyn Error>> {
    Ok(PlaybackQueue::new(vec![song.clone()], 0)?)
}

fn wait_for(
    events: &Receiver<PlaybackEvent>,
    wanted: &PlaybackEvent,
) -> Result<Vec<PlaybackEvent>, Box<dyn Error>> {
    let deadline = Instant::now() + EVENT_TIMEOUT;
    let mut seen = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let event = events
            .recv_timeout(remaining)
            .map_err(|error| format!("waiting for {wanted:?}: {error}, saw {seen:?}"))?;
        let found = event == *wanted;
        seen.push(event);
        if found {
            return Ok(seen);
        }
    }
}

fn pcm_wav(duration: Duration) -> Vec<u8> {
    let frames = usize::try_from(duration.as_millis() * u128::from(RAMP_SAMPLE_RATE) / 1_000)
        .unwrap_or(usize::MAX);
    let data_len = frames * BYTES_PER_SAMPLE;
    let data_size = u32::try_from(data_len).unwrap_or(u32::MAX);
    let mut wav = Vec::with_capacity(WAV_HEADER_LENGTH + data_len);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(RIFF_HEADER_REMAINDER + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&FMT_CHUNK_SIZE.to_le_bytes());
    wav.extend_from_slice(&PCM_FORMAT_TAG.to_le_bytes());
    wav.extend_from_slice(&MONO.to_le_bytes());
    wav.extend_from_slice(&RAMP_SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(
        &(RAMP_SAMPLE_RATE * u32::try_from(BYTES_PER_SAMPLE).unwrap_or(2)).to_le_bytes(),
    );
    wav.extend_from_slice(&u16::try_from(BYTES_PER_SAMPLE).unwrap_or(2).to_le_bytes());
    wav.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    for index in 0..frames {
        let sample = i16::try_from((index % 100) * 100).unwrap_or_default();
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

struct GatedReader {
    head: Cursor<Vec<u8>>,
    tail: Cursor<Vec<u8>>,
    gate: Option<Receiver<()>>,
    drop_after_head: Option<StreamError>,
    in_tail: bool,
}

impl Read for GatedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !self.in_tail {
            let read = self.head.read(buffer)?;
            if read > 0 {
                return Ok(read);
            }
            if let Some(gate) = self.gate.take() {
                let _ = gate.recv_timeout(EVENT_TIMEOUT);
            }
            if let Some(error) = self.drop_after_head.take() {
                return Err(error.into());
            }
            self.in_tail = true;
        }
        self.tail.read(buffer)
    }
}

type OpenFn = Box<dyn FnMut(usize, Duration) -> Result<OpenedTrack, StreamError> + Send>;

struct ScriptedSource {
    opens: AtomicUsize,
    positions: Mutex<Vec<Duration>>,
    renditions: Mutex<Vec<Rendition>>,
    open_fn: Mutex<OpenFn>,
}

impl ScriptedSource {
    fn new<F>(open_fn: F) -> Arc<Self>
    where
        F: FnMut(usize, Duration) -> Result<OpenedTrack, StreamError> + Send + 'static,
    {
        Arc::new(Self {
            opens: AtomicUsize::new(0),
            positions: Mutex::default(),
            renditions: Mutex::default(),
            open_fn: Mutex::new(Box::new(open_fn)),
        })
    }

    fn renditions(&self) -> Vec<Rendition> {
        self.renditions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn positions(&self) -> Vec<Duration> {
        self.positions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct SharedSource(Arc<ScriptedSource>);

impl TrackSource for SharedSource {
    fn open(
        &self,
        _track: &Track,
        position: Duration,
        _quality: StreamQuality,
        rendition: Rendition,
    ) -> Result<OpenedTrack, StreamError> {
        self.0
            .renditions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(rendition);
        let attempt = self.0.opens.fetch_add(1, Ordering::SeqCst);
        self.0
            .positions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(position);
        let mut open_fn = self
            .0
            .open_fn
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        (open_fn)(attempt, position)
    }
}

fn split_wav(total: Duration, head_audio: Duration) -> (Vec<u8>, Vec<u8>) {
    let bytes = pcm_wav(total);
    let head_frames =
        usize::try_from(head_audio.as_millis() * u128::from(RAMP_SAMPLE_RATE) / 1_000).unwrap_or(0);
    let split = (WAV_HEADER_LENGTH + head_frames * BYTES_PER_SAMPLE).min(bytes.len());
    (bytes[..split].to_vec(), bytes[split..].to_vec())
}

#[test]
fn mid_stream_stall_reports_buffering_then_stalled_and_recovers_when_data_returns() -> TestResult {
    let song = track("tunnel")?;
    let (release_tx, release_rx) = mpsc::channel();
    let mut gate = Some(release_rx);
    let (head, tail) = split_wav(Duration::from_secs(6), Duration::from_millis(700));
    let source = ScriptedSource::new(move |_, _| {
        Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head.clone()),
                tail: Cursor::new(tail.clone()),
                gate: gate.take(),
                drop_after_head: None,
                in_tail: false,
            }),
            starts_at: Duration::ZERO,
        })
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Stalled),
    )?;

    release_tx.send(())?;

    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    Ok(())
}

#[test]
fn mid_stream_drop_reconnects_automatically_and_preserves_the_track() -> TestResult {
    let song = track("highway")?;
    let (drop_tx, drop_rx) = mpsc::channel();
    let mut gate = Some(drop_rx);
    let (head, _) = split_wav(Duration::from_secs(4), Duration::from_millis(600));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| {
        if attempt == 0 {
            Ok(OpenedTrack {
                reader: Box::new(GatedReader {
                    head: Cursor::new(head.clone()),
                    tail: Cursor::new(Vec::new()),
                    gate: gate.take(),
                    drop_after_head: Some(StreamError::Connection),
                    in_tail: false,
                }),
                starts_at: Duration::ZERO,
            })
        } else {
            Ok(OpenedTrack {
                reader: Box::new(Cursor::new(full.clone())),
                starts_at: position,
            })
        }
    });
    let (engine, events) = fast_engine(SharedSource(Arc::clone(&source)))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    let deadline = Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if let PlaybackEvent::Progress { position } = events.recv_timeout(remaining)?
            && position > Duration::ZERO
        {
            break;
        }
    }
    drop_tx.send(())?;
    let reconnect_seen = wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    let recovered = wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;

    let duplicate_start = reconnect_seen
        .iter()
        .chain(&recovered)
        .any(|event| matches!(event, PlaybackEvent::TrackStarted(_)));
    assert!(!duplicate_start, "reconnecting must not restart the track");
    assert!(
        source.positions().len() >= 2,
        "expected a second open for reconnect: {:?}",
        source.positions()
    );
    assert!(
        source.positions()[1] > Duration::ZERO,
        "expected reconnect to resume past 0, got {:?}",
        source.positions()
    );
    Ok(())
}

#[test]
fn reconnecting_after_falling_back_keeps_the_converted_version() -> TestResult {
    let song = track("underpass")?;
    let (head, _) = split_wav(Duration::from_secs(4), Duration::from_millis(600));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| match attempt {
        0 => Ok(OpenedTrack {
            reader: Box::new(Cursor::new(Vec::new())),
            starts_at: Duration::ZERO,
        }),
        1 => Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head.clone()),
                tail: Cursor::new(Vec::new()),
                gate: None,
                drop_after_head: Some(StreamError::Connection),
                in_tail: false,
            }),
            starts_at: Duration::ZERO,
        }),
        _ => Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: position,
        }),
    });
    let (engine, events) = fast_engine(SharedSource(Arc::clone(&source)))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;

    assert_eq!(
        source.renditions(),
        [
            Rendition::Preferred,
            Rendition::Compatible,
            Rendition::Compatible,
        ]
    );
    Ok(())
}

#[test]
fn exhausted_reconnects_enter_interrupted_and_manual_retry_recovers() -> TestResult {
    let song = track("offline")?;
    let online = Arc::new(AtomicBool::new(false));
    let online_flag = Arc::clone(&online);
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |_, position| {
        if !online_flag.load(Ordering::SeqCst) {
            return Err(StreamError::Connection);
        }
        Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: position,
        })
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 2,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
            StreamInterruption::ConnectionLost,
        )),
    )?;

    online.store(true, Ordering::SeqCst);
    engine.send(Command::Retry)?;

    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    Ok(())
}

#[test]
fn manual_pause_never_triggers_stream_health_warnings() -> TestResult {
    let song = track("paused")?;
    let (drop_tx, drop_rx): (Sender<()>, Receiver<()>) = mpsc::channel();
    let mut gate = Some(drop_rx);
    let (head, _) = split_wav(Duration::from_secs(6), Duration::from_millis(700));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| {
        if attempt == 0 {
            Ok(OpenedTrack {
                reader: Box::new(GatedReader {
                    head: Cursor::new(head.clone()),
                    tail: Cursor::new(Vec::new()),
                    gate: gate.take(),
                    drop_after_head: Some(StreamError::Connection),
                    in_tail: false,
                }),
                starts_at: Duration::ZERO,
            })
        } else {
            Ok(OpenedTrack {
                reader: Box::new(Cursor::new(full.clone())),
                starts_at: position,
            })
        }
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    engine.send(Command::Pause)?;
    wait_for(&events, &PlaybackEvent::StateChanged(PlaybackState::Paused))?;

    drop_tx.send(())?;
    thread::sleep(QUIET_WINDOW);

    let spurious: Vec<PlaybackEvent> = events
        .try_iter()
        .filter(|event| matches!(event, PlaybackEvent::StreamHealthChanged(_)))
        .collect();
    assert_eq!(spurious, Vec::new(), "manual pause must stay healthy");

    engine.send(Command::Resume)?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    Ok(())
}

#[test]
fn slow_initial_load_reports_buffering_and_stalled_until_the_stream_opens() -> TestResult {
    let song = track("slow-open")?;
    let (open_tx, open_rx) = mpsc::channel();
    let mut open_gate = Some(open_rx);
    let full = pcm_wav(Duration::from_secs(2));
    let source = ScriptedSource::new(move |_, _| {
        if let Some(gate) = open_gate.take() {
            let _ = gate.recv_timeout(EVENT_TIMEOUT);
        }
        Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: Duration::ZERO,
        })
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Stalled),
    )?;

    open_tx.send(())?;

    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    Ok(())
}

#[test]
fn repeated_drops_at_the_same_point_exhaust_reconnects_and_enter_interrupted() -> TestResult {
    let song = track("flapping")?;
    let (head, _) = split_wav(Duration::from_secs(4), Duration::from_millis(400));
    let source = ScriptedSource::new(move |_, position| {
        Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head.clone()),
                tail: Cursor::new(Vec::new()),
                gate: None,
                drop_after_head: Some(StreamError::Connection),
                in_tail: false,
            }),
            starts_at: position,
        })
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 2,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
            StreamInterruption::ConnectionLost,
        )),
    )?;
    Ok(())
}

#[test]
fn seeking_before_an_interrupted_track_starts_still_emits_track_started() -> TestResult {
    let song = track("never-started")?;
    let online = Arc::new(AtomicBool::new(false));
    let online_flag = Arc::clone(&online);
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |_, position| {
        if !online_flag.load(Ordering::SeqCst) {
            return Err(StreamError::Connection);
        }
        Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: position,
        })
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
            StreamInterruption::ConnectionLost,
        )),
    )?;

    online.store(true, Ordering::SeqCst);
    engine.send(Command::Seek(Duration::from_secs(1)))?;
    wait_for(&events, &PlaybackEvent::TrackStarted(song.id))?;
    Ok(())
}

#[test]
fn pause_during_drop_resumes_from_the_preserved_position() -> TestResult {
    let song = track("pause-in-drop")?;
    let (drop_tx, drop_rx) = mpsc::channel();
    let mut gate = Some(drop_rx);
    let (head, _) = split_wav(Duration::from_secs(4), Duration::from_millis(600));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| {
        if attempt == 0 {
            Ok(OpenedTrack {
                reader: Box::new(GatedReader {
                    head: Cursor::new(head.clone()),
                    tail: Cursor::new(Vec::new()),
                    gate: gate.take(),
                    drop_after_head: Some(StreamError::Connection),
                    in_tail: false,
                }),
                starts_at: Duration::ZERO,
            })
        } else {
            Ok(OpenedTrack {
                reader: Box::new(Cursor::new(full.clone())),
                starts_at: position,
            })
        }
    });
    let (engine, events) = fast_engine(SharedSource(Arc::clone(&source)))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    let deadline = Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if let PlaybackEvent::Progress { position } = events.recv_timeout(remaining)?
            && position > Duration::ZERO
        {
            break;
        }
    }
    drop_tx.send(())?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    engine.send(Command::Pause)?;
    wait_for(&events, &PlaybackEvent::StateChanged(PlaybackState::Paused))?;

    engine.send(Command::Resume)?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;

    assert!(
        source.positions().len() >= 2 && source.positions()[1] > Duration::ZERO,
        "expected resume after pause-during-drop to preserve position, got {:?}",
        source.positions()
    );
    Ok(())
}

#[test]
fn stable_playback_resets_reconnect_attempts() -> TestResult {
    let song = track("stable-then-drop")?;
    let (drop1_tx, drop1_rx) = mpsc::channel();
    let (drop2_tx, drop2_rx) = mpsc::channel();
    let mut gate1 = Some(drop1_rx);
    let mut gate2 = Some(drop2_rx);
    let (head1, _) = split_wav(Duration::from_secs(4), Duration::from_millis(600));
    let (head2, _) = split_wav(Duration::from_secs(4), Duration::from_millis(1_500));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| match attempt {
        0 => Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head1.clone()),
                tail: Cursor::new(Vec::new()),
                gate: gate1.take(),
                drop_after_head: Some(StreamError::Connection),
                in_tail: false,
            }),
            starts_at: Duration::ZERO,
        }),
        1 => Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head2.clone()),
                tail: Cursor::new(Vec::new()),
                gate: gate2.take(),
                drop_after_head: Some(StreamError::Connection),
                in_tail: false,
            }),
            starts_at: position,
        }),
        _ => Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: position,
        }),
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    drop1_tx.send(())?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;

    let deadline = Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if let PlaybackEvent::Progress { position } = events.recv_timeout(remaining)?
            && position >= FAST_TIMING.stable_playback_duration + Duration::from_millis(100)
        {
            break;
        }
    }
    drop2_tx.send(())?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    Ok(())
}

#[test]
fn pause_during_confirming_keeps_the_stream_without_reopening() -> TestResult {
    let song = track("pause-confirming")?;
    let (drop_tx, drop_rx) = mpsc::channel();
    let mut gate = Some(drop_rx);
    let (head, _) = split_wav(Duration::from_secs(4), Duration::from_millis(500));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| {
        if attempt == 0 {
            Ok(OpenedTrack {
                reader: Box::new(GatedReader {
                    head: Cursor::new(head.clone()),
                    tail: Cursor::new(Vec::new()),
                    gate: gate.take(),
                    drop_after_head: Some(StreamError::Connection),
                    in_tail: false,
                }),
                starts_at: Duration::ZERO,
            })
        } else {
            Ok(OpenedTrack {
                reader: Box::new(Cursor::new(full.clone())),
                starts_at: position,
            })
        }
    });
    let (engine, events) = fast_engine(SharedSource(Arc::clone(&source)))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    drop_tx.send(())?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;
    engine.send(Command::Pause)?;
    wait_for(&events, &PlaybackEvent::StateChanged(PlaybackState::Paused))?;
    engine.send(Command::Resume)?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;

    assert_eq!(
        source.positions().len(),
        2,
        "pause during Confirming must not reopen the stream: {:?}",
        source.positions()
    );
    Ok(())
}

#[test]
fn drop_during_confirming_resumes_from_the_new_position() -> TestResult {
    let song = track("drop-confirming")?;
    let (drop1_tx, drop1_rx) = mpsc::channel();
    let (drop2_tx, drop2_rx) = mpsc::channel();
    let mut gate1 = Some(drop1_rx);
    let mut gate2 = Some(drop2_rx);
    let (head, _) = split_wav(Duration::from_secs(4), Duration::from_millis(500));
    let full = pcm_wav(Duration::from_secs(4));
    let source = ScriptedSource::new(move |attempt, position| match attempt {
        0 => Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head.clone()),
                tail: Cursor::new(Vec::new()),
                gate: gate1.take(),
                drop_after_head: Some(StreamError::Connection),
                in_tail: false,
            }),
            starts_at: Duration::ZERO,
        }),
        1 => Ok(OpenedTrack {
            reader: Box::new(GatedReader {
                head: Cursor::new(head.clone()),
                tail: Cursor::new(Vec::new()),
                gate: gate2.take(),
                drop_after_head: Some(StreamError::Connection),
                in_tail: false,
            }),
            starts_at: position,
        }),
        _ => Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: position,
        }),
    });
    let (engine, events) = fast_engine(SharedSource(Arc::clone(&source)))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    drop1_tx.send(())?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;
    let positions_before = source.positions();
    let first_resume = positions_before[1];
    let deadline = Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if let PlaybackEvent::Progress { position } = events.recv_timeout(remaining)?
            && position > first_resume
        {
            break;
        }
    }
    drop2_tx.send(())?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Reconnecting {
            attempt: 2,
            max_attempts: FAST_TIMING.max_reconnect_attempts,
        }),
    )?;
    wait_for(
        &events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
    )?;

    let positions = source.positions();
    assert!(
        positions.len() >= 3 && positions[2] > first_resume,
        "expected drop during Confirming to resume past {first_resume:?}, got {positions:?}"
    );
    Ok(())
}

#[test]
fn previous_after_threshold_republishes_current_track() -> TestResult {
    let song = track("restart")?;
    let full = pcm_wav(Duration::from_secs(10));
    let source = ScriptedSource::new(move |_, position| {
        Ok(OpenedTrack {
            reader: Box::new(Cursor::new(full.clone())),
            starts_at: position,
        })
    });
    let (engine, events) = fast_engine(SharedSource(source))?;

    engine.send(Command::Play(single_track_queue(&song)?))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    let deadline = Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if let PlaybackEvent::Progress { position } = events.recv_timeout(remaining)?
            && position >= Duration::from_secs(4)
        {
            break;
        }
    }
    while events.try_recv().is_ok() {}

    engine.send(Command::Previous)?;
    wait_for(
        &events,
        &PlaybackEvent::QueueChanged {
            current: Some(song.id),
            played: Vec::new(),
            upcoming: Vec::new(),
        },
    )?;
    Ok(())
}
