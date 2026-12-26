// SPDX-License-Identifier: GPL-3.0-or-later

use crate::logic::controls::turning::math::M34;
use crate::logic::controls::turning::monado::MonadoBackend;
use crate::logic::controls::turning::turn::{self, Dir};
use crate::logic::controls::turning::{Mode, Profile, Report};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const ARGUMENT: &str = "--turning-worker";
const GAME_EVERY: Duration = Duration::from_secs(1);
const GONE_AFTER: u32 = 5;
const LONGEST_STEP: f32 = 0.05;
const TURNING_PAUSE: Duration = Duration::from_millis(4);
const READING_PAUSE: Duration = Duration::from_millis(15);
const IDLE_PAUSE: Duration = Duration::from_millis(100);

#[derive(Default)]
struct Wish {
    profile: Option<Profile>,
    quit: bool,
}

struct Stepper {
    dir: Dir,
}

impl Stepper {
    fn tick(&mut self, profile: Profile, stick: Option<(f32, f32)>, dt: f32) -> f32 {
        let new_dir = stick.map_or(Dir::Idle, |(x, y)| turn::next(self.dir, x, y));
        let entering = new_dir != Dir::Idle && new_dir != self.dir;
        self.dir = new_dir;
        match profile.mode {
            Mode::Smooth => new_dir.sign() * profile.speed.to_radians() * dt,
            Mode::Snap if entering => new_dir.sign() * profile.angle.to_radians(),
            Mode::Snap => 0.0,
        }
    }
}

pub fn run_if_asked() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|arg| arg != ARGUMENT) {
        return false;
    }
    let json = args.next().map(PathBuf::from).unwrap_or_default();
    let wish = Arc::new(Mutex::new(Wish::default()));
    let reader = wish.clone();
    std::thread::spawn(move || read_wishes(&reader));
    match MonadoBackend::connect(&json) {
        Ok(backend) => run(backend, &wish),
        Err(err) => report(&Report::Error(err)),
    }
    true
}

fn read_wishes(wish: &Mutex<Wish>) {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if let Ok(profile) = serde_json::from_str(&line) {
            change(wish, |wish| wish.profile = profile);
        }
    }
    change(wish, |wish| wish.quit = true);
}

fn change(wish: &Mutex<Wish>, action: impl FnOnce(&mut Wish)) {
    action(&mut wish.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
}

fn report(report: &Report) {
    let text = serde_json::to_string(report).unwrap_or_default();
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}").and_then(|()| out.flush());
}

fn run(mut backend: MonadoBackend, wish: &Mutex<Wish>) {
    report(&Report::Ready);
    let mut step = Stepper { dir: Dir::Idle };
    let mut ours = M34::IDENTITY;
    let mut game = None;
    let mut missing = 0;
    let mut game_at = Instant::now();
    let mut last = Instant::now();
    loop {
        if backend.poll_events().map_or(true, |events| events.quit) {
            break;
        }
        let now = Instant::now();
        if now >= game_at {
            game_at = now + GAME_EVERY;
            let found = backend.primary_app();
            missing = if found.is_some() { 0 } else { missing + 1 };
            if found != game && (found.is_some() || missing >= GONE_AFTER) {
                report(&Report::Game(found.clone()));
                game = found;
            }
        }
        let (profile, quit) = {
            let wish = wish.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            (wish.profile, wish.quit)
        };
        if quit {
            break;
        }
        let Some(profile) = profile else {
            step.dir = Dir::Idle;
            undo(&backend, &mut ours);
            std::thread::sleep(IDLE_PAUSE);
            last = Instant::now();
            continue;
        };
        let stick = if backend.focused() { backend.read_stick().ok() } else { None };
        let stick = stick.filter(|stick| stick.active).map(|stick| (stick.x, stick.y));
        let dt = (now - last).as_secs_f32().min(LONGEST_STEP);
        last = now;
        let theta = step.tick(profile, stick, dt);
        if theta != 0.0 && let Ok(Some(head)) = backend.head_root() {
            let turn = origin_turn(head, theta);
            if backend.transform_origins(&turn).is_ok() {
                ours = turn.mul(&ours);
            }
        }
        std::thread::sleep(if step.dir == Dir::Idle { READING_PAUSE } else { TURNING_PAUSE });
    }
    undo(&backend, &mut ours);
}

fn undo(backend: &MonadoBackend, ours: &mut M34) {
    if *ours != M34::IDENTITY && backend.transform_origins(&ours.inverse_rigid()).is_ok() {
        *ours = M34::IDENTITY;
    }
}

fn origin_turn(head: [f32; 3], theta: f32) -> M34 {
    M34::yaw_about(head, -theta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepper_smooth_and_snap() {
        let mut step = Stepper { dir: Dir::Idle };
        let mut profile = Profile::default();
        let near = |a: f32, degrees: f32| (a - degrees.to_radians()).abs() < 1e-5;
        assert!(near(step.tick(profile, Some((0.9, 0.0)), 0.1), 9.0));
        assert!(near(step.tick(profile, Some((-0.9, 0.0)), 0.1), -9.0));
        assert!(near(step.tick(profile, Some((0.0, 0.0)), 0.1), 0.0));
        profile.mode = Mode::Snap;
        assert!(near(step.tick(profile, Some((0.9, 0.0)), 0.1), 45.0));
        assert!(near(step.tick(profile, Some((0.5, 0.0)), 0.1), 0.0));
        assert!(near(step.tick(profile, None, 0.1), 0.0));
        assert!(near(step.tick(profile, Some((-0.9, 0.0)), 0.1), -45.0));
    }

    #[test]
    fn origin_turn_right_turns_the_player_right() {
        let head = [0.7, 1.6, -0.3];
        let turn = origin_turn(head, 0.3);
        let same = turn.apply(head);
        assert!((same[0] - head[0]).abs() < 1e-5 && (same[2] - head[2]).abs() < 1e-5);
        assert!(turn.apply([head[0], head[1], head[2] - 1.0])[0] > head[0]);
    }
}
