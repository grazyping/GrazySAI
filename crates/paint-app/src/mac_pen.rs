//! AppKit delivers tablet samples as standalone events or mouse subtypes.
use super::PenFeed;
use block2::RcBlock;
use objc2_app_kit::{
    NSEvent, NSEventMask as Mask, NSEventSubtype, NSEventType, NSPointingDeviceType,
};
use std::{ptr::NonNull, time::Instant};

pub(super) fn install(feed: PenFeed, ctx: eframe::egui::Context) {
    let mask =
        Mask::LeftMouseDown | Mask::LeftMouseDragged | Mask::TabletPoint | Mask::TabletProximity;
    let block = RcBlock::new(move |ptr: NonNull<NSEvent>| {
        // SAFETY: AppKit supplies a live NSEvent for the duration of the callback.
        let event = unsafe { ptr.as_ref() };
        let ty = event.r#type();
        if let Ok(mut state) = feed.lock() {
            if ty == NSEventType::TabletProximity {
                state.eraser = event.isEnteringProximity()
                    && event.pointingDeviceType() == NSPointingDeviceType::Eraser;
                state.at = None;
            } else if ty == NSEventType::TabletPoint
                || event.subtype() == NSEventSubtype::TabletPoint
            {
                let tilt = event.tilt();
                state.api = "AppKit";
                state.info = "AppKit".into();
                state.pressure = event.pressure().clamp(0., 1.);
                state.tilt = (tilt.x.hypot(tilt.y) as f32 * 1.5).min(1.);
                state.tilt_heading = (-tilt.y).atan2(tilt.x) as f32;
                state.rotation = (event.rotation() / 360.).rem_euclid(1.);
                state.at = Some(Instant::now());
                ctx.request_repaint();
            } else if ty == NSEventType::LeftMouseDown {
                state.at = None;
            }
        }
        ptr.as_ptr()
    });
    // SAFETY: installed on the UI thread. AppKit copies the owning block,
    // which returns the original event unchanged and never retains its pointer.
    let _monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) };
}
