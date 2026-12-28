//! Correct only the discontinuity back to the mouse's saved pre-tablet position.
use eframe::egui::{Event, Pos2, RawInput};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Handoff {
    pub(crate) rebased_mouse: bool,
    mouse: Option<Pos2>,
    pen: Option<Pos2>,
    sample: Option<Instant>,
    contact: Option<(eframe::egui::TouchDeviceId, eframe::egui::TouchId)>,
}

impl Handoff {
    pub(crate) fn process(&mut self, raw: &mut RawInput, sample: Option<Instant>) -> Option<Pos2> {
        self.rebased_mouse = false;
        if !raw.focused {
            *self = Self::default();
            return None;
        }
        let mut tablet = sample.is_some() && sample != self.sample;
        self.sample = sample;
        let mut lifted = None;
        for e in &raw.events {
            if let Event::Touch {
                device_id,
                id,
                phase,
                force,
                pos,
            } = e
            {
                // Pressure can disappear on lift. Only the owning contact
                // may complete the handoff, even if another device reuses its ID.
                let key = (*device_id, *id);
                let active = matches!(
                    phase,
                    eframe::egui::TouchPhase::Start | eframe::egui::TouchPhase::Move
                );
                if self.contact == Some(key)
                    || (self.contact.is_none() && active && force.is_some())
                {
                    tablet = true;
                    lifted = if *phase == eframe::egui::TouchPhase::End {
                        Some(*pos)
                    } else {
                        None
                    };
                    if *phase == eframe::egui::TouchPhase::Cancel {
                        self.mouse = None;
                        self.pen = None;
                    }
                    self.contact = active.then_some(key);
                }
            }
        }
        let mut correction = None;
        for event in &mut raw.events {
            match event {
                Event::PointerGone if !tablet => {
                    self.mouse = None;
                    self.pen = None;
                    correction = None;
                }
                Event::PointerMoved(pos) | Event::PointerButton { pos, .. } => {
                    if tablet || self.contact.is_some() {
                        self.pen = Some(*pos);
                        continue;
                    }
                    // Keep the small first mouse delta. Rebase all coordinates in
                    // this batch so the first click and the native cursor agree.
                    if let (Some(a), Some(b)) = (self.mouse, self.pen) {
                        if b.distance(a) >= 96.0 && pos.distance(a) <= 32.0 {
                            correction = Some(b - a);
                        } else if pos.distance(b) <= 4.0 {
                            continue;
                        }
                    }
                    if let Some(delta) = correction {
                        let next = *pos + delta;
                        if raw.screen_rect.is_none_or(|r| r.contains(next)) {
                            *pos = next;
                        } else {
                            correction = None;
                        }
                    }
                    self.pen = None;
                    self.mouse = Some(*pos);
                }
                _ => {}
            }
        }
        // egui-winit ends an Ink contact with PointerGone. The last release
        // button can carry an older position. Use the touch packet itself.
        if let Some(end) = lifted.filter(|p| raw.screen_rect.is_some_and(|r| r.contains(*p))) {
            self.pen = Some(end);
            return Some(end);
        }
        self.rebased_mouse = correction.is_some();
        correction.and(self.mouse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, Modifiers, PointerButton};

    #[test]
    fn secondary_touch_cannot_lift_or_cancel_pen() {
        use eframe::egui::{Rect, TouchDeviceId, TouchId, TouchPhase};
        let pen = pos2(300.0, 200.0);
        let finger = pos2(80.0, 70.0);
        let touch = |(device, id), phase, force, pos| Event::Touch {
            device_id: TouchDeviceId(device),
            id: TouchId(id),
            phase,
            force,
            pos,
        };
        for other in [(2, 1), (1, 2)] {
            for phase in [TouchPhase::End, TouchPhase::Cancel] {
                for force in [None, Some(0.2)] {
                    let mut h = Handoff::default();
                    let mut raw = RawInput {
                        focused: true,
                        screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(800.0, 600.0))),
                        ..Default::default()
                    };
                    raw.events = vec![
                        touch((1, 1), TouchPhase::Start, Some(0.5), pen),
                        touch(other, TouchPhase::Start, force, finger),
                    ];
                    assert_eq!(h.process(&mut raw, None), None);
                    raw.events = vec![touch(other, phase, force, finger)];
                    assert_eq!(h.process(&mut raw, None), None);
                    raw.events = vec![touch((1, 1), TouchPhase::End, None, pen)];
                    assert_eq!(h.process(&mut raw, None), Some(pen));
                }
            }
        }
    }

    #[test]
    fn ink_lift_synchronizes_even_before_the_first_mouse_event() {
        let mut h = Handoff::default();
        let mut raw = RawInput {
            focused: true,
            screen_rect: Some(eframe::egui::Rect::from_min_max(
                Pos2::ZERO,
                pos2(1920.0, 992.0),
            )),
            ..Default::default()
        };
        let end = pos2(980.0, 561.0);
        let touch = |phase, force| Event::Touch {
            device_id: eframe::egui::TouchDeviceId(1),
            id: eframe::egui::TouchId(1),
            phase,
            force,
            pos: end,
        };
        raw.events = vec![touch(eframe::egui::TouchPhase::Start, Some(0.4))];
        assert_eq!(h.process(&mut raw, None), None);
        raw.events = vec![
            touch(eframe::egui::TouchPhase::End, None),
            Event::PointerGone,
        ];
        assert_eq!(h.process(&mut raw, None), Some(end));
        assert!(!h.rebased_mouse);
        raw.events = vec![touch(eframe::egui::TouchPhase::End, None)];
        assert_eq!(h.process(&mut raw, None), None);
    }

    #[test]
    fn restores_once_and_rebases_first_click() {
        let mut h = Handoff::default();
        let mut raw = RawInput {
            focused: true,
            ..Default::default()
        };
        let a = pos2(40.0, 20.0);
        let b = pos2(600.0, 200.0);
        raw.events = vec![Event::PointerMoved(a)];
        assert_eq!(h.process(&mut raw, None), None);
        let sample = Some(Instant::now());
        raw.events = vec![Event::PointerMoved(b)];
        assert_eq!(h.process(&mut raw, sample), None);
        raw.events = vec![
            Event::PointerMoved(pos2(42.0, 20.0)),
            Event::PointerButton {
                pos: pos2(42.0, 20.0),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ];
        let target = pos2(602.0, 200.0);
        assert_eq!(h.process(&mut raw, sample), Some(target));
        assert!(h.rebased_mouse);
        assert!(matches!(raw.events[1], Event::PointerButton { pos, .. } if pos == target));
        raw.events = vec![Event::PointerMoved(a)];
        assert_eq!(h.process(&mut raw, sample), None);
    }
    #[test]
    fn mouse_motion_and_focus_changes_do_not_warp() {
        let mut h = Handoff::default();
        let mut raw = RawInput {
            focused: true,
            ..Default::default()
        };
        let a = pos2(40.0, 20.0);
        let b = pos2(600.0, 200.0);
        for pos in [a, b, a] {
            raw.events = vec![Event::PointerMoved(pos)];
            assert_eq!(h.process(&mut raw, None), None);
        }
        raw.events = vec![Event::PointerMoved(b)];
        h.process(&mut raw, Some(Instant::now()));
        raw.focused = false;
        h.process(&mut raw, None);
        raw.focused = true;
        raw.events = vec![Event::PointerMoved(a)];
        assert_eq!(h.process(&mut raw, None), None);
    }
}
