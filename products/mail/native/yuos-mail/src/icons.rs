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
pub const SIDEBAR: &[u8] =
    line_icon!(r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>"#);
pub const PANEL: &[u8] =
    line_icon!(r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M15 3v18"/>"#);
pub const HOME: &[u8] = line_icon!(
    r#"<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .71-1.53l7-6a2 2 0 0 1 2.58 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#
);
pub const COPY: &[u8] = line_icon!(
    r#"<rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#
);
pub const TRANSLATE: &[u8] = line_icon!(
    r#"<path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/>"#
);
pub const FILTER: &[u8] =
    line_icon!(r#"<path d="M3 6h18"/><path d="M7 12h10"/><path d="M10 18h4"/>"#);
pub const PERSON: &[u8] = line_icon!(
    r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>"#
);
pub const BELL: &[u8] = line_icon!(
    r#"<path d="M10.27 21a2 2 0 0 0 3.46 0"/><path d="M3.26 15.33A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.67C19.41 13.96 18 12.5 18 8A6 6 0 0 0 6 8c0 4.5-1.41 5.96-2.74 7.33"/>"#
);
pub const NEWS: &[u8] = line_icon!(
    r#"<path d="M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-4 0v-9a2 2 0 0 1 2-2h2"/><path d="M18 14h-8"/><path d="M15 18h-5"/><rect width="8" height="4" x="10" y="6" rx="1"/>"#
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

pub const STAR: &[u8] = line_icon!(
    r#"<path d="M11.5 2.8a.55.55 0 0 1 1 0l2.6 5.3a.6.6 0 0 0 .5.36l5.8.85a.55.55 0 0 1 .3.94l-4.2 4.1a.6.6 0 0 0-.17.5l1 5.8a.55.55 0 0 1-.8.58l-5.2-2.73a.6.6 0 0 0-.55 0L6.6 21.2a.55.55 0 0 1-.8-.58l1-5.8a.6.6 0 0 0-.17-.5l-4.2-4.1a.55.55 0 0 1 .3-.94l5.8-.85a.6.6 0 0 0 .43-.32z"/>"#
);
pub const STAR_FULL: &[u8] = concat!(
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round"><path d="M11.5 2.8a.55.55 0 0 1 1 0l2.6 5.3a.6.6 0 0 0 .5.36l5.8.85a.55.55 0 0 1 .3.94l-4.2 4.1a.6.6 0 0 0-.17.5l1 5.8a.55.55 0 0 1-.8.58l-5.2-2.73a.6.6 0 0 0-.55 0L6.6 21.2a.55.55 0 0 1-.8-.58l1-5.8a.6.6 0 0 0-.17-.5l-4.2-4.1a.55.55 0 0 1 .3-.94l5.8-.85a.6.6 0 0 0 .43-.32z"/></svg>"#
)
.as_bytes();
pub const MORE: &[u8] = line_icon!(
    r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>"#
);
pub const UNREAD: &[u8] = line_icon!(
    r#"<path d="M22 10.5V18a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6c0-1.1.9-2 2-2h9.5"/><path d="m22 10.5-8.97 5.2a1.94 1.94 0 0 1-2.06 0L2 7"/><circle cx="19" cy="5" r="2.6"/>"#
);
pub const WORKSPACE: &[u8] = line_icon!(
    r#"<path d="m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>"#
);
pub const TASK: &[u8] =
    line_icon!(r#"<circle cx="12" cy="12" r="9.5"/><path d="m8.5 12.2 2.4 2.4 4.8-5"/>"#);
pub const CALENDAR: &[u8] = line_icon!(
    r#"<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/>"#
);
pub const SETTINGS: &[u8] = line_icon!(
    r#"<path d="M20 7h-9"/><path d="M14 17H5"/><circle cx="17" cy="17" r="3"/><circle cx="7" cy="7" r="3"/>"#
);
pub const BOLD: &[u8] = line_icon!(
    r#"<path d="M6 12h9a4 4 0 0 1 0 8H7a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h7a4 4 0 0 1 0 8"/>"#
);
pub const ITALIC: &[u8] =
    line_icon!(r#"<path d="M19 4h-9"/><path d="M14 20H5"/><path d="M15 4 9 20"/>"#);
pub const LIST: &[u8] = line_icon!(
    r#"<path d="M3 5h.01"/><path d="M3 12h.01"/><path d="M3 19h.01"/><path d="M8 5h13"/><path d="M8 12h13"/><path d="M8 19h13"/>"#
);
pub const LINK: &[u8] = line_icon!(
    r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#
);

pub const CHEVRON_LEFT: &[u8] = line_icon!(r#"<path d="m15 18-6-6 6-6"/>"#);
pub const CHEVRON_RIGHT: &[u8] = line_icon!(r#"<path d="m9 18 6-6-6-6"/>"#);
pub const CLOCK: &[u8] =
    line_icon!(r#"<circle cx="12" cy="12" r="9.5"/><path d="M12 6.5V12l3.5 2"/>"#);
pub const OUTBOX: &[u8] = line_icon!(
    r#"<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M8 4H7.24a2 2 0 0 0-1.79 1.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H16"/><path d="M12 10V2.5"/><path d="m9 5 3-3 3 3"/>"#
);
pub const LOCK: &[u8] = line_icon!(
    r#"<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
);
pub const SEAL: &[u8] = line_icon!(
    r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12 2 2 4-4"/>"#
);
pub const KEY: &[u8] = line_icon!(
    r#"<circle cx="7.5" cy="15.5" r="5.5"/><path d="m21 2-9.6 9.6"/><path d="m15.5 7.5 3 3L22 7l-3-3"/>"#
);
pub const PRINT: &[u8] = line_icon!(
    r#"<path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/><path d="M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6"/><rect width="12" height="8" x="6" y="14" rx="1"/>"#
);
pub const BLOCK: &[u8] =
    line_icon!(r#"<circle cx="12" cy="12" r="9.5"/><path d="m5.3 5.3 13.4 13.4"/>"#);
pub const READ: &[u8] = line_icon!(
    r#"<path d="M21.2 8.4c.5.38.8.97.8 1.6v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V10a2 2 0 0 1 .8-1.6l8-6a2 2 0 0 1 2.4 0z"/><path d="m22 10-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 10"/>"#
);

pub fn line(bytes: &'static [u8], size: u16) -> icon::Icon {
    icon::icon(icon::from_svg_bytes(bytes).symbolic(true)).size(size)
}

pub fn image(bytes: &'static [u8], size: u16) -> icon::Icon {
    icon::icon(icon::from_svg_bytes(bytes)).size(size)
}
