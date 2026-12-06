//! The main column: the title row, the waveform and, below it, the meter (record) or the two tool
//! cards (edit).

use dictifex_domain::action::Action;
use dictifex_domain::audio::SampleRange;
use dictifex_domain::choices::NoiseChoice;
use dictifex_domain::draw::{Align, Rect};
use dictifex_domain::meter::{meter_status, zone, MeterStatus, MeterZone};
use dictifex_domain::model::{Model, OpenView};
use dictifex_domain::modes::{Listen, Mode};
use dictifex_domain::texts::{app, edit, record};
use dictifex_domain::timecode;

use crate::cards::{self, Choice};
use crate::frame::{main_width, Painter, Target};
use crate::tokens::{self, ACENTO, BLANCO, GRABAR, MEDIDOR_MEDIO, ONDA_GRABANDO};
use crate::wave::{self, WaveSpec};

const RATE: u32 = 48_000;

/// The measures every part of the main column shares.
pub(crate) struct Layout {
    pub x0: i32,
    pub x1: i32,
    pub title_y: i32,
    pub control_y: i32,
    pub wave_y: i32,
    /// Where the cards end: one rem above the footer.
    pub limit: i32,
}

pub(crate) fn layout(p: &Painter<'_>, model: &Model) -> Layout {
    let outer = p.rem(tokens::OUTER);
    let title_y = p.rem(tokens::HEADER_H) + outer;
    let control_y = title_y + outer;
    Layout {
        x0: outer,
        x1: main_width(p, model) - outer,
        title_y,
        control_y,
        wave_y: control_y + p.rem(tokens::CONTROL_H) + p.rem(1.0),
        limit: foot_top(p) - p.rem(1.0),
    }
}

/// The top of the footer.
pub(crate) fn foot_top(p: &Painter<'_>) -> i32 {
    p.cx.size.1 - p.rem(tokens::OUTER) - p.rem(tokens::FOOT_H)
}

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    let l = layout(p, model);
    match model.mode {
        Mode::Grabar => draw_record(p, model, &l),
        Mode::Editar => draw_edit(p, model, &l),
    }
}

fn titles(p: &mut Painter<'_>, l: &Layout, title: &str, subtitle: &str) {
    let pal = p.pal();
    let w = (l.x1 - l.x0) / 2;
    let title_area = Rect::new(l.x0, l.title_y, w, p.rem(3.0));
    p.text(title_area, Align::Left, title, tokens::TITLE, pal.texto);
    let sub = Rect::new(l.x0, l.title_y + p.rem(3.25), w, p.rem(1.75));
    p.text(sub, Align::Left, subtitle, tokens::SMALL, pal.texto_sec);
}

// ---- record

fn draw_record(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let (title, subtitle) = match &model.recording {
        Some(rec) => (
            timecode::short(rec.elapsed_samples, RATE),
            record::recording_subtitle(rec.number),
        ),
        None => ("0:00".to_string(), record::READY.to_string()),
    };
    titles(p, l, &title, &subtitle);
    mic_select(p, model, l);
    // The card has two rows: the meter and the input volume.
    let meter_h = p.rem(tokens::FOOT_H + tokens::LEVEL_ROW_H);
    let meter = Rect::new(l.x0, l.limit - meter_h, l.x1 - l.x0, meter_h);
    let card = Rect::new(
        l.x0,
        l.wave_y,
        l.x1 - l.x0,
        (meter.y - p.rem(1.0)) - l.wave_y,
    );
    wave::draw(p, card, &record_wave(p, model, card));
    draw_meter(p, model, meter);
}

/// What the live waveform shows (V12): 30 s, growing by 10 s, with the head at the end of what is
/// recorded.
fn record_wave(p: &Painter<'_>, model: &Model, card: Rect) -> WaveSpec {
    let elapsed = model
        .recording
        .as_ref()
        .map_or(0, |r| r.elapsed_samples as usize);
    let step = 10 * RATE as usize;
    let total = (30 * RATE as usize).max(elapsed.div_ceil(step) * step);
    let n = wave::bars_in(p, wave::bars_area(p, card));
    let mut bars = Vec::new();
    if let Some(rec) = &model.recording {
        let filled = (n * elapsed).div_ceil(total).min(n);
        for i in 0..filled {
            let view = SampleRange {
                start: total * i / n,
                end: total * (i + 1) / n,
            };
            bars.push(rec.peaks.bars(view, 1)[0]);
        }
    }
    WaveSpec {
        total,
        rate: RATE,
        bars,
        played: ONDA_GRABANDO,
        pending: ONDA_GRABANDO,
        head: elapsed as f32 / total as f32,
        noise: None,
        seekable: false,
    }
}

fn mic_name(model: &Model) -> String {
    model
        .mic
        .as_ref()
        .and_then(|id| model.mics.iter().find(|m| &m.id == id))
        .map_or_else(|| app::NO_MIC.to_string(), |m| m.name.clone())
}

fn mic_select_rect(p: &Painter<'_>, l: &Layout) -> Rect {
    let w = p.rem(tokens::MIC_MIN_W);
    Rect::new(l.x1 - w, l.control_y, w, p.rem(tokens::CONTROL_H))
}

fn mic_select(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let pal = p.pal();
    let area = mic_select_rect(p, l);
    let label_w = p.width(app::MICROPHONE, tokens::SMALL) + p.rem(1.0);
    let label = Rect::new(area.x - label_w - p.rem(1.0), area.y, label_w, area.h);
    p.text(
        label,
        Align::Right,
        app::MICROPHONE,
        tokens::SMALL,
        pal.texto_sec,
    );
    p.fill(area, pal.panel);
    p.outline(area, pal.borde);
    let name = Rect::new(area.x + p.rem(1.0), area.y, area.w - p.rem(3.5), area.h);
    p.text(
        name,
        Align::Left,
        &mic_name(model),
        tokens::BODY_STRONG,
        pal.texto,
    );
    let arrow = Rect::new(area.right() - p.rem(3.0), area.y, p.rem(2.5), area.h);
    p.icon(arrow, crate::icons::CHEVRON_DOWN, tokens::ICON, pal.texto);
    if model.recording.is_none() {
        p.hit(area, Target::ToggleMicList);
    }
}

/// The list of microphones, over everything else.
pub(crate) fn draw_mic_list(p: &mut Painter<'_>, model: &Model) {
    if !p.cx.ui.mic_list_open || model.mode != Mode::Grabar || model.recording.is_some() {
        return;
    }
    let pal = p.pal();
    let l = layout(p, model);
    let select = mic_select_rect(p, &l);
    let row_h = p.rem(tokens::CONTROL_H);
    let count = model.mics.len().max(1) as i32;
    let list = Rect::new(select.x, select.bottom(), select.w, row_h * count);
    p.fill(list, pal.panel);
    p.outline(list, pal.borde);
    if model.mics.is_empty() {
        let row = Rect::new(list.x + p.rem(1.0), list.y, list.w - p.rem(2.0), row_h);
        p.text(row, Align::Left, app::NO_MIC, tokens::BODY, pal.texto_sec);
        return;
    }
    for (i, mic) in model.mics.iter().enumerate() {
        let row = Rect::new(list.x, list.y + i as i32 * row_h, list.w, row_h);
        let selected = model.mic.as_ref() == Some(&mic.id);
        if p.hovered(row) {
            p.fill(row.inset(p.px(tokens::STROKE_LINE)), pal.panel2);
        }
        let bar = p.px(tokens::STROKE_BAR);
        if selected {
            p.fill(
                Rect::new(row.x + p.px(2.0), row.y + p.px(2.0), bar, row.h - p.px(4.0)),
                pal.acento_texto,
            );
        }
        let style = if selected {
            tokens::BODY_STRONG
        } else {
            tokens::BODY
        };
        let text = Rect::new(row.x + p.rem(1.0), row.y, row.w - p.rem(2.0), row.h);
        p.text(text, Align::Left, &mic.name, style, pal.texto);
        p.act(row, Action::SelectMic(mic.id.clone()));
    }
}

fn draw_meter(p: &mut Painter<'_>, model: &Model, whole: Rect) {
    let pal = p.pal();
    p.fill(whole, pal.panel);
    let row_h = p.rem(tokens::LEVEL_ROW_H);
    let card = Rect::new(whole.x, whole.y, whole.w, whole.h - row_h);
    let slider = Rect::new(whole.x, card.bottom(), whole.w, row_h);
    level_slider(p, model, slider);
    let pad = p.rem(2.0);
    let label = Rect::new(card.x + pad, card.y, p.rem(4.0), card.h);
    p.text(label, Align::Left, record::LEVEL, tokens::BODY, pal.texto);
    let status_w = p.rem(tokens::METER_STATUS_W);
    let segs_x = card.x + pad + p.rem(4.0) + p.rem(1.0);
    let segs_right = card.right() - pad - status_w - pad;
    let (gap, seg_h) = (p.rem(0.5), p.rem(tokens::METER_SEG_H));
    let pitch = (segs_right - segs_x + gap) as f32 / 24.0;
    let lit = model.meter.lit(model.now_ms);
    for i in 0..24 {
        let color = if i < lit {
            match zone(i) {
                MeterZone::Mint => ACENTO,
                MeterZone::Orange => MEDIDOR_MEDIO,
                MeterZone::Red => GRABAR,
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
        MeterStatus::Correct => (record::LEVEL_OK, pal.texto_sec),
        MeterStatus::NearLimit => (record::LEVEL_NEAR, pal.texto_sec),
        MeterStatus::TooLoud => (record::LEVEL_HIGH, pal.alerta_texto),
    };
    let area = Rect::new(card.right() - pad - status_w, card.y, status_w, card.h);
    p.text(area, Align::Left, text, tokens::BODY, color);
    let _ = BLANCO;
}

/// The second row of the level card: the input volume of the microphone.
fn level_slider(p: &mut Painter<'_>, model: &Model, row: Rect) {
    let pal = p.pal();
    let pad = p.rem(2.0);
    let label_w = p.rem(12.0);
    let label = Rect::new(row.x + pad, row.y, label_w, row.h - p.rem(0.5));
    p.text(
        label,
        Align::Left,
        record::INPUT_LEVEL,
        tokens::SMALL,
        pal.texto_sec,
    );
    let status_w = p.rem(tokens::METER_STATUS_W);
    let x0 = row.x + pad + label_w;
    let x1 = row.right() - pad - status_w - pad;
    let line_h = p.px(tokens::STROKE_BAR);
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
        p.text(percent, Align::Left, "—", tokens::SMALL, pal.texto_sec);
        return;
    };
    let usable = model.recording.is_none();
    slider_knob(p, track, level, usable);
    let text = format!("{} %", (level * 100.0).round());
    p.text(percent, Align::Left, &text, tokens::SMALL, pal.texto);
    if usable {
        let reach = Rect::new(
            track.x - p.rem(0.5),
            row.y,
            track.w + p.rem(1.0),
            row.h - p.rem(0.5),
        );
        p.hit(reach, Target::Level { track });
    }
}

/// The filled part of the line and the knob of the slider.
fn slider_knob(p: &mut Painter<'_>, track: Rect, level: f32, usable: bool) {
    let pal = p.pal();
    let color = if usable {
        pal.acento_texto
    } else {
        pal.texto_sec
    };
    let filled = (track.w as f32 * level).round() as i32;
    p.fill(Rect::new(track.x, track.y, filled, track.h), color);
    let (w, h) = (p.rem(0.5), p.rem(1.5));
    let mid = track.y + track.h / 2;
    let knob = Rect::new(track.x + filled - w / 2, mid - h / 2, w, h);
    p.fill(knob, if usable { pal.texto } else { pal.texto_sec });
}

// ---- edit

fn draw_edit(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let Some(open) = &model.open else {
        titles(p, l, edit::NO_TAKE_TITLE, edit::NO_TAKE_HINT);
        return;
    };
    titles(p, l, &open.name, &open.subtitle);
    listen_group(p, model, l);
    let gap = p.rem(1.0);
    // The cards keep their air while the wave still has room; a low window makes them compact.
    let room = l.limit - l.wave_y - 4 * gap - p.rem(tokens::WAVE_ROOMY_H);
    let card_h = if room >= 4 * p.rem(tokens::CARD_H) {
        p.rem(tokens::CARD_H) - p.rem(0.25)
    } else {
        p.rem(tokens::CARD_COMPACT_H)
    };
    let volume = Rect::new(l.x0, l.limit - card_h, l.x1 - l.x0, card_h);
    let character = Rect::new(l.x0, volume.y - gap - card_h, volume.w, card_h);
    let echo = Rect::new(l.x0, character.y - gap - card_h, volume.w, card_h);
    let noise = Rect::new(l.x0, echo.y - gap - card_h, volume.w, card_h);
    let wave_h = (noise.y - gap - l.wave_y).max(p.rem(tokens::WAVE_MIN_H));
    let card = Rect::new(l.x0, l.wave_y, volume.w, wave_h);
    wave::draw(p, card, &edit_wave(p, model, open, card));
    cards::draw_noise(p, model, noise);
    cards::draw_echo(p, model, echo);
    cards::draw_character(p, model, character);
    cards::draw_volume(p, model, volume);
}

fn edit_wave(p: &Painter<'_>, model: &Model, open: &OpenView, card: Rect) -> WaveSpec {
    let pal = p.pal();
    let total = open.duration_samples as usize;
    let n = wave::bars_in(p, wave::bars_area(p, card));
    let peaks = match (&open.clean_peaks, model.listen) {
        (Some(clean), Listen::Limpio) => clean,
        _ => &open.peaks,
    };
    let fraction = |sample: usize| sample as f32 / total.max(1) as f32;
    let pending = if model.listen == Listen::Limpio && open.clean_peaks.is_some() {
        pal.acento_texto
    } else {
        pal.onda_apagada
    };
    WaveSpec {
        total,
        rate: open.rate,
        bars: peaks.bars(
            SampleRange {
                start: 0,
                end: total,
            },
            n,
        ),
        played: pal.texto,
        pending,
        head: fraction(model.position),
        noise: model
            .noise_range
            .filter(|_| model.noise != NoiseChoice::No || model.noise_available)
            .map(|r| (fraction(r.start), fraction(r.end))),
        seekable: true,
    }
}

fn listen_group(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let pal = p.pal();
    let btn_w = p.rem(tokens::LISTEN_BTN_W);
    let choices = vec![
        Choice {
            label: edit::ORIGINAL,
            selected: model.listen == Listen::Original,
            enabled: true,
            action: Action::SetListen(Listen::Original),
        },
        Choice {
            label: edit::CLEAN,
            selected: model.listen == Listen::Limpio,
            enabled: true,
            action: Action::SetListen(Listen::Limpio),
        },
    ];
    let group = cards::option_group(p, l.x1, l.control_y, Some(btn_w), choices);
    let label_w = p.width(edit::LISTEN_TITLE, tokens::SMALL) + p.rem(1.0);
    let label = Rect::new(group.x - label_w - p.rem(1.0), group.y, label_w, group.h);
    p.text(
        label,
        Align::Right,
        edit::LISTEN_TITLE,
        tokens::SMALL,
        pal.texto_sec,
    );
}
