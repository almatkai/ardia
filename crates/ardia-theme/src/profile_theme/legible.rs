use super::{RgbaColor, shown_contrast, sidebar_ink_opacity};

pub const TEXT_CONTRAST: f32 = super::SIDEBAR_TEXT_CONTRAST;
pub const GLYPH_CONTRAST: f32 = super::MIN_INK_CONTRAST;

const MOST_INK_CHROMA: f64 = 0.08;
const LIGHT_INK_LUMINANCE: f32 = 0.18;
const SHADES: u8 = 10;

fn light(ink: RgbaColor) -> bool {
    ink.opaque().luminance() > LIGHT_INK_LUMINANCE
}

fn worst(ink: RgbaColor, grounds: &[RgbaColor]) -> f32 {
    grounds
        .iter()
        .map(|ground| shown_contrast(ink, *ground))
        .fold(f32::INFINITY, f32::min)
}

fn floor(ink: RgbaColor, target: f32) -> f32 {
    let best_ground = if light(ink) {
        RgbaColor::BLACK
    } else {
        RgbaColor::WHITE
    };
    target.min(shown_contrast(ink, best_ground))
}

fn coloured(ink: RgbaColor) -> bool {
    super::ink_chroma(ink) > MOST_INK_CHROMA
}

fn shades(ink: RgbaColor) -> impl Iterator<Item = RgbaColor> {
    (1..=SHADES).flat_map(move |step| {
        [RgbaColor::WHITE, RgbaColor::BLACK]
            .map(|pole| ink.mix_oklab(pole.with_alpha(ink.a), f32::from(step) / f32::from(SHADES)))
    })
}

fn candidates(ink: RgbaColor, grounds: &[RgbaColor], floor: f32) -> [RgbaColor; 2] {
    let other = if light(ink) {
        RgbaColor::black(ink.a)
    } else {
        RgbaColor::white(ink.a)
    };
    [ink, other].map(|ink| sidebar_ink_opacity(ink, grounds, floor))
}

pub fn legible_ink(ink: RgbaColor, grounds: &[RgbaColor], target: f32) -> Option<RgbaColor> {
    if ink.a <= 0.0 || grounds.is_empty() {
        return Some(ink);
    }
    let coloured = coloured(ink);
    let target = if coloured {
        target.min(GLYPH_CONTRAST)
    } else {
        target
    };
    let floor = floor(ink, target);
    if worst(ink, grounds) >= floor {
        return Some(ink);
    }
    if coloured {
        return shades(ink).find(|ink| worst(*ink, grounds) >= floor);
    }
    candidates(ink, grounds, floor)
        .into_iter()
        .find(|ink| worst(*ink, grounds) >= floor)
}

pub fn legible_mark(ink: RgbaColor, grounds: &[RgbaColor]) -> Option<RgbaColor> {
    let toned = if coloured(ink) {
        ink
    } else {
        legible_ink(ink.opaque(), grounds, TEXT_CONTRAST).map_or(ink, |text| text.with_alpha(ink.a))
    };
    legible_ink(toned, grounds, GLYPH_CONTRAST)
}

pub fn clearest_ink(ink: RgbaColor, grounds: &[RgbaColor], target: f32) -> RgbaColor {
    if let Some(ink) = legible_ink(ink, grounds, target) {
        return ink;
    }
    let [own, other] = candidates(ink, grounds, floor(ink, target));
    if worst(other, grounds) > worst(own, grounds) {
        other
    } else {
        own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK_GREEN: RgbaColor = RgbaColor::hex(0x123026);
    const MID_GREEN: RgbaColor = RgbaColor::hex(0x2E694E);
    const PALE: RgbaColor = RgbaColor::hex(0xCFE8DC);

    #[test]
    fn an_ink_that_reads_is_left_alone() {
        for (ink, ground) in [
            (RgbaColor::WHITE, DARK_GREEN),
            (RgbaColor::BLACK, PALE),
            (RgbaColor::white(0.25), RgbaColor::BLACK),
        ] {
            assert_eq!(legible_ink(ink, &[ground], TEXT_CONTRAST), Some(ink));
        }
    }

    #[test]
    fn an_ink_lost_in_its_ground_flips_and_reads() {
        for (ink, grounds) in [
            (RgbaColor::BLACK, vec![DARK_GREEN]),
            (RgbaColor::black(0.6), vec![DARK_GREEN, MID_GREEN]),
            (RgbaColor::WHITE, vec![PALE]),
        ] {
            let shown = legible_ink(ink, &grounds, TEXT_CONTRAST).expect("one tone reads");
            assert_ne!(light(shown), light(ink));
            assert!(worst(shown, &grounds) >= floor(ink, TEXT_CONTRAST));
        }
    }

    #[test]
    fn a_dimmed_glyph_stays_dimmer_than_a_full_one() {
        let dimmed = legible_ink(RgbaColor::black(0.25), &[DARK_GREEN], GLYPH_CONTRAST)
            .expect("one tone reads");
        assert!(light(dimmed) && dimmed.a < 0.6, "{dimmed:?}");
    }

    #[test]
    fn no_single_ink_covers_both_a_pale_and_a_dark_ground() {
        let grounds = [PALE, RgbaColor::hex(0x180404)];
        assert_eq!(legible_ink(RgbaColor::BLACK, &grounds, TEXT_CONTRAST), None);
        for ground in grounds {
            let shown = clearest_ink(RgbaColor::BLACK, &[ground], TEXT_CONTRAST);
            assert!(worst(shown, &[ground]) >= TEXT_CONTRAST);
        }
    }

    #[test]
    fn a_coloured_ink_keeps_its_hue_and_changes_only_where_it_is_lost() {
        let red = RgbaColor::hex(0x8A1010);
        assert_eq!(legible_ink(red, &[PALE], TEXT_CONTRAST), Some(red));
        let shown = legible_ink(red, &[DARK_GREEN], TEXT_CONTRAST).expect("a lighter red reads");
        assert!(worst(shown, &[DARK_GREEN]) >= GLYPH_CONTRAST);
        assert!(shown.r > shown.g && shown.r > shown.b, "{shown:?}");
    }

    #[test]
    fn a_mark_takes_the_tone_of_the_text_beside_it() {
        let ground = [RgbaColor::hex(0x529E73)];
        let white = RgbaColor::WHITE;
        assert_eq!(legible_ink(white, &ground, GLYPH_CONTRAST), Some(white));
        let text = legible_ink(white, &ground, TEXT_CONTRAST).expect("one tone reads");
        let mark = legible_mark(white, &ground).expect("one tone reads");
        assert!(!light(text) && !light(mark), "{text:?} {mark:?}");
    }
}
