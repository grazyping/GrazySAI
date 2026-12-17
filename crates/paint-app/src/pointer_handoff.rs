//! Correct only the discontinuity back to the mouse's saved pre-tablet position.
use eframe::egui::{Event, Pos2, RawInput};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Handoff {
    mouse: Option<Pos2>,
    pen: Option<Pos2>,
    sample: Option<Instant>,
    contact: bool,
}

impl Handoff {
    pub(crate) fn process(&mut self, raw: &mut RawInput, sample: Option<Instant>) -> Option<Pos2> {
        if !raw.focused {
            *self = Self::default();
            return None;
        }
        let mut tablet = sample.is_some() && sample != self.sample;
        self.sample = sample;
        for e in &raw.events {
            if let Event::Touch { phase, force, .. } = e {
                if force.is_some() || self.contact {
                    tablet = true;
                    self.contact = matches!(
                        phase,
                        eframe::egui::TouchPhase::Start | eframe::egui::TouchPhase::Move
                    );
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
                    if tablet || self.contact {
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
        correction.and(self.mouse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, Modifiers, PointerButton};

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
