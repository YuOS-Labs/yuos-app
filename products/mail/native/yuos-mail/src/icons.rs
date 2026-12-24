// SPDX-License-Identifier: GPL-3.0-only

//! Lucide-style line icons and mail provider tiles.

use cosmic::widget::icon;

macro_rules! line_icon {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}

pub const APP: &[u8] = include_bytes!("../data/com.yuos.Mail.svg");
pub const WINDOW_MINIMIZE: &[u8] = include_bytes!("../res/icons/window-minimize-symbolic.svg");
pub const WINDOW_MAXIMIZE: &[u8] = include_bytes!("../res/icons/window-maximize-symbolic.svg");
pub const WINDOW_RESTORE: &[u8] = include_bytes!("../res/icons/window-restore-symbolic.svg");
pub const WINDOW_CLOSE: &[u8] = include_bytes!("../res/icons/window-close-symbolic.svg");

pub const GOOGLE: &[u8] = include_bytes!("../res/brands/google.svg");
pub const OUTLOOK: &[u8] = include_bytes!("../res/brands/outlook.svg");
pub const ICLOUD: &[u8] = include_bytes!("../res/brands/icloud.svg");
pub const QQ: &[u8] = include_bytes!("../res/brands/qq.svg");
pub const NETEASE: &[u8] = include_bytes!("../res/brands/netease.svg");
pub const IMAP: &[u8] = include_bytes!("../res/brands/imap.svg");

pub const INBOX: &[u8] = line_icon!(
    r#"<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#
);
pub const DRAFTS: &[u8] = line_icon!(
    r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#
);
pub const SENT: &[u8] = line_icon!(r#"<path d="m22 2-7 20-4-9-9-4Z"/><path d="M22 2 11 13"/>"#);
pub const ARCHIVE: &[u8] = line_icon!(
    r#"<rect width="20" height="5" x="2" y="3" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/>"#
);
pub const TRASH: &[u8] = line_icon!(
    r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#
);
pub const JUNK: &[u8] = line_icon!(
    r#"<path d="M12 16h.01"/><path d="M12 8v4"/><path d="M15.31 2a2 2 0 0 1 1.42.59l4.68 4.68A2 2 0 0 1 22 8.69v6.62a2 2 0 0 1-.59 1.42l-4.68 4.68a2 2 0 0 1-1.42.59H8.69a2 2 0 0 1-1.42-.59l-4.68-4.68A2 2 0 0 1 2 15.31V8.69a2 2 0 0 1 .59-1.42l4.68-4.68A2 2 0 0 1 8.69 2z"/>"#
);
pub const FOLDER: &[u8] = line_icon!(
    r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
);
pub const COMPOSE: &[u8] = line_icon!(
    r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.38 2.63a2.12 2.12 0 0 1 3 3l-9.02 9.01a2 2 0 0 1-.85.5l-2.87.84a.5.5 0 0 1-.62-.62l.84-2.87a2 2 0 0 1 .5-.85z"/>"#
);
pub const SEARCH: &[u8] =
    line_icon!(r#"<circle cx="11" cy="11" r="7.5"/><path d="m21 21-4.6-4.6"/>"#);
pub const REFRESH: &[u8] = line_icon!(
    r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>"#
);
pub const REPLY: &[u8] =
    line_icon!(r#"<path d="m9 17-5-5 5-5"/><path d="M20 18v-2a4 4 0 0 0-4-4H4"/>"#);
pub const REPLY_ALL: &[u8] = line_icon!(
    r#"<path d="m12 17-5-5 5-5"/><path d="M22 18v-2a4 4 0 0 0-4-4H7"/><path d="m7 17-5-5 5-5"/>"#
);
pub const FORWARD: &[u8] =
    line_icon!(r#"<path d="m15 17 5-5-5-5"/><path d="M4 18v-2a4 4 0 0 1 4-4h12"/>"#);
pub const SPARKLE: &[u8] = line_icon!(
    r#"<path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z"/>"#
);
pub const CLOSE: &[u8] = line_icon!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);
pub const BACK: &[u8] = line_icon!(r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#);
pub const ARROW_UP: &[u8] = line_icon!(r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#);
pub const CHEVRON_DOWN: &[u8] = line_icon!(r#"<path d="m6 9 6 6 6-6"/>"#);
pub const CHECK: &[u8] = line_icon!(r#"<path d="M20 6 9 17l-5-5"/>"#);
pub const PLUS: &[u8] = line_icon!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);
pub const PAPERCLIP: &[u8] = line_icon!(
    r#"<path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"/>"#
);
pub const PICTURE: &[u8] = line_icon!(
    r#"<rect width="18" height="18" x="3" y="3" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.09-3.09a2 2 0 0 0-2.82 0L6 21"/>"#
);
pub const OFFLINE: &[u8] = line_icon!(
    r#"<path d="m2 2 20 20"/><path d="M5.78 5.78A7 7 0 0 0 9 19h8.5a4.5 4.5 0 0 0 1.31-.19"/><path d="M21.53 16.5A4.5 4.5 0 0 0 17.5 10h-1.79A7 7 0 0 0 10 5.07"/>"#
);
pub const DOWNLOAD: &[u8] = line_icon!(
    r#"<path d="M12 15V3"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/>"#
);

pub fn line(bytes: &'static [u8], size: u16) -> icon::Icon {
    icon::icon(icon::from_svg_bytes(bytes).symbolic(true)).size(size)
}

pub fn image(bytes: &'static [u8], size: u16) -> icon::Icon {
    icon::icon(icon::from_svg_bytes(bytes)).size(size)
}
