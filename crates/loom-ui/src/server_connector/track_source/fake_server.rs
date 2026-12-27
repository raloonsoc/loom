use std::error::Error;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use loom_audio::{Rendition, StreamError, TrackSource};
use loom_domain::{AudioCodec, AuthenticatedUrl, Credentials, ServerUrl, StreamQuality, Track};
use loom_subsonic::SubsonicClient;

use super::SubsonicTrackSource;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct FakeServer {
    source: SubsonicTrackSource,
    requests: Receiver<String>,
}

impl FakeServer {
    pub(super) fn start(extensions: &[&str]) -> Result<Self, Box<dyn Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = ServerUrl::try_from(format!("http://{}", listener.local_addr()?))?;
        let extensions = extensions
            .iter()
            .map(|name| format!(r#"{{"name":"{name}","versions":[1]}}"#))
            .collect::<Vec<_>>()
            .join(",");
        let (sender, requests) = mpsc::channel();
        thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                if answer(stream, &extensions, &sender).is_err() {
                    break;
                }
            }
        });
        let client = SubsonicClient::connect(url, Credentials::new("user", "secret"))?;
        Ok(Self {
            source: SubsonicTrackSource::new(Arc::new(client), AudioCodec::ALL.to_vec()),
            requests,
        })
    }

    pub(super) fn open(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
        rendition: Rendition,
    ) -> Result<(), StreamError> {
        self.source
            .open(track, position, quality, rendition)
            .map(drop)
    }

    pub(super) fn original(&self, track: &Track) -> Option<AuthenticatedUrl> {
        self.source.original(track)
    }

    pub(super) fn request_to(&self, path: &str) -> Result<String, Box<dyn Error>> {
        let route = format!(" {path}?");
        loop {
            let request = self.requests.recv_timeout(REQUEST_TIMEOUT)?;
            if request
                .lines()
                .next()
                .is_some_and(|line| line.contains(&route))
            {
                return Ok(request);
            }
        }
    }
}

fn answer(
    stream: TcpStream,
    extensions: &str,
    requests: &Sender<String>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head)? == 0 {
            return Ok(());
        }
    }
    let length = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        .unwrap_or_default();
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let request = format!("{head}{}", String::from_utf8_lossy(&body));
    let payload = if head.contains("getOpenSubsonicExtensions") {
        format!(r#","openSubsonicExtensions":[{extensions}]"#)
    } else if head.contains("getTranscodeDecision") {
        r#","transcodeDecision":{"canDirectPlay":false,"canTranscode":true,"transcodeParams":"p"}"#
            .to_owned()
    } else {
        String::new()
    };
    let reply = format!(
        r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1","openSubsonic":true{payload}}}}}"#
    );
    requests.send(request)?;
    write!(
        reader.get_mut(),
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    )?;
    Ok(())
}
