//! The camera: what it sees now, and what is kept of it.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSinkCallbacks, AppSrc};
use serde_json::{Value, json};
use yuos_sdk::{app, gui};
use yuos_tools::{Result, text};

pub const TOOLS: &[&str] = &["camera.take", "camera.list"];

pub fn answer(name: &str, args: Value) -> Result<Value> {
    match name {
        "camera.take" => take(args["timer"].as_u64().unwrap_or(3)),
        "camera.list" => Ok(json!({ "items": list(args["limit"].as_u64().unwrap_or(20) as usize)? })),
        // Only the window sees through the camera.
        "cameras" => cameras(),
        "start" => start(args["camera"].as_str()),
        "stop" => stop(),
        "photo" => photo(),
        "record" => record(),
        "finish" => finish(),
        "delete" => trash(args["path"].as_str().unwrap_or_default()),
        _ => Err(format!("There is no {name}.")),
    }
}

// ---- What is kept

fn folder() -> Result<PathBuf> {
    let home = gui::owner_home().ok_or("The owner's home is not known.")?;
    let dirs = fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let own = dirs.lines().find_map(|line| line.strip_prefix("XDG_PICTURES_DIR="));
    let pictures = own.map_or_else(|| home.join("Pictures"), |own| own.trim_matches('"').replace("$HOME", &home.to_string_lossy()).into());
    let folder = pictures.join("Camera");
    fs::create_dir_all(&folder).map_err(text)?;
    Ok(folder)
}

fn list(limit: usize) -> Result<Vec<Value>> {
    let mut found: Vec<_> = fs::read_dir(folder()?)
        .map_err(text)?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let video = match path.extension()?.to_str()? {
                "jpg" => false,
                "mp4" => true,
                _ => return None,
            };
            let at = entry.metadata().ok()?.modified().ok()?;
            Some((at, json!({ "path": path, "video": video, "at": seconds(at) })))
        })
        .collect();
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    Ok(found.into_iter().take(limit).map(|(_, item)| item).collect())
}

fn seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Named after the moment, so that the names are in order.
fn new_file(kind: &str) -> Result<PathBuf> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(text)?;
    Ok(folder()?.join(format!("{}-{:03}.{kind}", now.as_secs(), now.subsec_millis())))
}

fn trash(path: &str) -> Result<Value> {
    let done = std::process::Command::new("gio").args(["trash", "--", path]).status().map_err(text)?;
    if done.success() { Ok(Value::Null) } else { Err("It could not be deleted.".into()) }
}

/// Yu doesn't take a picture on its own: the window opens and counts down where the owner can see it.
fn take(timer: u64) -> Result<Value> {
    let timer = timer.min(10);
    let newest = || -> Result<Option<Value>> { Ok(list(8)?.into_iter().find(|item| item["video"] == false)) };
    let before = newest()?;
    app::launch_app("com.yuos.Camera", Some(&format!("yuos-app://yuos-camera/take?timer={timer}"))).map_err(text)?;
    let until = Instant::now() + Duration::from_secs(timer + 20);
    while Instant::now() < until {
        thread::sleep(Duration::from_millis(300));
        let now = newest()?;
        if now.is_some() && now != before {
            return Ok(json!({ "path": now.unwrap_or_default()["path"] }));
        }
    }
    Err("No picture was taken.".into())
}

// ---- What it sees

#[derive(Default)]
struct Seen {
    picture: Arc<Vec<u8>>,
    /// Nobody has looked at it yet.
    new: bool,
    /// Where it goes as well while a video is made.
    video: Option<AppSrc>,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
static NEXT: Condvar = Condvar::new();
static LIVE: Mutex<Option<gst::Pipeline>> = Mutex::new(None);
static VIDEO: Mutex<Option<(gst::Pipeline, PathBuf)>> = Mutex::new(None);

/// PipeWire knows the cameras as people do. It tells of them one by one, shortly after it is asked.
fn devices() -> Result<Vec<gst::Device>> {
    gst::init().map_err(text)?;
    let Some(provider) = gst::DeviceProviderFactory::find("pipewiredeviceprovider").and_then(|factory| factory.get()) else {
        return Ok(Vec::new());
    };
    provider.start().map_err(text)?;
    let look = || provider.devices().into_iter().filter(|device| device.has_classes("Video/Source")).collect::<Vec<_>>();
    let until = Instant::now() + Duration::from_millis(1200);
    while look().is_empty() && Instant::now() < until {
        thread::sleep(Duration::from_millis(40));
    }
    thread::sleep(Duration::from_millis(80));
    let mut found = look();
    provider.stop();
    let usual = |device: &gst::Device| device.properties().and_then(|about| about.get::<bool>("is-default").ok()).unwrap_or(false);
    found.sort_by_key(|device| !usual(device));
    Ok(found)
}

fn cameras() -> Result<Value> {
    Ok(devices()?.iter().map(|camera| camera.display_name().to_string()).collect())
}

fn start(camera: Option<&str>) -> Result<Value> {
    stop()?;
    let all = devices()?;
    let chosen = all.iter().find(|own| Some(own.display_name().as_str()) == camera).or(all.first());
    let source = match chosen {
        Some(camera) => camera.create_element(None).map_err(text)?,
        None if cfg!(debug_assertions) => gst::ElementFactory::make("videotestsrc").property("is-live", true).build().map_err(text)?,
        None => return Err("No camera was found.".into()),
    };
    let rest = "videoconvert ! videoscale ! video/x-raw,width=[1,1920],height=[1,1080],pixel-aspect-ratio=1/1 \
                ! jpegenc quality=92 ! appsink name=sink max-buffers=1 drop=true sync=false";
    let rest = gst::parse::bin_from_description(rest, true).map_err(text)?;
    let sink = rest.by_name("sink").and_downcast::<AppSink>().ok_or("The camera has no picture.")?;
    sink.set_callbacks(AppSinkCallbacks::builder().new_sample(|sink| {
        let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
        let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
        let picture = buffer.map_readable().map_err(|_| gst::FlowError::Error)?.to_vec();
        if let Ok(mut seen) = SEEN.lock() {
            let seen = seen.get_or_insert_default();
            if let Some(video) = &seen.video {
                let _ = video.push_buffer(gst::Buffer::from_slice(picture.clone()));
            }
            (seen.picture, seen.new) = (Arc::new(picture), true);
            NEXT.notify_all();
        }
        Ok(gst::FlowSuccess::Ok)
    }).build());
    let pipeline = gst::Pipeline::new();
    pipeline.add_many([&source, rest.upcast_ref()]).map_err(text)?;
    source.link(&rest).map_err(text)?;
    pipeline.set_state(gst::State::Playing).map_err(|_| trouble(&pipeline))?;
    *LIVE.lock().map_err(text)? = Some(pipeline);
    Ok(Value::Null)
}

fn trouble(pipeline: &gst::Pipeline) -> String {
    let said = pipeline.bus().and_then(|bus| bus.timed_pop_filtered(gst::ClockTime::from_seconds(2), &[gst::MessageType::Error]));
    match said.as_ref().map(|said| said.view()) {
        Some(gst::MessageView::Error(error)) => error.error().to_string(),
        _ => "The camera could not be started.".into(),
    }
}

fn stop() -> Result<Value> {
    if VIDEO.lock().map_err(text)?.is_some() {
        finish()?;
    }
    if let Some(live) = LIVE.lock().map_err(text)?.take() {
        live.set_state(gst::State::Null).map_err(text)?;
    }
    *SEEN.lock().map_err(text)? = None;
    Ok(Value::Null)
}

/// The next picture, or the last one when nobody has seen that.
pub fn see() -> Result<Vec<u8>> {
    let seen = SEEN.lock().map_err(text)?;
    let wait = Duration::from_secs(4);
    let (mut seen, late) = NEXT.wait_timeout_while(seen, wait, |seen| !seen.as_ref().is_some_and(|seen| seen.new)).map_err(text)?;
    match seen.as_mut() {
        Some(seen) if !late.timed_out() => {
            seen.new = false;
            Ok(seen.picture.to_vec())
        }
        _ => Err("The camera sends no picture.".into()),
    }
}

fn photo() -> Result<Value> {
    let picture = SEEN.lock().map_err(text)?.as_ref().map(|seen| seen.picture.clone()).filter(|picture| !picture.is_empty());
    let path = new_file("jpg")?;
    fs::write(&path, picture.ok_or("The camera sends no picture.")?.as_slice()).map_err(text)?;
    Ok(json!({ "path": path, "video": false }))
}

fn record() -> Result<Value> {
    let path = new_file("mp4")?;
    let pipeline = gst::parse::launch(
        "appsrc name=pictures is-live=true do-timestamp=true format=time caps=image/jpeg,framerate=0/1 \
           ! queue ! jpegdec ! videoconvert ! videorate ! video/x-raw,format=I420,framerate=30/1 \
           ! x264enc tune=zerolatency speed-preset=veryfast bitrate=8000 ! h264parse ! queue ! mp4mux name=file ! filesink name=out \
         autoaudiosrc ! queue ! audioconvert ! audioresample ! avenc_aac ! aacparse ! queue ! file.",
    );
    let pipeline = pipeline.map_err(text)?.downcast::<gst::Pipeline>().map_err(|_| "A video can't be made.")?;
    pipeline.by_name("out").ok_or("A video can't be made.")?.set_property("location", path.to_string_lossy().as_ref());
    let pictures = pipeline.by_name("pictures").and_downcast::<AppSrc>().ok_or("A video can't be made.")?;
    pipeline.set_state(gst::State::Playing).map_err(|_| trouble(&pipeline))?;
    SEEN.lock().map_err(text)?.as_mut().ok_or("The camera is off.")?.video = Some(pictures);
    *VIDEO.lock().map_err(text)? = Some((pipeline, path));
    Ok(Value::Null)
}

fn finish() -> Result<Value> {
    if let Some(seen) = SEEN.lock().map_err(text)?.as_mut() {
        seen.video = None;
    }
    let (pipeline, path) = VIDEO.lock().map_err(text)?.take().ok_or("No video is being made.")?;
    // The file is only whole once everything that was sent has arrived in it.
    pipeline.send_event(gst::event::Eos::new());
    if let Some(bus) = pipeline.bus() {
        bus.timed_pop_filtered(gst::ClockTime::from_seconds(10), &[gst::MessageType::Eos, gst::MessageType::Error]);
    }
    pipeline.set_state(gst::State::Null).map_err(text)?;
    Ok(json!({ "path": path, "video": true }))
}
