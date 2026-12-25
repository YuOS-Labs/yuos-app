use std::time::{Duration, Instant};

use iced_core::Rectangle;

/// A simple linear interpolation calculation function.
/// p = `percent_complete` in decimal form
#[must_use]
pub fn lerp(start: f32, end: f32, p: f32) -> f32 {
    (1.0 - p) * start + p * end
}

/// A fast smooth interpolation calculation function.
/// p = `percent_complete` in decimal form
#[must_use]
pub fn slerp(start: f32, end: f32, p: f32) -> f32 {
    let t = smootherstep(p);
    (1.0 - t) * start + t * end
}

/// utility function which maps a value [0, 1] -> [0, 1] using the smootherstep function
pub fn smootherstep(t: f32) -> f32 {
    (6.0 * t.powi(5) - 15.0 * t.powi(4) + 10.0 * t.powi(3)).clamp(0.0, 1.0)
}

/// Whether the user asked for less motion. Settings writes this file for the compositor's animations.
#[must_use]
pub fn reduced() -> bool {
    std::env::var_os("HOME").is_some_and(|home| {
        std::fs::read_to_string(
            std::path::Path::new(&home).join(".config/hypr/yuos-reduce-motion.lua"),
        )
        .is_ok_and(|text| text.contains("enabled = false"))
    })
}

/// Where something is that arrives fast, `t` from 0 to 1.
#[must_use]
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// The highlight of the chosen item, on its way there from the one before. The edge in front
/// leaves first, so that it stretches like a rubber band.
#[derive(Clone, Copy, Debug)]
pub struct Slide<K> {
    pub key: K,
    pub from: Rectangle,
    pub to: Rectangle,
    started: Option<Instant>,
}

impl<K: Copy + PartialEq> Slide<K> {
    const DURATION: Duration = Duration::from_millis(320);

    /// Sends `slide` to the chosen item and tells whether it is on its way. It travels when
    /// another item is chosen; an item that only moves has its highlight at once.
    pub fn follow(slide: &mut Option<Self>, chosen: Option<(K, Rectangle)>, now: Instant) -> bool {
        let Some((key, to)) = chosen else {
            *slide = None;
            return false;
        };
        match &mut *slide {
            Some(slide) if slide.key == key => slide.to = to,
            Some(slide) if !reduced() => {
                *slide = Self {
                    key,
                    from: slide.bounds(now),
                    to,
                    started: Some(now),
                };
            }
            none => {
                *none = Some(Self {
                    key,
                    from: to,
                    to,
                    started: None,
                });
            }
        }
        slide.is_some_and(|slide| slide.progress(now) < 1.0)
    }

    fn time(&self, now: Instant) -> f32 {
        self.started.map_or(1.0, |started| {
            let elapsed = now.saturating_duration_since(started).as_secs_f32();
            (elapsed / Self::DURATION.as_secs_f32()).min(1.0)
        })
    }

    /// How far the edge behind is, from 0 to 1.
    #[must_use]
    pub fn progress(&self, now: Instant) -> f32 {
        ease_out((self.time(now) - 0.12) / 0.88)
    }

    #[must_use]
    pub fn bounds(&self, now: Instant) -> Rectangle {
        let ahead = ease_out(self.time(now) / 0.72);
        let behind = self.progress(now);
        let (from, to) = (self.from, self.to);
        let along = |start: (f32, f32), end: (f32, f32)| {
            let (first, second) = if start.1 + end.1 >= start.0 + end.0 {
                (behind, ahead)
            } else {
                (ahead, behind)
            };
            let start = lerp(start.0, start.1, first);
            (start, lerp(end.0, end.1, second) - start)
        };
        let (x, width) = along((from.x, to.x), (from.x + from.width, to.x + to.width));
        let (y, height) = along((from.y, to.y), (from.y + from.height, to.y + to.height));
        Rectangle {
            x,
            y,
            width,
            height,
        }
    }
}

/// A value on its way to a goal, fast at first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    value: Option<f32>,
    last: Option<Instant>,
}

impl Glide {
    /// Moves towards `goal`, faster with a higher `rate`, and tells whether it is still on its way.
    /// The first goal is reached at once.
    pub fn follow(&mut self, goal: f32, rate: f32, now: Instant) -> bool {
        let elapsed = self.last.map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.05)
        });
        let value = self.value.unwrap_or(goal);
        let next = goal + (value - goal) * (-rate * elapsed).exp();
        let moving = (next - goal).abs() > 0.002 && !reduced();
        self.value = Some(if moving { next } else { goal });
        self.last = moving.then_some(now);
        moving
    }

    #[must_use]
    pub fn or(&self, goal: f32) -> f32 {
        self.value.unwrap_or(goal)
    }

    /// Starts from `value` instead of the first goal.
    #[must_use]
    pub fn from(value: f32) -> Self {
        Self {
            value: Some(value),
            last: None,
        }
    }
}

#[derive(Default, Debug)]
pub struct State {
    pub last_change: Option<Instant>,
}

impl State {
    pub fn changed(&mut self, dur: Duration) {
        let t = self.t(dur, false);
        let diff = dur.mul_f32(t.abs());
        let now = Instant::now();
        self.last_change = Some(now.checked_sub(diff).unwrap_or(now));
    }

    pub fn anim_done(&mut self, dur: Duration) {
        if self
            .last_change
            .is_some_and(|t| Instant::now().duration_since(t) > dur)
        {
            self.last_change = None;
        }
    }

    pub fn t(&self, dur: Duration, forward: bool) -> f32 {
        let res = self.last_change.map_or(1., |t| {
            Instant::now().duration_since(t).as_millis() as f32 / dur.as_millis() as f32
        });
        if forward { res } else { 1. - res }
    }
}
