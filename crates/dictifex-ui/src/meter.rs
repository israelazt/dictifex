//! The level card of the record mode: the meter, its status and the input volume slider.

use dictifex_domain::meter::{meter_status, zone, MeterStatus, MeterZone};
use dictifex_domain::model::Model;
use dictifex_domain::texts::record;
use fx_ui::draw::{Align, Rect};

use crate::focus::{order, FocusKey};
use crate::frame::{Painter, Target};
use crate::tokens::{self};

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model, whole: Rect) {
    let pal = p.pal();
    p.fill(whole, pal.panel);
    let row_h = p.rem(tokens::LEVEL_ROW_H);
    let card = Rect::new(whole.x, whole.y, whole.w, whole.h - row_h);
    let slider = Rect::new(whole.x, card.bottom(), whole.w, row_h);
    level_slider(p, model, slider);
    let pad = p.rem(2.0);
    let label = Rect::new(card.x + pad, card.y, p.rem(4.0), card.h);
    p.text(label, Align::Start, record::LEVEL, tokens::BODY, pal.text);
    let status_w = p.rem(tokens::METER_STATUS_W);
    let segs_x = card.x + pad + p.rem(4.0) + p.rem(1.0);
    let segs_right = card.right() - pad - status_w - pad;
    let (gap, seg_h) = (p.rem(0.5), p.rem(tokens::METER_SEG_H));
    let pitch = (segs_right - segs_x + gap) as f32 / 24.0;
    let lit = model.meter.lit(model.now_ms);
    for i in 0..24 {
        let color = if i < lit {
            match zone(i) {
                MeterZone::Mint => pal.accent,
                MeterZone::Orange => pal.fault,
                MeterZone::Red => pal.rec,
            }
        } else {
            pal.panel2
        };
        let x = segs_x + (i as f32 * pitch).round() as i32;
        let w = (pitch - gap as f32).round() as i32;
        p.fill(Rect::new(x, card.y + (card.h - seg_h) / 2, w, seg_h), color);
    }
    let status = meter_status(model.meter.recent_max(model.now_ms));
    let (text, color) = match status {
        MeterStatus::Correct => (record::LEVEL_OK, pal.text_secondary),
        MeterStatus::NearLimit => (record::LEVEL_NEAR, pal.text_secondary),
        MeterStatus::TooLoud => (record::LEVEL_HIGH, pal.warning_text),
    };
    let area = Rect::new(card.right() - pad - status_w, card.y, status_w, card.h);
    p.text(area, Align::Start, text, tokens::BODY, color);
    let _ = tokens::WHITE;
}

/// The second row of the level card: the input volume of the microphone.
fn level_slider(p: &mut Painter<'_>, model: &Model, row: Rect) {
    let pal = p.pal();
    let pad = p.rem(2.0);
    let label_w = p.rem(12.0);
    let label = Rect::new(row.x + pad, row.y, label_w, row.h - p.rem(0.5));
    p.text(
        label,
        Align::Start,
        record::INPUT_LEVEL,
        tokens::DATA,
        pal.text_secondary,
    );
    let status_w = p.rem(tokens::METER_STATUS_W);
    let x0 = row.x + pad + label_w;
    let x1 = row.right() - pad - status_w - pad;
    let line_h = p.px(tokens::STROKE_MARK);
    let mid = row.y + (row.h - p.rem(0.5)) / 2;
    let track = Rect::new(x0, mid - line_h / 2, (x1 - x0).max(1), line_h);
    p.fill(track, pal.panel2);
    let percent = Rect::new(
        row.right() - pad - status_w,
        row.y,
        status_w,
        row.h - p.rem(0.5),
    );
    let Some(level) = model.mic_level else {
        p.text(percent, Align::Start, "—", tokens::DATA, pal.text_secondary);
        return;
    };
    let usable = model.recording.is_none();
    slider_knob(p, track, level, usable);
    let text = format!("{} %", (level * 100.0).round());
    p.text(
        percent,
        Align::Start,
        &text,
        tokens::DATA.tabular(),
        pal.text,
    );
    if usable {
        let reach = Rect::new(
            track.x - p.rem(0.5),
            row.y,
            track.w + p.rem(1.0),
            row.h - p.rem(0.5),
        );
        p.hit(reach, Target::Level { track });
        p.focusable(FocusKey::Level, reach, (order::TOP, 0), pal.text);
    }
}

/// The filled part of the line and the knob of the slider.
fn slider_knob(p: &mut Painter<'_>, track: Rect, level: f32, usable: bool) {
    let pal = p.pal();
    let color = if usable {
        pal.accent_text
    } else {
        pal.text_secondary
    };
    let filled = (track.w as f32 * level).round() as i32;
    p.fill(Rect::new(track.x, track.y, filled, track.h), color);
    let (w, h) = (p.rem(0.5), p.rem(1.5));
    let mid = track.y + track.h / 2;
    let knob = Rect::new(track.x + filled - w / 2, mid - h / 2, w, h);
    p.fill(knob, if usable { pal.text } else { pal.text_secondary });
}
