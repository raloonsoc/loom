use std::{
    cell::{Cell, RefCell},
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use loom_domain::OutputDeviceId;
use objc2::{
    MainThreadMarker,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObjectProtocol, ProtocolObject},
};
use objc2_av_foundation::{
    AVAudioSpatializationFormats, AVPlayer, AVPlayerActionAtItemEnd, AVPlayerItem,
    AVPlayerItemDidPlayToEndTimeNotification, AVPlayerItemFailedToPlayToEndTimeNotification,
    AVPlayerItemStatus, AVPlayerTimeControlStatus, AVURLAsset,
};
use objc2_core_media::{CMTime, kCMTimeZero};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName, NSString, NSURL};

use super::{Shared, loader::LoaderDelegate};
use crate::native::{LoadId, NativePhase, NativeRequest};

const LOADER_QUEUE_NAME: &str = "loom-audio-loader";
const STREAM_URL: &str = "loom-stream://track/";
const STREAM_EXTENSION: &str = ".eac3";
const TIMESCALE: i32 = 1_000_000;
const DEVICE_HOST_SEPARATOR: char = ':';
const END_TOLERANCE_SECONDS: f64 = 1.0;

struct Observer(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Observer {
    fn new(name: &NSNotificationName, item: &AVPlayerItem, flag: Arc<AtomicBool>) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            flag.store(true, Ordering::SeqCst);
        });
        let object: &AnyObject = item;
        // SAFETY: the observed object is a live player item, the block only touches an
        // atomic, and it is removed from the center when the observer is dropped.
        let token = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(name),
                Some(object),
                None,
                &block,
            )
        };
        Self(token)
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        let token: &AnyObject = self.0.as_ref();
        // SAFETY: the token is the one this center returned when the observer was added.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(token) };
    }
}

struct Item {
    playback: Retained<AVPlayerItem>,
    load: Cell<LoadId>,
    pending_seek: Arc<AtomicU64>,
    target: Cell<Duration>,
    ended: Arc<AtomicBool>,
    broken: Arc<AtomicBool>,
    unfed: Arc<AtomicBool>,
    shared: Arc<Shared>,
    _observers: [Observer; 2],
    _delegate: Retained<LoaderDelegate>,
}

const NO_SEEK: u64 = 0;

pub(super) struct Host {
    player: Retained<AVPlayer>,
    queue: DispatchRetained<DispatchQueue>,
    item: RefCell<Option<Item>>,
    playing: Cell<bool>,
    seeks: Cell<u64>,
}

impl Host {
    pub(super) fn new(mtm: MainThreadMarker) -> Self {
        // SAFETY: creating a player and configuring it on the main thread.
        let player = unsafe {
            let player = AVPlayer::new(mtm);
            player.setActionAtItemEnd(AVPlayerActionAtItemEnd::Pause);
            player
        };
        Self {
            player,
            queue: DispatchQueue::new(LOADER_QUEUE_NAME, None),
            item: RefCell::new(None),
            playing: Cell::new(false),
            seeks: Cell::new(NO_SEEK),
        }
    }

    pub(super) fn load(&self, request: NativeRequest, shared: Arc<Shared>, mtm: MainThreadMarker) {
        self.unload();
        let address =
            NSString::from_str(&format!("{STREAM_URL}{}{STREAM_EXTENSION}", request.load.0));
        let Some(url) = NSURL::URLWithString(&address) else {
            shared.report(request.load, NativePhase::Failed, request.position);
            return;
        };
        let unfed = Arc::new(AtomicBool::new(false));
        let delegate = LoaderDelegate::new(
            request.url,
            request.container,
            Arc::clone(&shared),
            Arc::clone(&unfed),
        );
        // SAFETY: the asset, its loader delegate and the item are created on the main
        // thread, and the delegate outlives the asset because the item keeps it.
        let item = unsafe {
            let asset = AVURLAsset::URLAssetWithURL_options(&url, None);
            asset.resourceLoader().setDelegate_queue(
                Some(ProtocolObject::from_ref(&*delegate)),
                Some(&self.queue),
            );
            let item = AVPlayerItem::playerItemWithAsset(&asset, mtm);
            item.setAllowedAudioSpatializationFormats(AVAudioSpatializationFormats::Multichannel);
            item
        };
        let ended = Arc::new(AtomicBool::new(false));
        let broken = Arc::new(AtomicBool::new(false));
        // SAFETY: both notification names are immutable constants exported by AVFoundation.
        let observers = unsafe {
            [
                Observer::new(
                    AVPlayerItemDidPlayToEndTimeNotification,
                    &item,
                    Arc::clone(&ended),
                ),
                Observer::new(
                    AVPlayerItemFailedToPlayToEndTimeNotification,
                    &item,
                    Arc::clone(&broken),
                ),
            ]
        };
        // SAFETY: main-thread calls on a live player and item.
        unsafe { self.player.replaceCurrentItemWithPlayerItem(Some(&item)) };
        self.playing.set(false);
        // SAFETY: main-thread call on a live player.
        unsafe { self.player.pause() };
        self.set_amplitude(request.amplitude);
        self.set_output(request.device.as_ref());
        *self.item.borrow_mut() = Some(Item {
            playback: item,
            load: Cell::new(request.load),
            pending_seek: Arc::new(AtomicU64::new(NO_SEEK)),
            target: Cell::new(request.position),
            ended,
            broken,
            unfed,
            shared,
            _observers: observers,
            _delegate: delegate,
        });
        if request.position > Duration::ZERO {
            self.seek(request.load, request.position);
        }
    }

    pub(super) fn seek(&self, load: LoadId, position: Duration) {
        let item = self.item.borrow();
        let Some(item) = item.as_ref() else {
            return;
        };
        item.load.set(load);
        item.target.set(position);
        item.ended.store(false, Ordering::SeqCst);
        let seek = self.seeks.get().wrapping_add(1).max(1);
        self.seeks.set(seek);
        item.pending_seek.store(seek, Ordering::SeqCst);
        let pending = Arc::clone(&item.pending_seek);
        let completion = RcBlock::new(move |_: Bool| {
            let settled =
                pending.compare_exchange(seek, NO_SEEK, Ordering::SeqCst, Ordering::SeqCst);
            if settled.is_err() {
                tracing::trace!("a newer seek replaced this one");
            }
        });
        // SAFETY: main-thread call with valid times and a block that only touches an atomic.
        unsafe {
            let target = CMTime::with_seconds(position.as_secs_f64(), TIMESCALE);
            self.player
                .seekToTime_toleranceBefore_toleranceAfter_completionHandler(
                    target,
                    kCMTimeZero,
                    kCMTimeZero,
                    &completion,
                );
        }
    }

    pub(super) fn set_playing(&self, playing: bool) {
        self.playing.set(playing);
        // SAFETY: main-thread calls on a live player.
        unsafe {
            if playing {
                self.player.play();
            } else {
                self.player.pause();
            }
        }
    }

    pub(super) fn set_amplitude(&self, amplitude: f32) {
        // SAFETY: main-thread call on a live player.
        unsafe { self.player.setVolume(amplitude) };
    }

    pub(super) fn set_output(&self, device: Option<&OutputDeviceId>) {
        let uid = device.map(|device| {
            let id: &str = device.as_ref();
            let uid = id
                .split_once(DEVICE_HOST_SEPARATOR)
                .map_or(id, |(_, uid)| uid);
            NSString::from_str(uid)
        });
        // SAFETY: main-thread call; a missing identifier selects the system default.
        unsafe { self.player.setAudioOutputDeviceUniqueID(uid.as_deref()) };
    }

    pub(super) fn refresh(&self) {
        let item = self.item.borrow();
        let Some(item) = item.as_ref() else {
            return;
        };
        let load = item.load.get();
        let phase = self.phase(item);
        let position = if phase == NativePhase::Opening {
            item.target.get()
        } else {
            // SAFETY: main-thread call on a live player.
            let seconds = unsafe { self.player.currentTime().seconds() };
            Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(item.target.get())
        };
        item.shared.report(load, phase, position);
    }

    fn phase(&self, item: &Item) -> NativePhase {
        let phase = self.reported_phase(item);
        let starved = item.unfed.load(Ordering::SeqCst)
            && match phase {
                NativePhase::Opening | NativePhase::Waiting => true,
                NativePhase::Ended => self.stopped_early(item),
                NativePhase::Ready | NativePhase::Failed => false,
            };
        if starved { NativePhase::Failed } else { phase }
    }

    fn stopped_early(&self, item: &Item) -> bool {
        // SAFETY: main-thread reads on a live player and item.
        let (position, duration) = unsafe {
            (
                self.player.currentTime().seconds(),
                item.playback.duration().seconds(),
            )
        };
        position + END_TOLERANCE_SECONDS < duration
    }

    fn reported_phase(&self, item: &Item) -> NativePhase {
        // SAFETY: main-thread reads on a live player and item.
        let (status, error, waiting) = unsafe {
            (
                item.playback.status(),
                item.playback.error(),
                self.player.timeControlStatus()
                    == AVPlayerTimeControlStatus::WaitingToPlayAtSpecifiedRate,
            )
        };
        if status == AVPlayerItemStatus::Failed || item.broken.load(Ordering::SeqCst) {
            if let Some(error) = error {
                tracing::warn!(
                    domain = %error.domain(),
                    code = error.code(),
                    "the system player could not play the song"
                );
            }
            return NativePhase::Failed;
        }
        if status != AVPlayerItemStatus::ReadyToPlay
            || item.pending_seek.load(Ordering::SeqCst) != NO_SEEK
        {
            return NativePhase::Opening;
        }
        if item.ended.load(Ordering::SeqCst) {
            return NativePhase::Ended;
        }
        if waiting && self.playing.get() {
            return NativePhase::Waiting;
        }
        NativePhase::Ready
    }

    pub(super) fn unload(&self) {
        self.playing.set(false);
        // SAFETY: main-thread calls on a live player.
        unsafe {
            self.player.pause();
            self.player.replaceCurrentItemWithPlayerItem(None);
        }
        self.item.borrow_mut().take();
    }
}
