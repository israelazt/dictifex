//! The waveform card: the time ruler, the bars, the noise sample and the head (V12, V13, V14).

use dictifex_domain::peaks::bar_count;
use dictifex_domain::texts::edit;
use dictifex_domain::timecode;
use fx_ui::draw::{Align, Rect, Rgba};

use crate::frame::{Painter, Target};
use crate::tokens;

/// What the card shows.
pub(crate) struct WaveSpec {
    /// The length of what the card covers, in samples.
    pub total: usize,
    pub rate: u32,
    /// The height of each bar, 0.0 to 1.0; fewer than the bars the card has leaves the rest empty.
    pub bars: Vec<f32>,
    /// The colour of what was played and of what is pending.
    pub played: Rgba,
    pub pending: Rgba,
    /// The head, as a fraction of the card.
    pub head: f32,
    /// The noise sample, as fractions of the card.
    pub noise: Option<(f32, f32)>,
    /// A click on the bars moves the head.
    pub seekable: bool,
}

/// The marks of the ruler: the first step with at most five of them (V13).
pub(crate) fn ruler_step(seconds: f64) -> u32 {
    const STEPS: [u32; 13] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200, 1800, 3600];
    STEPS
        .into_iter()
        .find(|&step| seconds / f64::from(step) <= 5.0)
        .unwrap_or(3600)
}

/// The area of the bars inside the card.
pub(crate) fn bars_area(p: &Painter<'_>, card: Rect) -> Rect {
    let (side, top, bottom) = (p.rem(1.0), p.rem(tokens::RULER_H), p.rem(1.0));
    Rect::new(
        card.x + side,
        card.y + top,
        card.w - 2 * side,
        card.h - top - bottom,
    )
}

/// How many bars the area has.
pub(crate) fn bars_in(p: &Painter<'_>, area: Rect) -> usize {
    let logical = (area.w as f32 / p.cx.scale).max(0.0) as u32;
    bar_count(logical).max(1)
}

pub(crate) fn draw(p: &mut Painter<'_>, card: Rect, spec: &WaveSpec) {
    let pal = p.pal();
    p.fill(card, pal.panel);
    let area = bars_area(p, card);
    ruler(p, card, area, spec);
    if let Some((from, to)) = spec.noise {
        noise_band(p, area, from, to);
    }
    bars(p, area, spec);
    let line = p.px(tokens::STROKE_FIELD);
    let x = area.x + (spec.head.clamp(0.0, 1.0) * area.w as f32) as i32;
    p.fill(
        Rect::new(
            (x - line / 2).min(area.right() - line),
            area.y,
            line,
            area.h,
        ),
        pal.text,
    );
    if spec.seekable {
        p.hit(
            area,
            Target::Seek {
                area,
                total: spec.total,
            },
        );
    }
}

fn ruler(p: &mut Painter<'_>, card: Rect, area: Rect, spec: &WaveSpec) {
    let pal = p.pal();
    let seconds = spec.total as f64 / f64::from(spec.rate.max(1));
    if seconds <= 0.0 {
        return;
    }
    let step = ruler_step(seconds);
    let (h, edge) = (p.rem(tokens::RULER_H), p.rem(0.5));
    let mut mark = 0_u32;
    while f64::from(mark) <= seconds {
        let label = timecode::short(u64::from(mark) * u64::from(spec.rate), spec.rate);
        let w = p.width(&label, tokens::DATA.tabular()) + 4;
        let center = area.x + (f64::from(mark) / seconds * f64::from(area.w)) as i32;
        let (x, align) = if mark == 0 {
            (card.x + edge, Align::Start)
        } else if center + w / 2 > card.right() - edge {
            (card.right() - edge - w, Align::End)
        } else {
            (center - w / 2, Align::Center)
        };
        p.text(
            Rect::new(x, card.y, w, h),
            align,
            &label,
            tokens::DATA.tabular(),
            pal.text_secondary,
        );
        mark += step;
    }
}

fn noise_band(p: &mut Painter<'_>, area: Rect, from: f32, to: f32) {
    let pal = p.pal();
    let x0 = area.x + (from * area.w as f32) as i32;
    let x1 = area.x + (to * area.w as f32) as i32;
    let band = Rect::new(x0, area.y, (x1 - x0).max(1), area.h);
    p.fill(band, pal.band);
    // At the top of the band: the bars of a silence are low and sit in the middle. Too short
    // an area has no room for it.
    if area.h < p.rem(5.0) {
        return;
    }
    let margin = p.rem(0.5);
    let label = Rect::new(band.x + margin, band.y + margin, p.rem(14.0), p.rem(1.5));
    p.text(
        label,
        Align::Start,
        edit::NOISE_SAMPLE.get(p.lang),
        tokens::DATA,
        pal.warning_text,
    );
}

fn bars(p: &mut Painter<'_>, area: Rect, spec: &WaveSpec) {
    let pal = p.pal();
    let n = bars_in(p, area);
    let gap = p.px(tokens::STROKE_FIELD);
    let bar_w = ((area.w - gap * (n as i32 - 1)) as f32 / n as f32).max(1.0);
    let middle = area.y + area.h / 2;
    for (i, peak) in spec.bars.iter().take(n).enumerate() {
        let x = area.x + (i as f32 * (bar_w + gap as f32)).round() as i32;
        let w = bar_w.round() as i32;
        let h = ((area.h as f32) * (0.02 + 0.94 * peak.clamp(0.0, 1.0)))
            .round()
            .max(2.0) as i32;
        let center = (i as f32 + 0.5) / n as f32;
        let color = match spec.noise {
            Some((from, to)) if center >= from && center < to => pal.warning_text,
            _ if center < spec.head => spec.played,
            _ => spec.pending,
        };
        p.fill(Rect::new(x, middle - h / 2, w, h), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ruler_step_keeps_five_marks_or_fewer() {
        assert_eq!(ruler_step(42.0), 10);
        assert_eq!(ruler_step(30.0), 10);
        assert_eq!(ruler_step(4.0), 1);
        assert_eq!(ruler_step(600.0), 120);
        assert_eq!(ruler_step(100_000.0), 3600);
    }
}
