//! #6595: the one wording that every readout of an axis travel uses.
//! Provenance: our own reading of the stroke rule in `span` and `check`;
//! no outside source.
//!
//! A linear axis shows its stroke, the physical slide length that `span`
//! judges. The `-L..L` band that `check` judges is derived from it and
//! shown only as an explained detail, never as the travel itself.

use super::def::AxisLimits;

/// A number without a trailing `.0`.
fn num(x: f64) -> String {
    format!("{x}")
}

impl AxisLimits {
    /// The stroke that a readout shows for this axis, mm: the value that
    /// `check_span` judges, `None` when the file does not state one or the
    /// axis is a rotary.
    #[must_use]
    pub fn shown_stroke(&self) -> Option<f64> {
        if self.rotary { None } else { self.stroke }
    }

    /// The short readout: "stroke 147 mm" for a linear axis with a stroke.
    /// Otherwise the stated range is named as what it is: the turning range
    /// of a rotary, or the program band of a linear axis without a stroke.
    #[must_use]
    pub fn readout(&self) -> String {
        if let Some(s) = self.shown_stroke() {
            return format!("stroke {} mm", num(s));
        }
        match (self.travel, self.rotary) {
            (Some((lo, hi)), true) => format!("turning range {} .. {} deg", num(lo), num(hi)),
            (Some((lo, hi)), false) => format!("program band {} .. {} mm from the work origin", num(lo), num(hi)),
            (None, _) => "not stated".to_owned(),
        }
    }

    /// The explained detail: what the derived band means for a check.
    /// Empty when the axis has no stroke.
    #[must_use]
    pub fn readout_detail(&self) -> String {
        let Some(s) = self.shown_stroke() else { return String::new() };
        let s = num(s);
        format!("from the work origin: up to {s} mm either way; one program spans at most {s} mm")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ax(rotary: bool, travel: Option<(f64, f64)>, stroke: Option<f64>) -> AxisLimits {
        AxisLimits { name: "Z".into(), rotary, travel, stroke, ..Default::default() }
    }

    #[test]
    fn a_stroke_axis_reads_as_its_stroke_not_as_twice_it() {
        let z = ax(false, Some((-147.0, 147.0)), Some(147.0));
        assert_eq!(z.readout(), "stroke 147 mm");
        assert!(!z.readout().contains("-147"));
        assert!(z.readout_detail().contains("up to 147 mm either way"));
        assert!(z.readout_detail().contains("spans at most 147 mm"));
    }

    #[test]
    fn axes_without_a_stroke_name_their_range() {
        assert_eq!(ax(false, Some((-5.0, 9.0)), None).readout(), "program band -5 .. 9 mm from the work origin");
        assert_eq!(ax(true, Some((-90.0, 90.0)), None).readout(), "turning range -90 .. 90 deg");
        assert_eq!(ax(false, None, None).readout(), "not stated");
        assert_eq!(ax(false, None, None).readout_detail(), "");
    }

    #[test]
    fn a_rotary_never_shows_a_stroke() {
        assert_eq!(ax(true, None, Some(30.0)).shown_stroke(), None);
    }
}
