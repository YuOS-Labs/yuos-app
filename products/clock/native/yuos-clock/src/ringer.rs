// SPDX-License-Identifier: GPL-3.0-only

//! Rings alarms and the timer. The always-on App service does this while the window is closed.

use std::collections::HashMap;
use std::fs::{self, File};
use std::process::Stdio;
use std::time::Duration;

use cosmic::iced::futures::StreamExt;
use jiff::civil::Time;
use jiff::{SignedDuration, Timestamp, ToSpan, Zoned};
use tokio::process::Command;
use tokio::time::sleep;
use zbus::zvariant::Value;

use crate::app::format_ms_clock;
use crate::fl;
use crate::state::{self, State};

const RING_FOR: SignedDuration = SignedDuration::from_mins(10);
const SNOOZE_FOR: SignedDuration = SignedDuration::from_mins(9);
const SOUND: &str = "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga";

struct Ring {
    at: Timestamp,
    title: String,
    body: String,
    /// None for the timer.
    alarm: Option<u64>,
}

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    fn close_notification(&self, id: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

/// The service and the window both call this. Whoever holds the lock rings, and the
/// other takes over when that process ends.
pub fn start() {
    std::thread::spawn(|| {
        if let Err(error) = run() {
            eprintln!("yuos-clock cannot ring alarms: {error}");
        }
    });
}

fn run() -> std::io::Result<()> {
    let path = state::path().with_file_name("ringer.lock");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let lock = File::create(path)?;
    lock.lock()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(watch());
    Ok(())
}

async fn watch() {
    let mut last = Zoned::now();
    let mut rings: Vec<Ring> = Vec::new();
    loop {
        let now = Zoned::now();
        let state = state::load().unwrap_or_default();
        rings.extend(due(&state, &last, &now));
        // One that was turned off or deleted after a snooze must not ring again.
        rings.retain(|ring| {
            ring.alarm
                .is_none_or(|id| state.alarms.iter().any(|alarm| alarm.id == id && alarm.enabled))
        });
        last = now;
        if let Some(index) = rings.iter().position(|ring| ring.at <= last.timestamp()) {
            let again = ring(&rings[index]).await;
            match again {
                Ok(true) => rings[index].at = Timestamp::now() + SNOOZE_FOR,
                Ok(false) => {
                    rings.remove(index);
                }
                // No desktop shows notifications right now, so it stays due.
                Err(_) => {}
            }
        }
        sleep(Duration::from_secs(1)).await;
    }
}

/// What became due after `last`, up to `now`. They are far apart after the computer slept.
fn due(state: &State, last: &Zoned, now: &Zoned) -> Vec<Ring> {
    let mut rings: Vec<Ring> = state
        .alarms
        .iter()
        .filter(|alarm| alarm.enabled)
        .filter_map(|alarm| {
            let time = Time::new(alarm.hour as i8, alarm.minute as i8, 0, 0).ok()?;
            let at = [now.date(), now.date() - 1.day()]
                .into_iter()
                .filter_map(|day| day.to_datetime(time).to_zoned(now.time_zone().clone()).ok())
                .find(|at| at <= now)?;
            (at > *last).then(|| Ring {
                at: at.timestamp(),
                title: alarm.name(),
                body: alarm.time(),
                alarm: Some(alarm.id),
            })
        })
        .collect();
    if let Ok(at) = Timestamp::from_millisecond(state.timer_ends_at as i64)
        && at > last.timestamp()
        && at <= now.timestamp()
    {
        rings.push(Ring {
            at,
            title: fl!("timer-finished"),
            body: format_ms_clock(state.timer_total_ms, false),
            alarm: None,
        });
    }
    rings.sort_by_key(|ring| ring.at);
    rings
}

/// Rings until it is stopped, and reports whether to ring again later.
async fn ring(ring: &Ring) -> zbus::Result<bool> {
    let bus = zbus::Connection::session().await?;
    let desktop = NotificationsProxy::new(&bus).await?;
    let until = ring.at + RING_FOR;
    if Timestamp::now() < until {
        let mut actions = desktop.receive_action_invoked().await?;
        let mut closed = desktop.receive_notification_closed().await?;
        let mut owner = desktop.inner().receive_owner_changed().await?;
        let (stop, snooze) = (fl!("stop"), fl!("snooze"));
        let buttons = ["stop", stop.as_str(), "snooze", snooze.as_str()];
        let id = desktop
            .notify(
                &fl!("app-title"),
                0,
                "com.yuos.Clock",
                &ring.title,
                &ring.body,
                &buttons[..if ring.alarm.is_some() { 4 } else { 2 }],
                HashMap::from([
                    ("desktop-entry", Value::from("com.yuos.Clock")),
                    // Critical: it shows during Do Not Disturb and stays until it is answered.
                    ("urgency", Value::from(2u8)),
                    ("suppress-sound", Value::from(true)),
                    // The lock screen offers the buttons of an alarm.
                    ("category", Value::from("x-yuos.alarm")),
                ]),
                0,
            )
            .await?;
        let answered = async {
            loop {
                tokio::select! {
                    // A button also closes the notification, so its answer goes first.
                    biased;
                    Some(signal) = actions.next() => {
                        if let Ok(args) = signal.args() && args.id == id {
                            return Ok(args.action == "snooze");
                        }
                    }
                    Some(signal) = closed.next() => {
                        if signal.args().is_ok_and(|args| args.id == id) {
                            return Ok(false);
                        }
                    }
                    // The desktop restarted or signed out, and the notification is gone with it.
                    _ = owner.next() => return Err(zbus::Error::Failure("the desktop is gone".into())),
                }
            }
        };
        let ringing = async {
            while Timestamp::now() < until {
                let _ = Command::new("/usr/bin/pw-play")
                    .arg(SOUND)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .kill_on_drop(true)
                    .status()
                    .await;
                sleep(Duration::from_secs(1)).await;
            }
        };
        tokio::select! {
            snooze = answered => return snooze,
            () = ringing => desktop.close_notification(id).await?,
        }
    }
    desktop
        .notify(
            &fl!("app-title"),
            0,
            "com.yuos.Clock",
            &fl!("missed", name = ring.title.clone()),
            &ring.body,
            &[],
            HashMap::from([("desktop-entry", Value::from("com.yuos.Clock"))]),
            -1,
        )
        .await?;
    Ok(false)
}
