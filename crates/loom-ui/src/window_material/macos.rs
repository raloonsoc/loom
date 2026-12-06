use gpui_kit::{Window, WindowBackgroundAppearance};
use loom_domain::WindowMaterial;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol};
use objc2::{ClassType, MainThreadMarker};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSGlassEffectView, NSGlassEffectViewStyle, NSView,
    NSWindowOrderingMode, NSWorkspace,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::SystemMaterials;

pub(super) const OFFERED: &[WindowMaterial] = &[
    WindowMaterial::Opaque,
    WindowMaterial::Blurred,
    WindowMaterial::Glass,
];

const GLASS_CLASS: &std::ffi::CStr = c"NSGlassEffectView";

pub(super) fn system() -> SystemMaterials {
    SystemMaterials {
        transparency: !NSWorkspace::sharedWorkspace()
            .accessibilityDisplayShouldReduceTransparency(),
        blur: true,
        native: has_glass().then_some(WindowMaterial::Glass),
    }
}

pub(super) fn apply(window: &mut Window, wanted: WindowBackgroundAppearance, _dark: bool) {
    window.set_background_appearance(WindowBackgroundAppearance::Opaque);
    window.set_background_appearance(wanted);
    apply_glass(window, wanted == WindowBackgroundAppearance::Transparent);
}

fn has_glass() -> bool {
    AnyClass::get(GLASS_CLASS).is_some()
}

fn gpui_view(window: &Window) -> Option<Retained<NSView>> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: GPUI hands out its window's `NSView`, which lives as long as the
    // window, so retaining it here keeps a valid reference.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
}

fn apply_glass(window: &Window, glass: bool) {
    if !has_glass() {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(view) = gpui_view(window) else {
        return;
    };
    // SAFETY: a view's superview is a plain AppKit getter, called on the main
    // thread that `MainThreadMarker` proved we are on.
    let Some(content) = (unsafe { view.superview() }) else {
        return;
    };
    for subview in content.subviews() {
        if subview.isKindOfClass(NSGlassEffectView::class()) {
            subview.removeFromSuperview();
        }
    }
    if !glass {
        return;
    }
    let effect = NSGlassEffectView::initWithFrame(mtm.alloc(), content.bounds());
    effect.setStyle(NSGlassEffectViewStyle::Regular);
    effect.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    content.addSubview_positioned_relativeTo(&effect, NSWindowOrderingMode::Below, Some(&view));
}
