use rune::Easing;

const QUINT_SEGMENTS: u16 = 512;
const QUINT_STOPS: usize = QUINT_SEGMENTS as usize + 1;
const QUINT_TABLE: [[f32; 2]; QUINT_STOPS] = quint_table();

pub(crate) const EASE_IN_QUAD: Easing = Easing::cubic(1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0 / 3.0);
pub(crate) const EASE_OUT_QUAD: Easing = Easing::cubic(1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0);
pub(crate) const EASE_OUT_QUINT: Easing = Easing::Piecewise(&QUINT_TABLE);

const fn quint_table() -> [[f32; 2]; QUINT_STOPS] {
    let mut stops = [[0.0; 2]; QUINT_STOPS];
    let mut index = 0u16;
    while index <= QUINT_SEGMENTS {
        let t = index as f32 / QUINT_SEGMENTS as f32;
        let remaining = 1.0 - t;
        let squared = remaining * remaining;
        stops[index as usize] = [t, 1.0 - squared * squared * remaining];
        index += 1;
    }
    stops
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLES: u16 = 16_384;
    const MAX_ERROR: f32 = 0.000_01;

    #[test]
    fn quintic_easing_matches_gpui_between_table_entries() {
        let max_error = (0..=SAMPLES)
            .map(|index| {
                let t = f32::from(index) / f32::from(SAMPLES);
                (EASE_OUT_QUINT.eval(t) - (1.0 - (1.0 - t).powi(5))).abs()
            })
            .fold(0.0, f32::max);
        assert!(max_error < MAX_ERROR, "{max_error}");
    }
}
