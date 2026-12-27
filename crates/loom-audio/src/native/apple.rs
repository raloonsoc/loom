mod host;
mod loader;
mod route;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use dispatch2::{DispatchQueue, MainThreadBound};
use loom_domain::{OutputDeviceId, Surround};
use objc2::MainThreadMarker;

use self::host::Host;
use super::{LoadId, NativePhase, NativePlayer, NativeRequest, NativeStatus};
pub(crate) use route::output_route;

#[derive(Default)]
struct Shared(Mutex<NativeStatus>);

impl Shared {
    fn status(&self) -> MutexGuard<'_, NativeStatus> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn expect(&self, load: LoadId, position: Duration) {
        let mut status = self.status();
        let surround = (status.load == load).then_some(status.surround).flatten();
        *status = NativeStatus {
            load,
            position,
            surround,
            phase: NativePhase::Opening,
        };
    }

    fn renumber(&self, load: LoadId, position: Duration) {
        let mut status = self.status();
        status.load = load;
        status.position = position;
        status.phase = NativePhase::Opening;
    }

    fn report(&self, load: LoadId, phase: NativePhase, position: Duration) {
        let mut status = self.status();
        if status.load == load {
            status.phase = phase;
            status.position = position;
        }
    }

    fn found(&self, surround: Surround) {
        self.status().surround = Some(surround);
    }
}

type HostSlot = Mutex<Option<MainThreadBound<Host>>>;

#[derive(Default)]
pub(super) struct ApplePlayer {
    host: Arc<HostSlot>,
    shared: Arc<Shared>,
    loaded: bool,
}

impl ApplePlayer {
    fn on_main(&self, work: impl FnOnce(&Host, MainThreadMarker) + Send + 'static) {
        let slot = Arc::clone(&self.host);
        DispatchQueue::main().exec_async(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let mut host = slot.lock().unwrap_or_else(PoisonError::into_inner);
            let host = host.get_or_insert_with(|| MainThreadBound::new(Host::new(mtm), mtm));
            work(host.get(mtm), mtm);
        });
    }
}

impl NativePlayer for ApplePlayer {
    fn load(&mut self, request: NativeRequest) {
        self.loaded = true;
        self.shared = Arc::default();
        self.shared.expect(request.load, request.position);
        let shared = Arc::clone(&self.shared);
        self.on_main(move |host, mtm| host.load(request, shared, mtm));
    }

    fn seek(&mut self, load: LoadId, position: Duration) {
        self.shared.renumber(load, position);
        self.on_main(move |host, _| host.seek(load, position));
    }

    fn set_playing(&mut self, playing: bool) {
        self.on_main(move |host, _| host.set_playing(playing));
    }

    fn set_amplitude(&mut self, amplitude: f32) {
        self.on_main(move |host, _| host.set_amplitude(amplitude));
    }

    fn set_output(&mut self, device: Option<OutputDeviceId>) {
        self.on_main(move |host, _| host.set_output(device.as_ref()));
    }

    fn stop(&mut self) {
        if !std::mem::take(&mut self.loaded) {
            return;
        }
        let slot = Arc::clone(&self.host);
        DispatchQueue::main().exec_async(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let host = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(host) = host {
                host.get(mtm).unload();
            }
        });
    }

    fn status(&mut self) -> NativeStatus {
        if self.loaded {
            self.on_main(|host, _| host.refresh());
        }
        *self.shared.status()
    }
}

impl Drop for ApplePlayer {
    fn drop(&mut self) {
        self.stop();
    }
}
