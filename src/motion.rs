//! Short, app-controlled transitions. No system animation flags or idle polling.
use crate::AppWindow;
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Tracks {
    reveal: f32,
    wheel: f32,
    transition: Option<Instant>,
    hovering: bool,
    caught: Option<Instant>,
    reaction: Option<Instant>,
    last: Option<Instant>,
}

fn glide(value: &mut f32, target: bool, dt: f32) -> bool {
    let goal = if target { 1. } else { 0. };
    *value += (goal - *value) * (1. - (-dt * 19.).exp());
    if (*value - goal).abs() < 0.005 {
        *value = goal;
    }
    *value != goal
}

impl Tracks {
    fn update(&mut self, ui: &AppWindow) -> bool {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0., |prev| now.duration_since(prev).as_secs_f32());
        let enabled = ui.get_motion();
        let age = self
            .caught
            .map(|t| now.duration_since(t).as_secs_f32())
            .unwrap_or(0.);
        if age >= 0.74 || !enabled {
            self.caught = None;
        }
        let show = self.hovering || self.caught.is_some();
        let mut running = self.caught.is_some();
        if let Some(t) = self.transition {
            let x = if enabled {
                (now.duration_since(t).as_secs_f32() / 0.18).min(1.)
            } else {
                1.
            };
            ui.set_arrived(1. - (1. - x).powi(3));
            if x >= 1. {
                self.transition = None;
            } else {
                running = true;
            }
        }
        if let Some(start) = self.reaction {
            let time = now.duration_since(start).as_secs_f32();
            if time >= 1.25 {
                ui.set_mood(-1);
                ui.set_beat(0.);
                self.reaction = None;
            } else {
                ui.set_beat((time / 0.55).min(1.));
                running |= enabled && time < 0.55;
            }
        }
        if enabled {
            running |= glide(&mut self.reveal, show, dt);
            running |= glide(&mut self.wheel, ui.get_quick(), dt);
        } else {
            self.reveal = if show { 1. } else { 0. };
            self.wheel = if ui.get_quick() { 1. } else { 0. };
        }
        ui.set_lift(self.reveal);
        ui.set_wheel(self.wheel);
        if self.caught.is_some() {
            ui.set_fold((age / 0.51).min(1.));
        } else if self.hovering || self.reveal == 0. {
            ui.set_fold(0.);
        }
        if !running {
            self.last = None;
        }
        running
    }
}

pub fn setup(ui: &AppWindow) {
    let tracks = Rc::new(RefCell::new(Tracks::default()));
    let timer = Rc::new(Timer::default());
    let reset = Timer::default();
    let toast = Timer::default();
    let weak = ui.as_weak();
    ui.on_motion_event(move |event| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = tracks.borrow_mut();
        if event >= 10 {
            if matches!(event, 10..=15 | 17 | 19) {
                state.transition = Some(Instant::now());
            }
            ui.set_sleepy(false);
            if matches!(event, 39 | 42 | 44) {
                let weak = ui.as_weak();
                let message = match event {
                    39 => "Copied to clipboard.",
                    42 | 43 => "Preferences saved.",
                    _ => "Failed",
                };
                let theme = ui.global::<crate::Theme>();
                let key = match event {
                    39 => 1,
                    42 | 43 => 0,
                    _ => 2,
                };
                use slint::Model;
                ui.set_toast(
                    theme
                        .get_terms()
                        .row_data(key)
                        .unwrap_or_else(|| message.into()),
                );
                toast.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(1600),
                    move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.set_toast("".into())
                        }
                    },
                );
            }
            ui.set_mood(event - 10);
            state.reaction = Some(Instant::now());
            let weak = ui.as_weak();
            let tracks = tracks.clone();
            reset.start(
                TimerMode::SingleShot,
                Duration::from_millis(1250),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.set_mood(-1);
                        ui.set_beat(0.);
                        tracks.borrow_mut().reaction = None;
                    }
                },
            );
        }
        match event {
            1 => {
                state.hovering = true;
                state.caught = None;
            }
            2 => {
                state.hovering = false;
            }
            3 => {
                state.hovering = false;
                if state.caught.is_none() && ui.get_motion() {
                    state.caught = Some(Instant::now());
                }
            }
            _ => {}
        }
        if !state.update(&ui) {
            timer.stop();
            return;
        }
        if timer.running() {
            return;
        }
        let weak = ui.as_weak();
        let state = tracks.clone();
        let stop = Rc::downgrade(&timer);
        timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            if let Some(ui) = weak.upgrade() {
                if !state.borrow_mut().update(&ui)
                    && let Some(t) = stop.upgrade()
                {
                    t.stop();
                }
            }
        });
    });
}
#[test]
fn glide_settles_and_reverses() {
    let mut v = 0.;
    assert!(glide(&mut v, true, 0.06));
    assert!(v > 0.5 && v < 1.);
    let old = v;
    glide(&mut v, false, 0.016);
    assert!(v < old && v > 0.);
    assert!(!glide(&mut v, false, 0.5));
    assert_eq!(v, 0.);
}
