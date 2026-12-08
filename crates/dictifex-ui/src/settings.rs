//! The settings mode: the theme, the language and the log, each in a card like the tools of the
//! edit mode.

use dictifex_domain::action::Action;
use dictifex_domain::i18n::{LangMode, ThemeMode};
use dictifex_domain::model::Model;
use dictifex_domain::texts::settings as words;
use fx_ui::draw::{Align, Rect};

use crate::cards::{explanation, title_and_options, Choice};
use crate::focus::order;
use crate::frame::Painter;
use crate::stage::Layout;
use crate::tokens;

fn option(label: &'static str, selected: bool, action: Action) -> Choice {
    Choice {
        label,
        selected,
        enabled: true,
        action,
    }
}

fn themes(model: &Model) -> Vec<Choice> {
    ThemeMode::ALL
        .into_iter()
        .map(|mode| {
            let label = match mode {
                ThemeMode::Auto => words::AUTO,
                ThemeMode::Dark => words::DARK,
                ThemeMode::Light => words::LIGHT,
            };
            let chosen = model.theme == mode;
            option(label.get(model.lang), chosen, Action::SetTheme(mode))
        })
        .collect()
}

fn languages(model: &Model) -> Vec<Choice> {
    LangMode::ALL
        .into_iter()
        .map(|mode| {
            let label = match mode {
                LangMode::Auto => words::AUTO,
                LangMode::En => words::ENGLISH,
                LangMode::Es => words::SPANISH,
            };
            let chosen = model.language == mode;
            option(label.get(model.lang), chosen, Action::SetLanguage(mode))
        })
        .collect()
}

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model, l: &Layout) {
    let (pal, lang) = (p.pal(), p.lang);
    let title = Rect::new(l.x0, l.title_y, l.x1 - l.x0, p.rem(3.0));
    p.text(
        title,
        Align::Start,
        words::MODE.get(lang),
        tokens::ACTION,
        pal.text,
    );
    let theme = themes(model);
    let language = languages(model);
    let log = vec![option(words::LOG_OPEN.get(lang), false, Action::OpenLog)];
    let cards = [
        (words::THEME, words::THEME_EXPLAINED, order::NOISE, theme),
        (
            words::LANGUAGE,
            words::LANGUAGE_EXPLAINED,
            order::ECHO,
            language,
        ),
        (words::LOG, words::LOG_EXPLAINED, order::CHARACTER, log),
    ];
    let mut y = l.control_y + p.rem(2.0);
    let height = p.rem(tokens::CARD_COMPACT_H);
    for (name, explained, place, choices) in cards {
        let card = Rect::new(l.x0, y, l.x1 - l.x0, height);
        p.fill(card, pal.panel);
        title_and_options(p, card, name.get(lang), place, &choices);
        explanation(p, card, explained.get(lang), pal.text_secondary);
        y += height + p.rem(1.0);
    }
    let version = Rect::new(l.x0, y, l.x1 - l.x0, p.rem(1.75));
    p.text(
        version,
        Align::Start,
        concat!("Dictifex ", env!("CARGO_PKG_VERSION")),
        tokens::DATA,
        pal.text_secondary,
    );
}
