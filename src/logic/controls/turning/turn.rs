// SPDX-License-Identifier: GPL-3.0-or-later

pub const START: f32 = 0.6;
pub const STOP: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Idle,
    Left,
    Right,
}

impl Dir {
    pub fn sign(self) -> f32 {
        match self {
            Dir::Idle => 0.0,
            Dir::Left => -1.0,
            Dir::Right => 1.0,
        }
    }
}

pub fn next(dir: Dir, x: f32, y: f32) -> Dir {
    let sideways = x.abs() > y.abs();
    let start = |x: f32| {
        if x >= START && sideways {
            Dir::Right
        } else if x <= -START && sideways {
            Dir::Left
        } else {
            Dir::Idle
        }
    };
    match dir {
        Dir::Idle => start(x),
        Dir::Right if x < STOP => start(x),
        Dir::Left if x > -STOP => start(x),
        held => held,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_only_past_the_start_threshold() {
        assert_eq!(next(Dir::Idle, 0.55, 0.0), Dir::Idle);
        assert_eq!(next(Dir::Idle, 0.65, 0.0), Dir::Right);
        assert_eq!(next(Dir::Idle, -0.65, 0.0), Dir::Left);
    }

    #[test]
    fn keeps_turning_between_the_thresholds() {
        assert_eq!(next(Dir::Right, 0.45, 0.0), Dir::Right);
        assert_eq!(next(Dir::Left, -0.45, 0.0), Dir::Left);
    }

    #[test]
    fn stops_below_the_stop_threshold() {
        assert_eq!(next(Dir::Right, 0.35, 0.0), Dir::Idle);
        assert_eq!(next(Dir::Left, -0.35, 0.0), Dir::Idle);
    }

    #[test]
    fn flipping_the_stick_switches_direction() {
        assert_eq!(next(Dir::Right, -0.8, 0.0), Dir::Left);
        assert_eq!(next(Dir::Left, 0.8, 0.0), Dir::Right);
    }

    #[test]
    fn mostly_forward_push_does_not_start_a_turn() {
        assert_eq!(next(Dir::Idle, 0.65, 0.9), Dir::Idle);
    }
}
