pub mod audit;
pub mod backups;
pub mod logins;
pub mod safe;
pub mod settings;
pub mod wallets;

use iced::widget::container;
use iced::{Color, Element, Padding};

use crate::i18n::txt;
use crate::theme::pill_style;
use crate::Message;

pub fn badge<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    container(txt(label.into()).size(11).color(color))
        .padding(Padding::from([3, 8]))
        .style(pill_style(color))
        .into()
}
