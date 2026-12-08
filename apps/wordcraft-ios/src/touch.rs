//! Touch gestures as a phone expects them, made from the pointer events egui gets for the first finger.
//!
//! egui turns a finger into a mouse: a drag on the page would select text, never scroll. This filter
//! sits in front of the app and decides what each touch is:
//!
//! - a **tap** (lift before moving or holding) arrives as a click where the finger touched;
//! - a **swipe** (moving past [`SLOP`] points) scrolls the view under the finger, like a trackpad;
//! - a **press and hold** ([`HOLD`] seconds without moving) arrives as a press, so moving afterwards
//!   drags: it selects text, moves a slider or resizes a picture;
//! - two fingers on the screen leave the pointer alone, so pinching zooms (egui reads the raw
//!   touches) and nothing is clicked or selected.

use std::collections::BTreeSet;

use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, TouchPhase, Vec2};

/// How far a finger moves, in points, before a touch is a swipe instead of a tap.
pub const SLOP: f32 = 10.0;
/// How long a finger rests, in seconds, before a touch is a press and hold.
pub const HOLD: f64 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// Down, not yet a tap, swipe or hold: the press is held back.
    Pending {
        start: Pos2,
        since: f64,
        modifiers: Modifiers,
    },
    /// Swiping: moves become scrolling, the release is dropped.
    Scrolling {
        last: Pos2,
    },
    /// Held: the press went through, so everything passes until the release.
    Dragging,
    /// More than one finger: the pointer does nothing until the last finger lifts.
    Pinching,
}

/// The gesture filter; one per window, fed every frame's input.
#[derive(Debug)]
pub struct Touch {
    state: State,
    fingers: BTreeSet<u64>,
}

impl Default for Touch {
    fn default() -> Self {
        Self { state: State::Idle, fingers: BTreeSet::new() }
    }
}

impl Touch {
    /// Rewrites this frame's pointer events in place. Returns `true` while a press is held back, so
    /// the caller asks for another frame and a resting finger becomes a hold on time.
    pub fn filter(&mut self, raw: &mut RawInput) -> bool {
        let now = raw.time.unwrap_or(0.0);
        let events = std::mem::take(&mut raw.events);
        let mut out = Vec::with_capacity(events.len());
        for event in events {
            if let Event::Touch { id, phase, .. } = &event {
                match phase {
                    TouchPhase::Start => {
                        self.fingers.insert(id.0);
                    }
                    TouchPhase::End | TouchPhase::Cancel => {
                        self.fingers.remove(&id.0);
                    }
                    TouchPhase::Move => {}
                }
                if self.fingers.len() > 1 && self.state != State::Pinching {
                    self.start_pinch(&mut out);
                }
                out.push(event);
                continue;
            }
            self.step(event, now, &mut out);
        }
        self.expire(now, &mut out);
        raw.events = out;
        matches!(self.state, State::Pending { .. })
    }

    fn step(&mut self, event: Event, now: f64, out: &mut Vec<Event>) {
        match (self.state, &event) {
            (State::Idle, Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers }) => {
                self.state = State::Pending { start: *pos, since: now, modifiers: *modifiers };
                // The finger's position goes through, so hover and tooltips follow it.
                out.push(Event::PointerMoved(*pos));
            }
            (State::Pending { start, .. }, Event::PointerMoved(pos)) => {
                if pos.distance(start) > SLOP {
                    self.state = State::Scrolling { last: start };
                    self.scroll(*pos, out);
                }
            }
            (State::Pending { start, modifiers, .. }, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. }) => {
                // A tap: the click lands where the finger first touched.
                out.push(press(start, modifiers, true));
                out.push(press(start, modifiers, false));
                self.state = State::Idle;
            }
            (State::Scrolling { .. }, Event::PointerMoved(pos)) => self.scroll(*pos, out),
            (State::Scrolling { .. } | State::Pinching, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. }) => {
                self.state = State::Idle;
            }
            (State::Scrolling { .. } | State::Pinching, Event::PointerMoved(_) | Event::PointerButton { .. }) => {}
            (State::Dragging, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. }) => {
                self.state = State::Idle;
                out.push(event);
            }
            (_, Event::PointerGone) => {
                if let State::Pending { start, modifiers, .. } = self.state {
                    out.push(press(start, modifiers, true));
                    out.push(press(start, modifiers, false));
                }
                if self.fingers.is_empty() {
                    self.state = State::Idle;
                }
                out.push(event);
            }
            _ => out.push(event),
        }
    }

    /// A finger that rested long enough becomes a press at the spot it touched.
    fn expire(&mut self, now: f64, out: &mut Vec<Event>) {
        if let State::Pending { start, since, modifiers } = self.state
            && now - since >= HOLD
        {
            out.push(press(start, modifiers, true));
            self.state = State::Dragging;
        }
    }

    fn scroll(&mut self, pos: Pos2, out: &mut Vec<Event>) {
        if let State::Scrolling { last } = self.state {
            let delta: Vec2 = pos - last;
            if delta != Vec2::ZERO {
                out.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta,
                    phase: TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                    source: MouseWheelSource::Trackpad,
                });
            }
            self.state = State::Scrolling { last: pos };
        }
    }

    /// A second finger: a press that already went through is let go where it is, so pinching never
    /// leaves a drag behind.
    fn start_pinch(&mut self, out: &mut Vec<Event>) {
        if self.state == State::Dragging {
            out.push(Event::PointerGone);
        }
        self.state = State::Pinching;
    }
}

fn press(pos: Pos2, modifiers: Modifiers, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }
}

#[cfg(test)]
mod tests {
    use egui::{TouchDeviceId, TouchId};

    use super::*;

    fn frame(touch: &mut Touch, time: f64, events: Vec<Event>) -> Vec<Event> {
        let mut raw = RawInput { time: Some(time), events, ..Default::default() };
        touch.filter(&mut raw);
        raw.events
    }

    fn down(x: f32, y: f32) -> Event {
        press(Pos2::new(x, y), Modifiers::NONE, true)
    }

    fn up(x: f32, y: f32) -> Event {
        press(Pos2::new(x, y), Modifiers::NONE, false)
    }

    fn moved(x: f32, y: f32) -> Event {
        Event::PointerMoved(Pos2::new(x, y))
    }

    fn finger(id: u64, phase: TouchPhase) -> Event {
        Event::Touch { device_id: TouchDeviceId(0), id: TouchId(id), phase, pos: Pos2::ZERO, force: None }
    }

    fn presses(events: &[Event]) -> Vec<bool> {
        events.iter().filter_map(|e| if let Event::PointerButton { pressed, .. } = e { Some(*pressed) } else { None }).collect()
    }

    fn scrolled(events: &[Event]) -> Vec2 {
        events.iter().fold(Vec2::ZERO, |sum, e| if let Event::MouseWheel { delta, .. } = e { sum + *delta } else { sum })
    }

    #[test]
    fn a_tap_clicks_where_the_finger_touched() {
        let mut t = Touch::default();
        assert!(presses(&frame(&mut t, 0.0, vec![down(50.0, 50.0)])).is_empty(), "the press waits");
        let out = frame(&mut t, 0.1, vec![moved(53.0, 51.0), up(53.0, 51.0)]);
        assert_eq!(presses(&out), [true, false]);
        assert!(out.iter().any(|e| matches!(e, Event::PointerButton { pos, .. } if *pos == Pos2::new(50.0, 50.0))));
    }

    #[test]
    fn a_swipe_scrolls_the_content_with_the_finger_and_clicks_nothing() {
        let mut t = Touch::default();
        let mut all = frame(&mut t, 0.0, vec![down(100.0, 300.0)]);
        all.extend(frame(&mut t, 0.05, vec![moved(100.0, 250.0)]));
        all.extend(frame(&mut t, 0.1, vec![moved(100.0, 150.0), up(100.0, 150.0)]));
        assert!(presses(&all).is_empty(), "no click or selection: {all:?}");
        let delta = scrolled(&all);
        assert!(delta.y < -100.0, "an upward swipe moves the content up: {delta:?}");
    }

    #[test]
    fn a_held_finger_drags_after_the_hold() {
        let mut t = Touch::default();
        assert!(frame(&mut t, 0.0, vec![down(10.0, 10.0)]).iter().all(|e| !matches!(e, Event::PointerButton { .. })));
        assert_eq!(presses(&frame(&mut t, HOLD + 0.01, vec![])), [true], "the hold presses");
        let out = frame(&mut t, HOLD + 0.1, vec![moved(80.0, 10.0), up(80.0, 10.0)]);
        assert_eq!(presses(&out), [false]);
        assert!(out.contains(&moved(80.0, 10.0)), "the drag moves through");
        assert_eq!(scrolled(&out), Vec2::ZERO);
    }

    #[test]
    fn a_second_finger_neither_clicks_nor_scrolls() {
        let mut t = Touch::default();
        let mut all = frame(&mut t, 0.0, vec![finger(1, TouchPhase::Start), down(10.0, 10.0)]);
        all.extend(frame(&mut t, 0.02, vec![finger(2, TouchPhase::Start), moved(60.0, 60.0)]));
        all.extend(frame(&mut t, 0.3, vec![finger(1, TouchPhase::End), finger(2, TouchPhase::End), up(60.0, 60.0)]));
        assert!(presses(&all).is_empty(), "{all:?}");
        assert_eq!(scrolled(&all), Vec2::ZERO);
        // The next touch is a plain tap again.
        frame(&mut t, 1.0, vec![down(5.0, 5.0)]);
        assert_eq!(presses(&frame(&mut t, 1.05, vec![up(5.0, 5.0)])), [true, false]);
    }
}
