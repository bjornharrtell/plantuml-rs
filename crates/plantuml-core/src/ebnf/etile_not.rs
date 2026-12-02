//! An excluded part of a rule, written `NOT` before it (`ETileNot`).

use super::etile::ETile;
use crate::klimt::drawing::ugraphic::{UGraphic, UText, UTranslate};
use crate::klimt::font::config::FontConfiguration;
use crate::klimt::font::StringBounder;

const MARGIN_X1: f64 = 3.0;
const MARGIN_X2: f64 = 8.0;
const LABEL: &str = "NOT";

pub struct ETileNot {
    orig: Box<dyn ETile>,
    fc: FontConfiguration,
}

impl ETileNot {
    pub fn new(orig: Box<dyn ETile>, fc: FontConfiguration) -> Self {
        Self { orig, fc }
    }

    fn label_width(&self, sb: &dyn StringBounder) -> f64 {
        sb.calculate_dimension(&self.fc.font(), LABEL).width
    }
}

impl ETile for ETileNot {
    fn get_width(&self, sb: &dyn StringBounder) -> f64 {
        self.orig.get_width(sb) + self.label_width(sb) + MARGIN_X2
    }

    fn get_h1(&self, sb: &dyn StringBounder) -> f64 {
        self.orig.get_h1(sb)
    }

    fn get_h2(&self, sb: &dyn StringBounder) -> f64 {
        self.orig.get_h2(sb)
    }

    fn draw_u(&self, ug: &UGraphic) {
        let sb = ug.string_bounder();
        let y = self.get_h1(sb) + sb.descent(&self.fc.font(), LABEL) + 1.0;
        ug.apply_translate(UTranslate::new(MARGIN_X1, y))
            .draw(UText::new(LABEL, self.fc.clone()));
        self.orig
            .draw_u(&ug.apply_translate(UTranslate::dx(self.label_width(sb) + MARGIN_X2)));
    }
}
