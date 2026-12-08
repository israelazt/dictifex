//! The level card of the record mode: the meter, its status and the input volume slider.

use dictifex_domain::meter::{meter_status, MeterStatus};
use dictifex_domain::model::Model;
use dictifex_domain::texts::record;
use fx_ui::arena::{Meter, Slider};
use fx_ui::draw::{Align, Rect};

use crate::focus::{order, state_of, FocusKey};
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
    p.text(
        label,
        Align::Start,
        record::LEVEL.get(p.lang),
        tokens::BODY,
        pal.text,
    );
    let rest = Rect::new(
        label.right() + p.rem(1.0),
        card.y,
        card.right() - pad - label.right() - p.rem(1.0),
        card.h,
    );
    let status = meter_status(model.meter.recent_max(model.now_ms));
    let kit = Meter {
        dbfs: model.meter.level_db(model.now_ms),
        status: match status {
            MeterStatus::Correct => record::LEVEL_OK.get(p.lang),
            MeterStatus::NearLimit => record::LEVEL_NEAR.get(p.lang),
            MeterStatus::TooLoud => record::LEVEL_HIGH.get(p.lang),
        },
        too_loud: status == MeterStatus::TooLoud,
    };
    let theme = p.theme();
    kit.draw(&mut p.frame, p.cx.measure, &theme, rest);
}

/// The second row of the level card: the input volume of the microphone.
fn level_slider(p: &mut Painter<'_>, model: &Model, row: Rect) {
    let pal = p.pal();
    let pad = p.rem(2.0);
    let area = Rect::new(row.x + pad, row.y, row.w - 2 * pad, row.h - p.rem(0.5));
    // Without a volume to read there is nothing to slide.
    let Some(level) = model.mic_level else {
        p.text(
            area,
            Align::Start,
            record::INPUT_LEVEL.get(p.lang),
            tokens::DATA,
            pal.text_secondary,
        );
        p.text(area, Align::End, "—", tokens::DATA, pal.text_secondary);
        return;
    };
    let percent = format!("{} %", (level * 100.0).round());
    let mut slider = Slider {
        label: record::INPUT_LEVEL.get(p.lang),
        value: level,
        value_text: &percent,
        widest: "100 %",
        target: Target::Nothing,
    };
    let theme = p.theme();
    let parts = slider.parts(p.cx.measure, &theme, area);
    slider.target = Target::Level { track: parts.track };
    let usable = model.recording.is_none();
    let state = state_of(p.cx, &FocusKey::Level, parts.reach, usable);
    slider.draw(&mut p.frame, p.cx.measure, &theme, area, state);
    if usable {
        p.focusable(FocusKey::Level, parts.reach, (order::TOP, 0), None);
    }
}
