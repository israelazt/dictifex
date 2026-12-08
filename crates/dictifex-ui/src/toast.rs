//! The short notice (V15): the kit's, over everything. It takes no clicks and no focus.

use dictifex_domain::model::Model;
use fx_ui::arena::Toast;
use fx_ui::draw::Rect;

use crate::frame::Painter;

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    let Some(toast) = &model.toast else { return };
    let window = Rect::new(0, 0, p.cx.size.0, p.cx.size.1);
    let theme = p.theme();
    Toast { text: &toast.text }.draw(&mut p.frame, p.cx.measure, &theme, window);
}
