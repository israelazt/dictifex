//! The main column: the title row, the waveform and, below it, the meter (record) or the two tool
//! cards (edit).

use dictifex_domain::action::Action;
use dictifex_domain::audio::SampleRange;
use dictifex_domain::choices::NoiseChoice;
use dictifex_domain::model::{Model, OpenView};
use dictifex_domain::modes::{Listen, Mode};
use dictifex_domain::texts::{app, edit, record};
use dictifex_domain::timecode;
use fx_ui::draw::{Align, Rect};

use crate::cards::{self, Group};
use crate::focus::{order, GROUP_LISTEN};
use crate::frame::{main_width, Painter, Target};
use crate::mics;
use crate::shape::is_half;
use crate::tokens;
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
    /// How far the column is scrolled up, and how far it could be (V7).
    pub shift: i32,
    pub overflow: i32,
}

/// The measures of the edit column: the height of a card, the height of the wave and how much
/// does not fit between the wave's top and `limit`.
fn edit_metrics(p: &Painter<'_>, wave_y: i32, limit: i32) -> (i32, i32, i32) {
    let gap = p.rem(1.0);
    // The cards keep their air while the wave still has room; a low window makes them compact.
    let room = limit - wave_y - 4 * gap - p.rem(tokens::WAVE_ROOMY_H);
    let card_h = if room >= 4 * p.rem(tokens::CARD_H) {
        p.rem(tokens::CARD_H) - p.rem(0.25)
    } else {
        p.rem(tokens::CARD_COMPACT_H)
    };
    let natural = limit - (4 * card_h + 4 * gap) - wave_y;
    let wave_h = natural.max(p.rem(tokens::WAVE_MIN_H));
    (card_h, wave_h, wave_h - natural)
}

pub(crate) fn layout(p: &Painter<'_>, model: &Model) -> Layout {
    let outer = p.rem(tokens::OUTER);
    let title_y = p.rem(tokens::HEADER_H) + outer;
    let control_y = title_y + outer;
    let wave_y = control_y + p.rem(tokens::CONTROL_H) + p.rem(1.0);
    let limit = foot_top(p) - p.rem(1.0);
    let scrolls = model.mode == Mode::Editar && model.open.is_some();
    let overflow = if scrolls {
        edit_metrics(p, wave_y, limit).2
    } else {
        0
    };
    let shift = p.cx.ui.scroll_px.clamp(0, overflow);
    Layout {
        x0: outer,
        x1: main_width(p, model) - outer,
        title_y: title_y - shift,
        control_y: control_y - shift,
        wave_y: wave_y - shift,
        limit,
        shift,
        overflow,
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
        Mode::Ajustes => crate::settings::draw(p, model, &l),
    }
}

fn titles(p: &mut Painter<'_>, l: &Layout, title: &str, subtitle: &str) {
    let pal = p.pal();
    let w = (l.x1 - l.x0) / 2;
    let title_area = Rect::new(l.x0, l.title_y, w, p.rem(3.0));
    // The clock of a recording keeps its width while it counts.
    p.text(
        title_area,
        Align::Start,
        title,
        tokens::ACTION.tabular(),
        pal.text,
    );
    let sub = Rect::new(l.x0, l.title_y + p.rem(3.25), w, p.rem(1.75));
    p.text(
        sub,
        Align::Start,
        subtitle,
        tokens::DATA,
        pal.text_secondary,
    );
}

// ---- record

/// The title, the microphone and the line under them, at the top of the record mode.
fn record_head(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let (title, subtitle) = match &model.recording {
        Some(rec) => (
            timecode::short(rec.elapsed_samples, RATE),
            record::recording_subtitle(p.lang, rec.number),
        ),
        None => ("0:00".to_string(), record::READY.get(p.lang).to_string()),
    };
    titles(p, l, &title, &subtitle);
    let subtitle_end = l.x0 + p.width(&subtitle, tokens::DATA);
    mic_select(p, model, l, subtitle_end);
}

fn draw_record(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    // The card has two rows: the meter and the input volume.
    let meter_h = p.rem(tokens::FOOT_H + tokens::LEVEL_ROW_H);
    if is_half(p.cx.size) {
        draw_record_half(p, model, l, meter_h);
        return;
    }
    record_head(p, model, l);
    let meter = Rect::new(l.x0, l.limit - meter_h, l.x1 - l.x0, meter_h);
    let card = Rect::new(
        l.x0,
        l.wave_y,
        l.x1 - l.x0,
        (meter.y - p.rem(1.0)) - l.wave_y,
    );
    wave::draw(p, card, &record_wave(p, model, card));
    crate::meter::draw(p, model, meter);
}

/// Half a screen: the waveform is only a strip that tells it is recording, and what there is
/// sits in the middle. The list of microphones is drawn last, over the rest.
fn draw_record_half(p: &mut Painter<'_>, model: &Model, l: &Layout, meter_h: i32) {
    let (strip_h, gap) = (p.rem(tokens::STRIP_H), p.rem(1.0));
    let total = l.wave_y - l.title_y + strip_h + gap + meter_h;
    let down = ((l.limit - l.title_y - total) / 2).max(0);
    let lowered = Layout {
        title_y: l.title_y + down,
        control_y: l.control_y + down,
        wave_y: l.wave_y + down,
        ..*l
    };
    let strip = Rect::new(l.x0, lowered.wave_y, l.x1 - l.x0, strip_h);
    recording_strip(p, model, strip);
    let meter = Rect::new(l.x0, strip.bottom() + gap, strip.w, meter_h);
    crate::meter::draw(p, model, meter);
    record_head(p, model, &lowered);
}

/// The strip of half a screen. While recording it has a red edge and says so.
fn recording_strip(p: &mut Painter<'_>, model: &Model, strip: Rect) {
    if model.recording.is_none() {
        wave::draw(p, strip, &record_wave(p, model, strip));
        return;
    }
    let pal = p.pal();
    p.fill(strip, pal.panel);
    let word = record::RECORDING.get(p.lang);
    let label_w = p.width(word, tokens::TITLE) + p.rem(1.0);
    let dot = p.rem(1.0);
    let left = strip.x + p.rem(1.25);
    p.fill(
        Rect::new(left, strip.y + (strip.h - dot) / 2, dot, dot),
        pal.rec_dot,
    );
    let label = Rect::new(left + dot + p.rem(0.75), strip.y, label_w, strip.h);
    p.text(label, Align::Start, word, tokens::TITLE, pal.text);
    let card = Rect::new(
        label.right(),
        strip.y,
        strip.right() - label.right(),
        strip.h,
    );
    wave::draw(p, card, &record_wave(p, model, card));
    let line = p.px(tokens::STROKE_MARK);
    for edge in [
        Rect::new(strip.x, strip.y, strip.w, line),
        Rect::new(strip.x, strip.bottom() - line, strip.w, line),
        Rect::new(strip.x, strip.y, line, strip.h),
        Rect::new(strip.right() - line, strip.y, line, strip.h),
    ] {
        p.fill(edge, pal.rec_dot);
    }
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
        played: p.pal().rec_dot,
        pending: p.pal().rec_dot,
        head: elapsed as f32 / total as f32,
        noise: None,
        seekable: false,
    }
}

fn mic_select_rect(p: &Painter<'_>, l: &Layout) -> Rect {
    let w = p.rem(tokens::MIC_MIN_W);
    Rect::new(l.x1 - w, l.control_y, w, p.rem(tokens::CONTROL_H))
}

fn mic_select(p: &mut Painter<'_>, model: &Model, l: &Layout, subtitle_end: i32) {
    let pal = p.pal();
    let area = mic_select_rect(p, l);
    let label_w = p.width(app::MICROPHONE.get(p.lang), tokens::DATA) + p.rem(1.0);
    let label = Rect::new(area.x - label_w - p.rem(1.0), area.y, label_w, area.h);
    // In a narrow window the label gives way to the subtitle.
    if label.x > subtitle_end + p.rem(1.0) {
        p.text(
            label,
            Align::End,
            app::MICROPHONE.get(p.lang),
            tokens::DATA,
            pal.text_secondary,
        );
    }
    mics::draw(p, model, area);
}

// ---- edit

fn draw_edit(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let Some(open) = &model.open else {
        titles(
            p,
            l,
            edit::NO_TAKE_TITLE.get(p.lang),
            edit::NO_TAKE_HINT.get(p.lang),
        );
        return;
    };
    titles(p, l, &open.name, &open.subtitle);
    listen_group(p, model, l);
    let gap = p.rem(1.0);
    let (card_h, _, _) = edit_metrics(p, l.wave_y + l.shift, l.limit);
    let bottom = l.limit + l.overflow - l.shift;
    let volume = Rect::new(l.x0, bottom - card_h, l.x1 - l.x0, card_h);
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
    p.scroll_max = l.overflow;
    if l.overflow > 0 {
        cover_edges(p, l);
    }
}

/// What scrolled out of the column hides behind the header and the footer, and cannot be
/// clicked there.
fn cover_edges(p: &mut Painter<'_>, l: &Layout) {
    let pal = p.pal();
    let (w, h) = p.cx.size;
    let top = Rect::new(0, 0, w, p.rem(tokens::HEADER_H));
    let bottom = Rect::new(0, l.limit, w, h - l.limit);
    p.fill(top, pal.background);
    p.fill(bottom, pal.background);
    p.hit(top, Target::DragWindow);
    p.hit(bottom, Target::Nothing);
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
        pal.accent_text
    } else {
        p.own().wave_off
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
        played: pal.text,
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
    let choices = [
        cards::Choice {
            label: edit::ORIGINAL.get(p.lang),
            selected: model.listen == Listen::Original,
            enabled: true,
            action: Action::SetListen(Listen::Original),
        },
        cards::Choice {
            label: edit::CLEAN.get(p.lang),
            selected: model.listen == Listen::Limpio,
            enabled: true,
            action: Action::SetListen(Listen::Limpio),
        },
    ];
    let look = Group {
        name: edit::LISTEN_TITLE.get(p.lang),
        dense: false,
        place: (order::TOP, GROUP_LISTEN),
    };
    let group = cards::option_group(p, (l.x1, l.control_y), &look, &choices);
    let label_w = p.width(edit::LISTEN_TITLE.get(p.lang), tokens::DATA) + p.rem(1.0);
    let label = Rect::new(group.x - label_w - p.rem(1.0), group.y, label_w, group.h);
    p.text(
        label,
        Align::End,
        edit::LISTEN_TITLE.get(p.lang),
        tokens::DATA,
        pal.text_secondary,
    );
}
