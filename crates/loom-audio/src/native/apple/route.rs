use std::{
    ffi::c_void,
    mem::size_of,
    ptr::{self, NonNull},
};

use loom_domain::RouteEndpoint;
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectPropertyScope, AudioObjectPropertySelector, kAudioDevicePropertyDataSource,
    kAudioDevicePropertyTransportType, kAudioDeviceTransportTypeBluetooth,
    kAudioDeviceTransportTypeBluetoothLE, kAudioDeviceTransportTypeBuiltIn,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyTranslateUIDToDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, kAudioObjectUnknown,
};
use objc2_foundation::NSString;

const HEADPHONES_DATA_SOURCE: u32 = u32::from_be_bytes(*b"hdpn");

pub(crate) fn output_route(uid: Option<&str>) -> RouteEndpoint {
    let Some(device) = uid.and_then(device_with_uid).or_else(default_device) else {
        return RouteEndpoint::Other;
    };
    let transport = read(
        device,
        kAudioDevicePropertyTransportType,
        kAudioObjectPropertyScopeGlobal,
    );
    let source = read(
        device,
        kAudioDevicePropertyDataSource,
        kAudioObjectPropertyScopeOutput,
    );
    endpoint(transport, source)
}

fn endpoint(transport: Option<u32>, source: Option<u32>) -> RouteEndpoint {
    match transport {
        Some(transport) if transport == kAudioDeviceTransportTypeBuiltIn => {
            if source == Some(HEADPHONES_DATA_SOURCE) {
                RouteEndpoint::Other
            } else {
                RouteEndpoint::BuiltInSpeakers
            }
        }
        Some(transport)
            if transport == kAudioDeviceTransportTypeBluetooth
                || transport == kAudioDeviceTransportTypeBluetoothLE =>
        {
            RouteEndpoint::BluetoothHeadphones
        }
        _ => RouteEndpoint::Other,
    }
}

fn address(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn read(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Option<u32> {
    let address = address(selector, scope);
    let mut value: u32 = 0;
    let mut size = u32::try_from(size_of::<u32>()).ok()?;
    // SAFETY: the address is valid and `size` matches the `u32` the property writes into.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0).then_some(value)
}

fn system_object() -> Option<AudioObjectID> {
    AudioObjectID::try_from(kAudioObjectSystemObject).ok()
}

fn default_device() -> Option<AudioObjectID> {
    read(
        system_object()?,
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
    )
    .filter(|device| *device != kAudioObjectUnknown)
}

fn device_with_uid(uid: &str) -> Option<AudioObjectID> {
    let address = address(
        kAudioHardwarePropertyTranslateUIDToDevice,
        kAudioObjectPropertyScopeGlobal,
    );
    let uid = NSString::from_str(uid);
    let qualifier: *const NSString = &raw const *uid;
    let mut device: AudioObjectID = kAudioObjectUnknown;
    let mut size = u32::try_from(size_of::<AudioObjectID>()).ok()?;
    // SAFETY: the qualifier is a pointer to a `CFString` reference, which `NSString`
    // is toll-free bridged with, and both sizes match what they describe.
    let status = unsafe {
        AudioObjectGetPropertyData(
            system_object()?,
            NonNull::from(&address),
            u32::try_from(size_of::<*const NSString>()).ok()?,
            ptr::from_ref(&qualifier).cast::<c_void>(),
            NonNull::from(&mut size),
            NonNull::from(&mut device).cast(),
        )
    };
    (status == 0 && device != kAudioObjectUnknown).then_some(device)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_built_in_speakers_and_bluetooth_render_surround_on_their_own() {
        assert_eq!(
            endpoint(Some(kAudioDeviceTransportTypeBuiltIn), None),
            RouteEndpoint::BuiltInSpeakers
        );
        assert_eq!(
            endpoint(
                Some(kAudioDeviceTransportTypeBuiltIn),
                Some(HEADPHONES_DATA_SOURCE)
            ),
            RouteEndpoint::Other
        );
        assert_eq!(
            endpoint(Some(kAudioDeviceTransportTypeBluetooth), None),
            RouteEndpoint::BluetoothHeadphones
        );
        assert_eq!(endpoint(None, None), RouteEndpoint::Other);
    }
}
