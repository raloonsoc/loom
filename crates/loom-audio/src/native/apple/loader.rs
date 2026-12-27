use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use loom_domain::{AuthenticatedUrl, SpatialContainer};
use objc2::{
    AnyThread, DefinedClass, Message as _, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol},
};
use objc2_av_foundation::{
    AVAssetResourceLoader, AVAssetResourceLoaderDelegate, AVAssetResourceLoadingRequest,
};
use objc2_foundation::{NSData, NSError, NSString};

use super::Shared;
use crate::native::feed::{ByteSpan, Describe, Feed, Reply};

const LOADER_THREAD_NAME: &str = "loom-audio-range";
const ERROR_DOMAIN: &str = "LoomStream";
const ERROR_CODE: isize = 1;

pub(super) struct Source {
    url: AuthenticatedUrl,
    declared: SpatialContainer,
    sniffed: OnceLock<SpatialContainer>,
    shared: Arc<Shared>,
    unfed: Arc<AtomicBool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "LoomStreamLoader"]
    #[ivars = Arc<Source>]
    pub(super) struct LoaderDelegate;

    // SAFETY: `NSObjectProtocol` asks nothing beyond what `NSObject` provides.
    unsafe impl NSObjectProtocol for LoaderDelegate {}

    // SAFETY: the method signature matches the protocol declaration.
    unsafe impl AVAssetResourceLoaderDelegate for LoaderDelegate {
        #[unsafe(method(resourceLoader:shouldWaitForLoadingOfRequestedResource:))]
        fn should_wait_for_loading(
            &self,
            _loader: &AVAssetResourceLoader,
            request: &AVAssetResourceLoadingRequest,
        ) -> bool {
            answer(Arc::clone(self.ivars()), request)
        }
    }
);

impl LoaderDelegate {
    pub(super) fn new(
        url: AuthenticatedUrl,
        container: SpatialContainer,
        shared: Arc<Shared>,
        unfed: Arc<AtomicBool>,
    ) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Arc::new(Source {
            url,
            declared: container,
            sniffed: OnceLock::new(),
            shared,
            unfed,
        }));
        // SAFETY: `init` is the designated initializer of `NSObject`.
        unsafe { msg_send![super(this), init] }
    }
}

struct Pending(Retained<AVAssetResourceLoadingRequest>);

// SAFETY: AVFoundation documents that a loading request may be answered
// asynchronously from any thread, and only the thread that receives it uses it.
unsafe impl Send for Pending {}

struct Answer {
    pending: Pending,
}

impl Reply for Answer {
    fn describe(&mut self, total_length: u64, container: SpatialContainer) {
        // SAFETY: the information request belongs to this unfinished loading request.
        let Some(information) = (unsafe { self.pending.0.contentInformationRequest() }) else {
            return;
        };
        // SAFETY: setting the answer of a live information request before finishing it.
        unsafe {
            information.setContentType(Some(&NSString::from_str(content_type(container))));
            information.setContentLength(i64::try_from(total_length).unwrap_or(i64::MAX));
            information.setByteRangeAccessSupported(true);
        }
    }

    fn supply(&mut self, bytes: &[u8]) {
        // SAFETY: the data request belongs to this unfinished loading request.
        if let Some(data) = unsafe { self.pending.0.dataRequest() } {
            // SAFETY: the bytes are copied into an immutable object before being handed over.
            unsafe { data.respondWithData(&NSData::with_bytes(bytes)) };
        }
    }

    fn is_cancelled(&self) -> bool {
        // SAFETY: reading a flag of a live loading request.
        unsafe { self.pending.0.isCancelled() }
    }
}

fn answer(source: Arc<Source>, request: &AVAssetResourceLoadingRequest) -> bool {
    // SAFETY: reading the parts of a live loading request.
    let (information, data) =
        unsafe { (request.contentInformationRequest(), request.dataRequest()) };
    let span = data.map_or(
        ByteSpan {
            offset: 0,
            length: Some(0),
        },
        |data| {
            // SAFETY: reading the range of a live data request.
            let (offset, length, to_end) = unsafe {
                (
                    data.requestedOffset(),
                    data.requestedLength(),
                    data.requestsAllDataToEndOfResource(),
                )
            };
            ByteSpan {
                offset: u64::try_from(offset).unwrap_or_default(),
                length: (!to_end).then(|| u64::try_from(length).unwrap_or_default()),
            }
        },
    );
    let describe = if information.is_some() {
        Describe::Length
    } else {
        Describe::Skip
    };
    let mut reply = Answer {
        pending: Pending(request.retain()),
    };
    thread::Builder::new()
        .name(LOADER_THREAD_NAME.into())
        .spawn(move || {
            let outcome = Feed {
                url: &source.url,
                declared: source.declared,
                sniffed: &source.sniffed,
                span,
                describe,
            }
            .run(&mut reply, |surround| source.shared.found(surround));
            finish(&reply, outcome.err(), &source.unfed);
        })
        .inspect_err(|error| tracing::error!(%error, "failed to spawn the stream loader"))
        .is_ok()
}

fn finish(reply: &Answer, error: Option<crate::StreamError>, unfed: &AtomicBool) {
    if reply.is_cancelled() {
        return;
    }
    let request = &reply.pending.0;
    let Some(error) = error else {
        // SAFETY: a live, uncancelled request is finished exactly once.
        unsafe { request.finishLoading() };
        return;
    };
    tracing::warn!(%error, "could not load the song for the system player");
    unfed.store(true, Ordering::SeqCst);
    // SAFETY: a nil user info dictionary is allowed.
    let failure = unsafe {
        NSError::errorWithDomain_code_userInfo(&NSString::from_str(ERROR_DOMAIN), ERROR_CODE, None)
    };
    // SAFETY: a live, uncancelled request is finished exactly once.
    unsafe { request.finishLoadingWithError(Some(&failure)) };
}

const fn content_type(container: SpatialContainer) -> &'static str {
    match container {
        SpatialContainer::Mp4 => "public.mpeg-4",
        SpatialContainer::M4a => "com.apple.m4a-audio",
        SpatialContainer::Eac3 => "public.enhanced-ac3-audio",
        SpatialContainer::Ac3 => "public.ac3-audio",
        SpatialContainer::Flac => "org.xiph.flac",
        SpatialContainer::Wave => "com.microsoft.waveform-audio",
        SpatialContainer::Aiff => "public.aiff-audio",
        SpatialContainer::Caf => "com.apple.coreaudio-format",
    }
}
