//! Freefall window for Ubuntu. Build with `--features desktop`.
//!
//! The brain is the existing `freefall serve` process. A Gemini API key is
//! stored in the GNOME keyring and passed only as that process's environment.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use freefall_client_core::protocol::{BrainEvent, Mode};
use freefall_client_core::safety::ConfirmPolicy;
use freefall_client_core::session::{Client, ClientConfig};
use freefall_client_core::transport::WsTransport;
use freefall_ubuntu::audio::{self, pipewire_record_args};
use freefall_ubuntu::brain::{self, ModelChoice};
use freefall_ubuntu::keys::{GEMINI_ACCOUNT, SERVICE};
use freefall_ubuntu::marker;
use freefall_ubuntu::view::{self, AppView};
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, DrawingArea, DrawingAreaExtManual, DropDown,
    Entry, Expression, GestureClick, Label, Orientation, Picture, PolicyType, ScrolledWindow, StringList, Switch,
};
use secret_service::EncryptionType;
use secret_service::blocking::SecretService;

const APP_ID: &str = "ai.freefall.app";

enum WorkerMsg {
    Status(String),
    Frame { jpeg: Vec<u8>, width: u32, height: u32 },
    Command(String),
    Say(String),
    Denied(String),
    Error(String),
    Idle,
}

struct Ui {
    view: AppView,
    status: Label,
    steps: GtkBox,
    notice: Label,
    picture: Picture,
    marker: DrawingArea,
    frame: Option<(u32, u32)>,
    ask: Entry,
    run: Button,
    busy: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    brain: Arc<Mutex<Option<Child>>>,
    tx: Arc<mpsc::Sender<WorkerMsg>>,
}

fn main() -> gtk4::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_window);
    app.run()
}

fn build_window(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Freefall")
        .default_width(420)
        .default_height(720)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 8);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let disclosure = Label::new(Some(
        "Demo sends nothing off this computer. Gemini sends your request and screen frames to Google. A Google Pro login is not an API key. Risky actions are denied and listed below.",
    ));
    disclosure.set_wrap(true);
    disclosure.set_xalign(0.0);

    let demo = CheckButton::with_label("Demo (no key, no network)");
    let gemini = CheckButton::with_label("Gemini");
    gemini.set_group(Some(&demo));
    demo.set_active(true);

    let key_row = GtkBox::new(Orientation::Horizontal, 8);
    let key_entry = Entry::builder()
        .placeholder_text("Gemini API key")
        .visibility(false)
        .hexpand(true)
        .build();
    let save_key = Button::with_label("Save key");
    key_row.append(&key_entry);
    key_row.append(&save_key);

    let ask = Entry::builder().placeholder_text("Ask Freefall").hexpand(true).build();
    let mode_box = DropDown::new(
        Some(StringList::new(&["Dry-run", "Guide", "Background", "Drive"])),
        Expression::NONE,
    );
    let allow = Switch::new();
    let allow_row = GtkBox::new(Orientation::Horizontal, 8);
    allow_row.append(&Label::new(Some("Allow acting")));
    allow_row.append(&allow);

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let run = Button::with_label("Run");
    let talk = Button::with_label("Hold Talk");
    let stop_button = Button::with_label("Stop");
    let again = Button::with_label("Try again");
    actions.append(&run);
    actions.append(&talk);
    actions.append(&stop_button);
    actions.append(&again);

    let picture = Picture::new();
    picture.set_height_request(240);
    picture.set_can_shrink(true);
    let marker = DrawingArea::new();
    marker.set_content_width(400);
    marker.set_content_height(240);
    let frame_box = GtkBox::new(Orientation::Vertical, 4);
    frame_box.append(&picture);
    frame_box.append(&marker);

    let notice = Label::new(None);
    notice.set_wrap(true);
    notice.set_xalign(0.0);
    let status = Label::new(Some("Dry-run. Clicks nothing."));
    status.set_xalign(0.0);
    let steps = GtkBox::new(Orientation::Vertical, 4);
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_child(Some(&steps));

    for child in [
        disclosure.upcast_ref::<gtk4::Widget>(),
        demo.upcast_ref(),
        gemini.upcast_ref(),
        key_row.upcast_ref(),
        ask.upcast_ref(),
        mode_box.upcast_ref(),
        allow_row.upcast_ref(),
        actions.upcast_ref(),
        frame_box.upcast_ref(),
        notice.upcast_ref(),
        status.upcast_ref(),
        scroll.upcast_ref(),
    ] {
        root.append(child);
    }
    window.set_child(Some(&root));

    let (tx, rx) = mpsc::channel();
    let tx = Arc::new(tx);
    let stop = Arc::new(AtomicBool::new(false));
    let brain = Arc::new(Mutex::new(None));
    let ui = Rc::new(RefCell::new(Ui {
        view: AppView::new(),
        status,
        steps,
        notice: notice.clone(),
        picture,
        marker: marker.clone(),
        frame: None,
        ask: ask.clone(),
        run: run.clone(),
        busy: Arc::new(AtomicBool::new(false)),
        stop: Arc::clone(&stop),
        brain: Arc::clone(&brain),
        tx: Arc::clone(&tx),
    }));

    {
        let ui = Rc::clone(&ui);
        marker.set_draw_func(move |_, cr, width, height| {
            let ui = ui.borrow();
            let Some((x, y)) = ui.view.marker else { return };
            let Some((fw, fh)) = ui.frame else { return };
            let Some((px, py)) = marker::widget_point(fw, fh, width, height, x, y) else {
                return;
            };
            cr.set_source_rgb(0.9, 0.2, 0.15);
            cr.arc(px, py, 8.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        });
    }

    let ui_tick = Rc::clone(&ui);
    gtk4::glib::timeout_add_local(Duration::from_millis(80), move || {
        let mut ui = ui_tick.borrow_mut();
        while let Ok(msg) = rx.try_recv() {
            apply_msg(&mut ui, msg);
        }
        gtk4::glib::ControlFlow::Continue
    });

    save_key.connect_clicked(move |_| {
        match save_gemini_key(key_entry.text().as_str()) {
            Ok(()) => notice.set_text("Key saved in the GNOME keyring."),
            Err(err) => notice.set_text(&err),
        }
        key_entry.set_text("");
    });

    let ui_allow = Rc::clone(&ui);
    allow.connect_state_set(move |_, on| {
        ui_allow.borrow_mut().view.set_allow_acting(on);
        gtk4::glib::Propagation::Proceed
    });

    let ui_run = Rc::clone(&ui);
    let demo_run = demo.clone();
    let mode_run = mode_box.clone();
    run.connect_clicked(move |_| {
        let text = ui_run.borrow().ask.text().trim().to_string();
        begin(&ui_run, demo_run.is_active(), mode_run.selected(), Some(text), None);
    });

    let ui_stop = Rc::clone(&ui);
    stop_button.connect_clicked(move |_| {
        ui_stop.borrow().stop.store(true, Ordering::Relaxed);
        kill_brain(&ui_stop.borrow().brain);
        ui_stop.borrow().status.set_text("Stopped.");
    });

    let ui_again = Rc::clone(&ui);
    again.connect_clicked(move |_| {
        let mut ui = ui_again.borrow_mut();
        ui.view.try_again();
        ui.notice.set_text("");
        if !ui.busy.load(Ordering::Relaxed) {
            ui.run.set_sensitive(true);
        }
    });

    let recording = Rc::new(RefCell::new(None::<Child>));
    let click = GestureClick::new();
    click.set_button(1);
    {
        let recording = Rc::clone(&recording);
        let ui_talk = Rc::clone(&ui);
        click.connect_pressed(move |_, _, _, _| match start_recording() {
            Ok(child) => *recording.borrow_mut() = Some(child),
            Err(err) => ui_talk.borrow().notice.set_text(&err),
        });
    }
    {
        let ui_talk = Rc::clone(&ui);
        let demo_talk = demo.clone();
        let mode_talk = mode_box.clone();
        click.connect_released(move |_, _, _, _| {
            let child = recording.borrow_mut().take();
            match stop_recording(child) {
                Ok(pcm) => begin(&ui_talk, demo_talk.is_active(), mode_talk.selected(), None, Some(pcm)),
                Err(err) => ui_talk.borrow().notice.set_text(&err),
            }
        });
    }
    talk.add_controller(click);

    window.connect_close_request(move |_| {
        stop.store(true, Ordering::Relaxed);
        kill_brain(&brain);
        gtk4::glib::Propagation::Proceed
    });
    window.present();
}

fn begin(ui: &Rc<RefCell<Ui>>, demo: bool, mode_index: u32, text: Option<String>, audio: Option<Vec<u8>>) {
    let mut guard = ui.borrow_mut();
    if guard.busy.load(Ordering::Relaxed) {
        guard.notice.set_text("Wait for the current request to finish.");
        return;
    }
    if !guard.view.allow_send() {
        guard
            .notice
            .set_text("Gemini rate limit. Press Try again when you want one more request.");
        return;
    }
    if text.as_ref().is_none_or(|value| value.is_empty()) && audio.is_none() {
        guard.notice.set_text("Type a request, or hold Talk.");
        return;
    }
    let mode = match mode_from_index(mode_index, &guard.view) {
        Ok(mode) => mode,
        Err(err) => {
            guard.notice.set_text(&err);
            return;
        }
    };
    guard.view.mode = mode;
    guard.stop.store(false, Ordering::Relaxed);
    guard.busy.store(true, Ordering::Relaxed);
    guard.run.set_sensitive(false);
    guard.status.set_text("Starting the brain…");
    let choice = if demo { ModelChoice::Demo } else { ModelChoice::Gemini };
    let key = if demo { None } else { load_gemini_key().ok().flatten() };
    let stop = Arc::clone(&guard.stop);
    let busy = Arc::clone(&guard.busy);
    let brain_slot = Arc::clone(&guard.brain);
    let tx = guard.tx.clone();
    drop(guard);

    std::thread::spawn(move || {
        if let Err(err) = run_session(
            text.as_deref(),
            audio.as_deref(),
            choice,
            key.as_deref(),
            mode,
            &stop,
            &brain_slot,
            &tx,
        ) {
            let _ = tx.send(WorkerMsg::Error(err));
        }
        busy.store(false, Ordering::Relaxed);
        let _ = tx.send(WorkerMsg::Idle);
    });
}

fn mode_from_index(index: u32, view: &AppView) -> Result<Mode, String> {
    let mode = match index {
        0 => Mode::DryRun,
        1 => Mode::Guide,
        2 => Mode::Background,
        3 => Mode::Drive,
        _ => Mode::DryRun,
    };
    let mut check = view.clone();
    check.set_mode(mode)?;
    Ok(mode)
}

fn apply_msg(ui: &mut Ui, msg: WorkerMsg) {
    match msg {
        WorkerMsg::Status(text) => ui.status.set_text(&text),
        WorkerMsg::Frame { jpeg, width, height } => {
            ui.frame = Some((width, height));
            if let Ok(texture) = gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from_owned(jpeg)) {
                ui.picture.set_paintable(Some(&texture));
            }
            ui.marker.queue_draw();
        }
        WorkerMsg::Command(line) => {
            ui.view.push_command(&line);
            push_step(ui, &line);
            ui.marker.queue_draw();
        }
        WorkerMsg::Say(text) => {
            ui.view.push_say(&text);
            push_step(ui, &text);
        }
        WorkerMsg::Denied(summary) => {
            let line = format!("Denied: {summary}");
            ui.view.push_denied(&summary);
            push_step(ui, &line);
        }
        WorkerMsg::Error(message) => {
            ui.view.on_error(&message);
            if let Some(notice) = ui.view.notice.clone() {
                ui.notice.set_text(&notice);
            } else {
                push_step(ui, &message);
            }
        }
        WorkerMsg::Idle => {
            ui.run.set_sensitive(ui.view.allow_send());
            ui.status.set_text("Ready.");
        }
    }
}

fn push_step(ui: &Ui, text: &str) {
    let label = Label::new(Some(text));
    label.set_wrap(true);
    label.set_xalign(0.0);
    ui.steps.append(&label);
}

/// Start the brain, send one text or audio request, and stream frames.
fn run_session(
    text: Option<&str>,
    audio: Option<&[u8]>,
    choice: ModelChoice,
    key: Option<&str>,
    mode: Mode,
    stop: &AtomicBool,
    brain_slot: &Mutex<Option<Child>>,
    tx: &mpsc::Sender<WorkerMsg>,
) -> Result<(), String> {
    let repo = repo_root();
    let spec = brain::launch(&brain::python_for(&repo), choice, key)?;
    let log_path = std::env::temp_dir().join("freefall-brain.log");
    let log = std::fs::File::create(&log_path).map_err(|err| err.to_string())?;
    let err_log = log.try_clone().map_err(|err| err.to_string())?;
    let child = Command::new(&spec.program)
        .args(&spec.args)
        .envs(spec.env.iter().cloned())
        .current_dir(&repo)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(err_log))
        .spawn()
        .map_err(|err| format!("could not start the brain ({err}). Create .venv and install Freefall there."))?;
    *brain_slot.lock().map_err(|err| err.to_string())? = Some(child);

    let url = brain::brain_url();
    let mut transport = None;
    for _ in 0..50 {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Ok(ready) = WsTransport::connect(&url, Duration::from_millis(200)) {
            transport = Some(ready);
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let transport = transport.ok_or("the brain did not open ws://127.0.0.1:8765/v1/session")?;
    let _ = tx.send(WorkerMsg::Status(
        "Connected. Sharing the screen with the local brain.".into(),
    ));

    let real = freefall_linux::real_backends(mode, None)?;
    let monitor = freefall_linux::require_monitor(mode, real.monitor)?;
    let mut cfg = ClientConfig::new(freefall_linux::CLIENT_NAME);
    cfg.mode = mode;
    cfg.drive_consent = mode == Mode::Drive;
    cfg.confirm = ConfirmPolicy::Deny;
    let mut client = Client::new(cfg, transport, real.backends);
    client.set_user_monitor(freefall_linux::user_monitor(monitor));
    client.start(Duration::from_secs(10))?;
    if let Some(pcm) = audio {
        client.send_audio(pcm)?;
        client.send_audio_end()?;
    }
    if let Some(text) = text.filter(|value| !value.is_empty()) {
        client.send_text(text)?;
    }
    let _ = tx.send(WorkerMsg::Status("Running.".into()));

    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while std::time::Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        if client.capture_once()?
            && let Some(frame) = client.last_frame()
        {
            let _ = tx.send(WorkerMsg::Frame {
                jpeg: frame.jpeg.clone(),
                width: frame.width,
                height: frame.height,
            });
        }
        match client.pump(Duration::from_millis(200))? {
            Some(BrainEvent::Commands(commands)) => {
                for command in commands.cmds {
                    let _ = tx.send(WorkerMsg::Command(command.line));
                }
            }
            Some(BrainEvent::Say(say)) => {
                let _ = tx.send(WorkerMsg::Say(say.text));
            }
            Some(BrainEvent::ConfirmRequest(request)) => {
                let _ = tx.send(WorkerMsg::Denied(request.summary));
            }
            Some(BrainEvent::Error(error)) => {
                let _ = tx.send(WorkerMsg::Error(error.message.clone()));
                if view::is_rate_limit(&error.message) {
                    break;
                }
            }
            Some(BrainEvent::Label(label))
                if matches!(label.label.as_str(), "Paused" | "Listening" | "Done" | "Idle") =>
            {
                break;
            }
            Some(
                BrainEvent::SessionCreated(_)
                | BrainEvent::Label(_)
                | BrainEvent::AxQuery(_)
                | BrainEvent::TaskUpdated(_)
                | BrainEvent::Other(_),
            )
            | None => {}
        }
    }
    Ok(())
}

fn talk_path() -> PathBuf {
    std::env::temp_dir().join("freefall-talk.wav")
}

/// Record from the default microphone until the button is released.
fn start_recording() -> Result<Child, String> {
    let path = talk_path();
    let _ = std::fs::remove_file(&path);
    Command::new("pw-record")
        .args(pipewire_record_args(&path.to_string_lossy()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Hold Talk needs pw-record (PipeWire). You can still type a request.".into())
}

fn stop_recording(child: Option<Child>) -> Result<Vec<u8>, String> {
    if let Some(mut child) = child {
        let _ = child.kill();
        let _ = child.wait();
    }
    let bytes = std::fs::read(talk_path()).map_err(|_| "No recording. Hold Talk, then release.".to_string())?;
    let pcm = audio::wav_pcm16(&bytes)?;
    let _ = std::fs::remove_file(talk_path());
    Ok(pcm)
}

fn save_gemini_key(raw: &str) -> Result<(), String> {
    let secret = raw.trim();
    if secret.is_empty() {
        return Err("The key is empty.".into());
    }
    let service = SecretService::connect(EncryptionType::Dh).map_err(|err| err.to_string())?;
    let collection = service.get_default_collection().map_err(|err| err.to_string())?;
    collection.unlock().map_err(|err| err.to_string())?;
    let mut attributes = HashMap::new();
    attributes.insert("service", SERVICE);
    attributes.insert("account", GEMINI_ACCOUNT);
    collection
        .create_item("Freefall Gemini", attributes, secret.as_bytes(), true, "text/plain")
        .map_err(|err| err.to_string())?;
    Ok(())
}

fn load_gemini_key() -> Result<Option<String>, String> {
    let service = SecretService::connect(EncryptionType::Dh).map_err(|err| err.to_string())?;
    let collection = service.get_default_collection().map_err(|err| err.to_string())?;
    let mut attributes = HashMap::new();
    attributes.insert("service", SERVICE);
    attributes.insert("account", GEMINI_ACCOUNT);
    let items = collection.search_items(attributes).map_err(|err| err.to_string())?;
    let Some(item) = items.into_iter().next() else {
        return Ok(None);
    };
    let bytes = item.get_secret().map_err(|err| err.to_string())?;
    let text = String::from_utf8_lossy(&bytes).trim().to_string();
    if text.is_empty() { Ok(None) } else { Ok(Some(text)) }
}

fn kill_brain(slot: &Mutex<Option<Child>>) {
    if let Ok(mut guard) = slot.lock()
        && let Some(child) = guard.as_mut()
    {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
