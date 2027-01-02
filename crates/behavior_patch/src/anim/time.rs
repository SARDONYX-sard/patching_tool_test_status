//! Sample a timeline once per frame. All bones share the same interval and weight.

/// Frames for each second.
const FRAME_RATE: f32 = 30.0;

/// The frame that an animation of this module shows after some seconds.
#[must_use]
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a few seconds; out of range: the nearest number"
)]
pub fn frame_at(time: f32) -> usize {
    (time * FRAME_RATE).round() as usize
}

/// When a frame is shown: the last one of `frames` at the end.
#[expect(clippy::as_conversions, clippy::cast_precision_loss, reason = "a few hundred frames")]
pub(super) fn time_of(frame: usize, frames: usize, duration: f32) -> f32 {
    if frames <= 1 {
        return 0.0;
    }
    duration * frame as f32 / frames.saturating_sub(1) as f32
}

/// Outside the timeline, hold the nearest endpoint. Return it exactly, without renormalizing its rotation.
pub(super) enum Sample<'a, T> {
    Hold(&'a T),
    Between(&'a T, &'a T, f32),
}

pub(super) fn sample<T>(keys: &[(f32, T)], time: f32) -> Option<Sample<'_, T>> {
    let ((start, from), rest) = keys.split_first()?;
    if time < *start {
        return Some(Sample::Hold(from));
    }
    let mut previous = (*start, from);
    for (end, to) in rest {
        if *end > time {
            let (start, from) = previous;
            let part = (time - start) / (end - start);
            return Some(Sample::Between(from, to, smooth(part)));
        }
        previous = (*end, to);
    }
    Some(Sample::Hold(previous.1))
}

/// Smoothstep. The derivative 6t(1−t) is zero at both ends, so a held pose starts and stops gently.
fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_endpoints_are_sampled() {
        assert_eq!(frame_at(3.0), 90);
        assert!((time_of(90, 91, 3.0) - 3.0).abs() < 1e-6);
        assert!(time_of(0, 1, 0.0).abs() < 1e-6);
    }

    #[test]
    fn weight_is_relative_to_the_current_interval() {
        let keys = [(0.0, 1), (2.0, 2), (4.0, 3)];
        assert!(matches!(sample(&keys, 2.5), Some(Sample::Between(2, 3, w)) if (w - 0.15625).abs() < 1e-6));
        assert!(matches!(sample(&keys, 4.0), Some(Sample::Hold(3))));
    }
}
