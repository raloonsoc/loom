use std::iter;

use crate::ChannelCount;

const SILENCE: f32 = 0.0;

pub(crate) fn remix(input: &[f32], from: ChannelCount, to: ChannelCount, output: &mut Vec<f32>) {
    let source = usize::from(from);
    let target = usize::from(to);
    for frame in input.chunks_exact(source) {
        match (source, target) {
            (source, target) if source == target => output.extend_from_slice(frame),
            (_, 1) => output.push(average(frame)),
            (1, _) => output.extend(iter::repeat_n(average(frame), target)),
            (source, target) if source > target => output.extend(frame.iter().take(target)),
            _ => {
                output.extend_from_slice(frame);
                output.extend(iter::repeat_n(SILENCE, target - source));
            }
        }
    }
}

fn average(frame: &[f32]) -> f32 {
    let count = f32::from(u16::try_from(frame.len()).unwrap_or(u16::MAX));
    frame.iter().sum::<f32>() / count
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use super::remix;
    use crate::ChannelCount;

    const MONO: ChannelCount = ChannelCount(NonZeroU16::new(1).unwrap());
    const STEREO: ChannelCount = ChannelCount(NonZeroU16::new(2).unwrap());
    const QUAD: ChannelCount = ChannelCount(NonZeroU16::new(4).unwrap());

    fn remixed(input: &[f32], from: ChannelCount, to: ChannelCount) -> Vec<f32> {
        let mut output = Vec::new();
        remix(input, from, to, &mut output);
        output
    }

    #[test]
    fn duplicates_mono_into_both_stereo_channels() {
        assert_eq!(
            remixed(&[0.25, -0.5], MONO, STEREO),
            [0.25, 0.25, -0.5, -0.5]
        );
    }

    #[test]
    fn copies_frames_when_the_layouts_match() {
        assert_eq!(
            remixed(&[0.1, 0.2, 0.3, 0.4], STEREO, STEREO),
            [0.1, 0.2, 0.3, 0.4]
        );
    }

    #[test]
    fn averages_every_channel_into_a_mono_output() {
        assert_eq!(remixed(&[0.5, -0.25, 1.0, 0.0], STEREO, MONO), [0.125, 0.5]);
    }

    #[test]
    fn keeps_the_leading_channels_when_the_output_has_fewer() {
        assert_eq!(
            remixed(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8], QUAD, STEREO),
            [0.1, 0.2, 0.5, 0.6]
        );
    }

    #[test]
    fn silences_the_extra_channels_when_the_output_has_more() {
        assert_eq!(remixed(&[0.1, 0.2], STEREO, QUAD), [0.1, 0.2, 0.0, 0.0]);
    }
}
