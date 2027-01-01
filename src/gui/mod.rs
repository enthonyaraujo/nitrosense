// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows dashboard based on PNSense 0.3.0. Only the GTK thread owns widgets.
fn tr<'a>(en: &'a str, pt: &'a str) -> &'a str {
    static PT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *PT.get_or_init(crate::persist::portuguese) {
        pt
    } else {
        en
    }
}
use crate::v15::dashboard::Dashboard;
mod draw;
mod settings;
use super::{control, dashboard_action, device, model, Action, AppResult, Session, Setting};
use crate::fan::Target;
use gtk::{
    glib,
    prelude::*,
    Box as Row, Button, DrawingArea, Label,
    Orientation::{Horizontal, Vertical},
};
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Sample {
    model: String,
    state: Value,
    rpm: Value,
    settings: Option<Value>,
}

enum Update {
    Panel(Sample),
    Device(Value),
    Fan(String),
    Verified,
}

type Reading = (AppResult<Update>, Option<String>);

fn run_job(hw: &mut Dashboard, action: Option<Action>, config: bool, verify: bool) -> Reading {
    if verify {
        return match hw.verify_due() {
            Ok(()) => (Ok(Update::Verified), None),
            Err(e) => (read(hw, true).map(Update::Panel), Some(e)),
        };
    }
    let mut notice = None;
    if let Some(a) = action {
        let result = match &a {
            Action::Device(key, op) if model::basic_model().is_some() => match hw.device(key, op) {
                Ok(row) => return (Ok(Update::Device(row)), None),
                Err(e) => Err(e),
            },
            Action::Change(Setting::Fan, target) if model::basic_model().is_some() => {
                match hw.fan(target) {
                    Ok(()) => return (Ok(Update::Fan(target.clone())), None),
                    Err(e) => Err(e),
                }
            }
            _ => dashboard_action(&a).map(|v| {
                if matches!(a, Action::Custom(_)) {
                    hw.cancel_fan();
                }
                if !matches!(a, Action::Device(..)) {
                    notice = Some(crate::render(&a, &v));
                }
            }),
        };
        if let Err(e) = result {
            notice = Some(e);
        }
    }
    (read(hw, config).map(Update::Panel), notice)
}

fn read(hw: &mut Dashboard, settings: bool) -> AppResult<Sample> {
    let mut options = None;
    let (name, mut state, rpm) = if let Some(name) = model::basic_model() {
        let mut v = hw.read(settings)?;
        if settings {
            options = Some(v["deviceSettings"].take());
        }
        let speeds = v["rpm"].take();
        (name, v, speeds)
    } else {
        let name = model::require_profile()?.model;
        let mut session = Session::open()?;
        let v = control::status(&mut session)?;
        if settings {
            options = Some(device::read_all(&mut session, None));
        }
        let speeds = control::rpm(&mut session).unwrap_or_default();
        (name, v, speeds)
    };
    if state["basicModes"].is_null() {
        state["basicModes"] = json!(control::MODES
            .iter()
            .filter(|(code, _)| control::available(state["power"].as_str().unwrap_or(""), *code))
            .map(|(_, name)| name)
            .collect::<Vec<_>>());
    }
    Ok(Sample {
        model: name.into(),
        state,
        rpm,
        settings: options,
    })
}

fn preview() -> Sample {
    Sample {
        model: tr("Preview • simulated data", "Prévia • dados simulados").into(),
        state: json!({"power":"ac","mode":"balanced","fan":"auto","temperaturesC":{"cpu":50,"gpu":40}}),
        rpm: json!({"cpu":2323,"gpu":2059}),
        settings: Some(
            json!({"battery-limit":{"enabled":true},"usb-charging":{"enabled":false},"backlight-timeout":{"enabled":true}}),
        ),
    }
}

impl Sample {
    fn simulate(&mut self, action: Action) {
        match action {
            Action::Change(Setting::Mode, mode) => self.state["mode"] = json!(mode),
            Action::Change(Setting::Fan, fan) => {
                self.rpm = if fan == "max" {
                    json!({"cpu":6800,"gpu":6500})
                } else {
                    preview().rpm
                };
                self.state["fan"] = json!(fan);
                self.state["fanManual"] = json!([false, false]);
            }
            Action::Custom(targets) => {
                self.state["fan"] = json!("custom");
                self.state["fanManual"] = json!(targets.map(|t| t != Target::Auto));
                for (k, t) in ["cpu", "gpu"].into_iter().zip(targets) {
                    match t {
                        Target::Auto => self.rpm[k] = preview().rpm[k].clone(),
                        Target::Rpm(v) => self.rpm[k] = json!(v),
                        Target::Hold => {}
                    }
                }
            }
            Action::Device(key, op) => {
                if let Some(values) = &mut self.settings {
                    values[key]["enabled"] = json!(op == "on");
                }
            }
            _ => {}
        }
    }
}

fn label(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.add_css_class(class);
    l
}
fn panel(parent: &Row, title: &str) -> Row {
    let frame = Row::new(Vertical, 0);
    frame.add_css_class("panel");
    let head = label("", "heading");
    head.set_markup(&format!("<span foreground='#ff6624'>◢</span>  {title}"));
    head.set_xalign(0.);
    frame.append(&head);
    let body = Row::new(Vertical, 12);
    body.add_css_class("inside");
    frame.append(&body);
    parent.append(&frame);
    body
}
fn active(b: &Button, on: bool) {
    if on {
        b.add_css_class("active")
    } else {
        b.remove_css_class("active")
    }
}
fn segments(parent: &Row) -> Row {
    let bar = Row::new(Horizontal, 4);
    bar.set_homogeneous(true);
    bar.add_css_class("segments");
    parent.append(&bar);
    bar
}

type Queue = Rc<RefCell<Option<Action>>>;
fn button(bar: &Row, text: &str, queue: &Queue, action: impl Fn() -> Action + 'static) -> Button {
    let b = Button::with_label(text);
    let q = queue.clone();
    b.connect_clicked(move |_| {
        if q.borrow().is_none() {
            q.replace(Some(action()));
        }
    });
    bar.append(&b);
    b
}
fn visible_mode(state: &Value, id: &str) -> bool {
    control::MODES.iter().any(|&(code, name)| {
        name == id && control::available(state["power"].as_str().unwrap_or_default(), code)
    }) && state["basicModes"]
        .as_array()
        .is_none_or(|list| list.iter().any(|v| v == id))
}

struct FanControl {
    row: Row,
    lock: Button,
    slider: gtk::Scale,
    value: Label,
}
impl FanControl {
    fn new(card: &Row) -> Self {
        let row = Row::new(Horizontal, 4);
        row.add_css_class("fan-controls");
        row.set_visible(false);
        card.append(&row);
        let lock = Button::with_label("Auto");
        lock.set_tooltip_text(Some(tr(
            "Switch only this fan between Auto and its RPM target.",
            "Alternar somente esta ventoinha entre Auto e a meta de RPM.",
        )));
        row.append(&lock);
        let slider = gtk::Scale::with_range(Horizontal, 1., 8., 1.);
        slider.set_hexpand(true);
        slider.set_round_digits(0);
        row.append(&slider);
        let value = label("Auto", "small");
        value.set_width_chars(5);
        row.append(&value);
        let display = value.clone();
        slider.connect_value_changed(move |s| {
            if s.is_sensitive() {
                display.set_text(&format!("{:.0}", s.value() * 1000.));
            }
        });
        Self {
            row,
            lock,
            slider,
            value,
        }
    }
    fn enable(&self, on: bool) {
        active(&self.lock, !on);
        self.slider.set_sensitive(on);
        self.value.set_text(&self.target().to_string());
    }
    fn target(&self) -> u64 {
        self.slider.value().round() as u64 * 1000
    }
}

struct Editor {
    fans: [FanControl; 2],
    due: Cell<Option<Instant>>,
    dragging: Cell<bool>,
    message: Label,
    open: Cell<bool>,
    running: Cell<[bool; 2]>,
    dirty: Cell<[bool; 2]>,
}
impl Editor {
    fn show(&self, on: bool) {
        self.open.set(on);
        self.due.set(None);
        self.dragging.set(false);
        self.dirty.set([false; 2]);
        for (fan, manual) in self.fans.iter().zip(self.running.get()) {
            fan.row.set_visible(on);
            fan.enable(on && manual);
        }
        if on {
            self.hint();
        }
    }
    fn hint(&self) {
        self.message.set_text(match self.running.get() {
            [false, false] => tr(
                "Turn off Auto to apply the selected fan's RPM target.",
                "Desative Auto para aplicar as RPM da ventoinha escolhida.",
            ),
            [true, false] => tr("CPU manual • GPU automatic", "CPU manual • GPU automática"),
            [false, true] => tr("CPU automatic • GPU manual", "CPU automática • GPU manual"),
            [true, true] => tr(
                "Both fans manual • Turn on Auto to restore firmware control.",
                "CPU e GPU manuais • Ative Auto para devolver o canal ao firmware.",
            ),
        });
    }
    fn targets(&self, toggle: Option<usize>) -> Action {
        let running = self.running.get();
        let dirty = self.dirty.replace([false; 2]);
        let pair = std::array::from_fn(|i| {
            let switching = toggle == Some(i);
            let manual = if switching { !running[i] } else { running[i] };
            if !manual {
                Target::Auto
            } else if switching || dirty[i] {
                Target::Rpm(self.fans[i].target())
            } else {
                Target::Hold
            }
        });
        if pair == [Target::Auto; 2] {
            Action::Change(Setting::Fan, "auto".into())
        } else {
            Action::Custom(pair)
        }
    }
    fn toggle(&self, index: usize, q: &Queue) {
        if !self.open.get() || q.borrow().is_some() {
            return;
        }
        self.due.set(None);
        q.replace(Some(self.targets(Some(index))));
    }
    fn flush(&self, q: &Queue, now: Instant) {
        if self.open.get()
            && self.running.get().contains(&true)
            && !self.dragging.get()
            && self.due.get().is_some_and(|deadline| now >= deadline)
            && q.borrow().is_none()
        {
            self.due.set(None);
            q.replace(Some(self.targets(None)));
        }
    }
}
struct Meter {
    card: Row,
    rpm: Rc<Cell<u64>>,
    number: Label,
    temp: Label,
    plot: DrawingArea,
    history: Rc<RefCell<VecDeque<Option<u64>>>>,
}
impl Meter {
    fn new(fans: &Row, monitor: &Row, name: &str) -> Self {
        let card = Row::new(Vertical, 4);
        card.add_css_class("card");
        card.set_vexpand(true);
        fans.append(&card);
        card.append(&label(
            tr(&format!("{name} FAN"), &format!("VENTOINHA {name}")),
            "small",
        ));
        let face = gtk::Overlay::new();
        card.append(&face);
        let area = DrawingArea::new();
        area.set_content_height(145);
        area.set_vexpand(true);
        face.set_child(Some(&area));
        let center = Row::new(Vertical, 0);
        center.set_valign(gtk::Align::Center);
        let number = label("—", "rpm");
        center.append(&number);
        center.append(&label("RPM", "small"));
        face.add_overlay(&center);
        let rpm = Rc::new(Cell::new(0u64));
        let speed = rpm.clone();
        let phase = Rc::new(Cell::new(0.0));
        let angle = phase.clone();
        area.set_draw_func(move |_, ctx, w, h| {
            let _ = draw::rotor(ctx, w, h, angle.get(), speed.get());
        });
        let speed = rpm.clone();
        glib::timeout_add_local(
            Duration::from_millis(65),
            glib::clone!(
                #[weak]
                area,
                #[upgrade_or]
                glib::ControlFlow::Break,
                move || {
                    if !cfg!(test)
                        && area.is_mapped()
                        && speed.get() > 0
                        && area.settings().is_gtk_enable_animations()
                    {
                        phase.set(
                            (phase.get() + speed.get() as f64 / 24000.) % std::f64::consts::TAU,
                        );
                        area.queue_draw();
                    }
                    glib::ControlFlow::Continue
                }
            ),
        );
        let chart = Row::new(Vertical, 6);
        chart.add_css_class("card");
        chart.set_vexpand(true);
        let title = label(name, "small");
        title.set_xalign(0.);
        chart.append(&title);
        let temp = label("—", "temp");
        temp.set_xalign(0.);
        chart.append(&temp);
        let plot = DrawingArea::new();
        plot.set_content_height(115);
        plot.set_vexpand(true);
        plot.add_css_class("plot");
        chart.append(&plot);
        monitor.append(&chart);
        let history = Rc::new(RefCell::new(VecDeque::new()));
        let data = history.clone();
        plot.set_draw_func(move |_, ctx, w, h| {
            let _ = draw::graph(ctx, w, h, &data.borrow());
        });
        Self {
            card,
            rpm,
            number,
            temp,
            plot,
            history,
        }
    }
    fn update(&self, r: Option<u64>, t: Option<u64>) {
        self.rpm.set(r.unwrap_or_default());
        self.number
            .set_text(&r.map_or("—".into(), |v| v.to_string()));
        self.temp
            .set_text(&t.map_or("—".into(), |v| format!("{v}°C")));
        let mut data = self.history.borrow_mut();
        if data.len() == 120 {
            data.pop_front();
        }
        data.push_back(t);
        self.plot.queue_draw();
    }
}

pub fn run(demo: bool) -> AppResult<()> {
    gtk::init().map_err(|e| e.to_string())?;
    let css = gtk::CssProvider::new();
    css.load_from_data(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().ok_or("Display unavailable")?,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let window = gtk::Window::builder()
        .title("NitroSense")
        .default_width(1100)
        .default_height(700)
        .resizable(false)
        .build();
    window.add_css_class("sense");
    let header = gtk::HeaderBar::new();
    header.set_decoration_layout(Some(":minimize,close"));
    let brand = Row::new(Vertical, 0);
    let logo = label("", "logo");
    logo.set_markup("Nitro<span foreground='#ff6624'>Sense</span>");
    logo.set_xalign(0.);
    brand.append(&logo);
    let subtitle = label(tr("Connecting…", "Conectando…"), "muted");
    subtitle.set_xalign(0.);
    brand.append(&subtitle);
    header.pack_start(&brand);
    header.set_title_widget(Some(&Label::new(None)));
    window.set_titlebar(Some(&header));
    let queue = Queue::default();
    let content = Row::new(Horizontal, 12);
    content.add_css_class("content");
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&content));
    window.set_child(Some(&overlay));
    let mut drawer = settings::Drawer::new(&header, &overlay, &content, &queue);
    let left = Row::new(Vertical, 12);
    left.set_size_request(510, -1);
    left.set_hexpand(true);
    content.append(&left);
    let body = panel(&left, tr("FAN CONTROL", "CONTROLE DAS VENTOINHAS"));
    body.set_vexpand(true);
    let fanbar = segments(&body);
    let auto = button(&fanbar, tr("Automatic", "Automático"), &queue, || {
        Action::Change(Setting::Fan, "auto".into())
    });
    let max = button(&fanbar, tr("Max", "Máximo"), &queue, || {
        Action::Change(Setting::Fan, "max".into())
    });
    let custom = Button::with_label("Manual");
    fanbar.append(&custom);
    let fans = Row::new(Horizontal, 12);
    fans.set_homogeneous(true);
    fans.set_vexpand(true);
    body.append(&fans);
    let footer = Row::new(Horizontal, 6);
    let message = label(tr("Reading hardware…", "Lendo o hardware…"), "muted");
    message.set_xalign(0.);
    message.set_hexpand(true);
    message.set_ellipsize(gtk::pango::EllipsizeMode::End);
    message.connect_label_notify(|l| l.set_tooltip_text(Some(&l.label())));
    footer.append(&message);
    body.append(&footer);
    let plan = panel(&left, tr("POWER PLAN", "PLANO DE ENERGIA"));
    let supply = segments(&plan);
    let sources = [tr("AC", "Tomada"), tr("Battery", "Bateria")].map(|n| {
        let b = Button::with_label(n);
        b.set_can_target(false);
        b.set_focusable(false);
        supply.append(&b);
        b
    });
    let modes = Row::new(Horizontal, 6);
    modes.set_homogeneous(true);
    plan.append(&modes);
    let buttons = [
        ("Eco", "eco"),
        (tr("Quiet", "Silencioso"), "quiet"),
        (tr("Balanced", "Equilibrado"), "balanced"),
        (tr("Performance", "Desempenho"), "performance"),
    ]
    .map(|(title, id)| {
        let b = button(&modes, title, &queue, move || {
            Action::Change(Setting::Mode, id.into())
        });
        b.set_visible(false);
        (id, b)
    });
    let note = label("—", "muted");
    note.set_xalign(0.);
    plan.append(&note);
    let right = Row::new(Vertical, 0);
    right.set_hexpand(true);
    right.set_size_request(420, -1);
    content.append(&right);
    let monitor = panel(&right, tr("MONITORING", "MONITORAMENTO"));
    monitor.set_vexpand(true);
    let legend = Row::new(Horizontal, 6);
    let key = label(tr("▏ Temperature", "▏ Temperatura"), "warn");
    key.set_hexpand(true);
    key.set_xalign(0.);
    legend.append(&key);
    legend.append(&label(
        tr("Last 120 readings", "Últimas 120 leituras"),
        "muted",
    ));
    monitor.append(&legend);
    let meters = ["CPU", "GPU"].map(|n| Meter::new(&fans, &monitor, n));
    let controls = meters.each_ref().map(|m| FanControl::new(&m.card));
    let editor = Rc::new(Editor {
        fans: controls,
        due: Cell::new(None),
        dragging: Cell::new(false),
        message: message.clone(),
        open: Cell::new(false),
        running: Cell::new([false; 2]),
        dirty: Cell::new([false; 2]),
    });
    editor.show(false);
    for (i, f) in editor.fans.iter().enumerate() {
        let weak = Rc::downgrade(&editor);
        f.slider.connect_value_changed(move |s| {
            if let Some(e) = weak.upgrade() {
                if e.open.get() && e.running.get()[i] && s.is_sensitive() {
                    let mut dirty = e.dirty.get();
                    dirty[i] = true;
                    e.dirty.set(dirty);
                    e.due.set(Some(Instant::now() + Duration::from_millis(150)));
                }
            }
        });
        let events = gtk::EventControllerLegacy::new();
        events.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&editor);
        events.connect_event(move |_, event| {
            use gtk::gdk::EventType;
            if let Some(e) = weak.upgrade() {
                match event.event_type() {
                    EventType::ButtonPress | EventType::TouchBegin => e.dragging.set(true),
                    EventType::ButtonRelease | EventType::TouchEnd => {
                        e.dragging.set(false);
                        if e.due.get().is_some() {
                            e.due.set(Some(Instant::now()));
                        }
                    }
                    EventType::TouchCancel | EventType::GrabBroken => e.dragging.set(false),
                    _ => {}
                }
            }
            glib::Propagation::Proceed
        });
        f.slider.add_controller(events);
        let weak = Rc::downgrade(&editor);
        let q = queue.clone();
        f.lock.connect_clicked(move |_| {
            if let Some(e) = weak.upgrade() {
                e.toggle(i, &q)
            }
        });
    }
    {
        let e = editor.clone();
        let others = [auto.downgrade(), max.downgrade()];
        let q = queue.clone();
        custom.connect_clicked(move |b| {
            if e.open.get() || q.borrow().is_some() {
                return;
            }
            e.show(true);
            if others[1]
                .upgrade()
                .is_some_and(|m| m.has_css_class("active"))
            {
                q.replace(Some(Action::Change(Setting::Fan, "auto".into())));
            }
            for other in others.iter().filter_map(|w| w.upgrade()) {
                active(&other, false);
            }
            active(b, true);
        });
    }
    for b in [&auto, &max] {
        let e = editor.clone();
        let manual = custom.downgrade();
        b.connect_clicked(move |_| {
            e.show(false);
            if let Some(b) = manual.upgrade() {
                active(&b, false);
            }
        });
    }
    #[cfg(test)]
    let handles = (
        queue.clone(),
        editor.clone(),
        custom.clone(),
        auto.clone(),
        max.clone(),
    );
    if demo {
        // Only the explicitly simulated preview starts with populated charts.
        for (meter, base, phase) in [(&meters[0], 50., 0.), (&meters[1], 40., 1.5)] {
            meter.history.borrow_mut().extend((0..119).map(|i| {
                let x = i as f64 + phase;
                Some(
                    (base
                        + 3. * (x / 8.).sin()
                        + (x * 1.7).cos()
                        + 10. * (x / 15.).sin().max(0.).powi(8))
                    .round() as u64,
                )
            }));
        }
    }

    left.set_sensitive(false);
    let main_loop = glib::MainLoop::new(None, false);
    let exit = main_loop.clone();
    let writing = Rc::new(Cell::new(false));
    let pending = writing.clone();
    let closing = Rc::new(Cell::new(false));
    let requested = closing.clone();
    let finish = window.downgrade();
    window.connect_close_request(move |_| {
        if pending.get() {
            requested.set(true);
            return glib::Propagation::Stop;
        }
        exit.quit();
        glib::Propagation::Proceed
    });
    let mut hw = Dashboard::default();
    let mut job: Option<thread::JoinHandle<(Dashboard, Reading)>> = None;
    let mut simulated = demo.then(preview);
    let mut next = Instant::now();
    let mut refresh_settings = Instant::now();
    let mut supply_seen = Value::Null;
    #[cfg(test)]
    let test_drawer = demo.then(|| drawer.test_handles());
    let timer = glib::timeout_add_local(Duration::from_millis(50), move || {
        if job.as_ref().is_some_and(|j| j.is_finished()) {
            let (worker, (result, notice)) = job.take().unwrap().join().unwrap_or_else(|_| {
                (
                    Dashboard::default(),
                    (
                        Err(tr("Hardware read failed", "Falha na leitura do hardware").into()),
                        None,
                    ),
                )
            });
            hw = worker;
            writing.set(hw.pending());
            // A close request must neither drop a pending safety check nor
            // require a second click. Keep the window open on failure.
            if result.is_err() || notice.is_some() {
                closing.set(false);
            }
            if closing.get() && !hw.pending() && queue.borrow().is_none() {
                if let Some(window) = finish.upgrade() {
                    window.close();
                }
                return glib::ControlFlow::Continue;
            }
            match result {
                Err(e) => {
                    next = Instant::now() + Duration::from_secs(3);
                    editor.show(false);
                    drawer.failed(&e);
                    refresh_settings = Instant::now();
                    queue.take();
                    subtitle.set_text(tr("Hardware unavailable", "Hardware indisponível"));
                    message.set_text(&e);
                    left.set_sensitive(false);

                    note.set_text(tr(
                        "Run as administrator on a supported laptop.",
                        "Abra o terminal como administrador em um modelo compatível.",
                    ));
                    for m in &meters {
                        m.update(None, None);
                    }
                }
                Ok(Update::Verified) => {}
                Ok(Update::Fan(target)) => {
                    left.set_sensitive(true);
                    editor.running.set([false; 2]);
                    if target == "max" {
                        editor.show(false);
                    }
                    let manual = editor.open.get();
                    active(&auto, !manual && target == "auto");
                    active(&max, !manual && target == "max");
                    active(&custom, manual);
                    if manual {
                        editor.show(true);
                    } else {
                        message.set_text(if target == "auto" {
                            tr(
                                "Firmware controls both fans.",
                                "O firmware controla as ventoinhas da CPU e GPU.",
                            )
                        } else {
                            tr("Maximum requested.", "Velocidade máxima solicitada.")
                        });
                    }
                }
                Ok(Update::Device(row)) => {
                    left.set_sensitive(true);
                    message.set_text("");
                    drawer.updated(&row);
                }
                Ok(Update::Panel(sample)) => {
                    next = Instant::now() + Duration::from_secs(3);
                    let Sample {
                        model,
                        state,
                        rpm,
                        settings: values,
                    } = sample;
                    subtitle.set_text(&model);
                    left.set_sensitive(true);
                    for (k, m) in ["cpu", "gpu"].into_iter().zip(&meters) {
                        m.update(rpm[k].as_u64(), state["temperaturesC"][k].as_u64());
                    }
                    for (key, b) in [("auto", &auto), ("max", &max), ("custom", &custom)] {
                        b.set_sensitive(
                            state["basicFans"]
                                .as_array()
                                .is_none_or(|list| list.iter().any(|x| x == key)),
                        );
                    }
                    let valid = ["cpu", "gpu"]
                        .iter()
                        .all(|k| rpm[*k].as_u64().is_some_and(|v| (1..=20000).contains(&v)));
                    if !valid {
                        custom.set_sensitive(false);
                    }
                    let running = [0usize, 1]
                        .map(|i| state["fan"] == "custom" && state["fanManual"][i] == true);
                    let changed = editor.running.replace(running) != running;
                    if !custom.is_sensitive() || supply_seen != state["power"] {
                        if matches!(queue.borrow().as_ref(), Some(Action::Custom(_))) {
                            queue.take();
                        }
                        editor.show(false);
                    } else if editor.open.get() && changed {
                        editor.show(true);
                    }
                    if state["fan"] == "max" && queue.borrow().is_none() {
                        editor.show(false);
                    }
                    supply_seen = state["power"].clone();
                    for (key, b) in [("auto", &auto), ("max", &max), ("custom", &custom)] {
                        active(
                            b,
                            if editor.open.get() {
                                key == "custom"
                            } else {
                                state["fan"] == key
                            },
                        );
                    }
                    if !editor.open.get() && valid {
                        for (k, f) in ["cpu", "gpu"].into_iter().zip(&editor.fans) {
                            f.slider
                                .set_value(rpm[k].as_u64().unwrap().div_ceil(1000).min(8) as f64);
                        }
                    }
                    for (id, b) in &buttons {
                        active(b, state["mode"] == *id);
                        b.set_visible(visible_mode(&state, id));
                    }
                    active(&sources[0], state["power"] == "ac");
                    active(&sources[1], state["power"] == "battery");
                    note.set_text(if demo {
                        tr(
                            "Preview without hardware access",
                            "Prévia sem acesso ao hardware",
                        )
                    } else if state["power"] == "ac" {
                        tr(
                            "Plugged in • preferences by power source",
                            "Na tomada • preferências por fonte de energia",
                        )
                    } else if state["power"] == "battery" {
                        tr(
                            "On battery • preferences by power source",
                            "Na bateria • preferências por fonte de energia",
                        )
                    } else {
                        tr("Unknown power source", "Fonte de energia desconhecida")
                    });
                    if let Some(values) = values {
                        drawer.refresh(&values, demo, notice.as_deref());
                    }
                    if editor.open.get() && notice.is_none() {
                        editor.hint();
                    } else {
                        message.set_text(notice.as_deref().unwrap_or(
                            match state["fan"].as_str() {
                                Some("auto") => tr(
                                    "Firmware controls both fans.",
                                    "O firmware controla as ventoinhas da CPU e GPU.",
                                ),
                                Some("max") => tr(
                                    "Both fans at maximum speed.",
                                    "Ventoinhas em velocidade máxima.",
                                ),
                                Some("custom") => {
                                    tr("Manual fan control.", "Controle manual das ventoinhas.")
                                }
                                _ => tr(
                                    "Waiting for fan readings.",
                                    "Aguardando leitura das ventoinhas.",
                                ),
                            },
                        ));
                    }
                }
            }
        }
        if job.is_none() {
            editor.flush(&queue, Instant::now());
        }
        let verify = hw.due(Instant::now());
        if job.is_none() && (verify || Instant::now() >= next || queue.borrow().is_some()) {
            let action = if verify { None } else { queue.take() };
            let changed = action.is_some();
            if changed {
                writing.set(true);
                left.set_sensitive(false);
                if let Some(a) = &action {
                    drawer.begin(a);
                }
                message.set_text(tr("Applying and verifying…", "Aplicando e verificando…"));
            }
            // Fan commands do not change battery, keyboard or USB settings.
            let fan_action = matches!(
                action,
                Some(Action::Custom(_) | Action::Change(Setting::Fan, _))
            );
            let config = !fan_action && (changed || Instant::now() >= refresh_settings);
            if config && !verify && !matches!(action, Some(Action::Device(..))) {
                refresh_settings = Instant::now() + Duration::from_secs(30);
            }
            let mut worker = std::mem::take(&mut hw);
            if let Some(sample) = &mut simulated {
                if let Some(a) = action {
                    sample.simulate(a);
                }
                let snapshot = sample.clone();
                job = Some(thread::spawn(move || {
                    (worker, (Ok(Update::Panel(snapshot)), None))
                }));
                return glib::ControlFlow::Continue;
            }
            job = Some(thread::spawn(move || {
                let result = run_job(&mut worker, action, config, verify);
                (worker, result)
            }));
        }
        glib::ControlFlow::Continue
    });
    window.present();
    #[cfg(test)]
    if demo {
        let view = window.clone();
        let (q, editor, manual, auto, max) = handles;
        fn hover_buttons(w: &gtk::Widget, on: bool) {
            if w.has_css_class("close") || w.has_css_class("minimize") {
                if on {
                    w.set_state_flags(gtk::StateFlags::PRELIGHT, false);
                } else {
                    w.unset_state_flags(gtk::StateFlags::PRELIGHT);
                }
            }
            let mut node = w.first_child();
            while let Some(c) = node {
                hover_buttons(&c, on);
                node = c.next_sibling();
            }
        }
        let win = view.clone();
        glib::timeout_add_local_once(Duration::from_millis(550), move || {
            hover_buttons(win.upcast_ref(), true);
            manual.emit_clicked();
            let [cpu, gpu] = &editor.fans;
            assert!(!cpu.slider.is_sensitive() && !gpu.slider.is_sensitive());
            glib::timeout_add_local_once(Duration::from_millis(250), move || {
                assert_eq!((win.width(), win.height()), (1100, 700));
                let image = gtk::WidgetPaintable::new(Some(&win));
                let snap = gtk::Snapshot::new();
                image.snapshot(&snap, win.width() as f64, win.height() as f64);
                win.renderer()
                    .unwrap()
                    .render_texture(&snap.to_node().unwrap(), None)
                    .save_to_png("target/manual-preview.png")
                    .unwrap();
                hover_buttons(win.upcast_ref(), false);
                let [cpu, gpu] = &editor.fans;
                cpu.lock.emit_clicked();
                use Target::*;
                assert_eq!(q.take(), Some(Action::Custom([Rpm(3000), Auto])));
                editor.running.set([true, false]);
                editor.show(true);
                assert!(cpu.slider.is_sensitive() && !gpu.slider.is_sensitive());
                cpu.slider.set_value(4.);
                editor.dragging.set(true);
                let later = Instant::now() + Duration::from_secs(1);
                editor.flush(&q, later);
                assert!(q.borrow().is_none());
                editor.dragging.set(false);
                editor.flush(&q, later);
                assert_eq!(q.take(), Some(Action::Custom([Rpm(4000), Auto])));
                gpu.lock.emit_clicked();
                assert_eq!(q.take(), Some(Action::Custom([Hold, Rpm(3000)])));
                editor.running.set([true, true]);
                editor.show(true);
                cpu.lock.emit_clicked();
                assert_eq!(q.take(), Some(Action::Custom([Auto, Hold])));
                editor.running.set([false, true]);
                editor.show(true);
                assert!(!cpu.slider.is_sensitive() && gpu.slider.is_sensitive());
                gpu.lock.emit_clicked();
                assert!(matches!(q.take(),Some(Action::Change(Setting::Fan,v)) if v=="auto"));
                editor.running.set([false, false]);
                max.emit_clicked();
                assert!(editor.fans.iter().all(|f| !f.row.is_visible()));
                glib::timeout_add_local_once(Duration::from_millis(350), move || {
                    manual.emit_clicked();
                    auto.emit_clicked();
                    assert!(!editor.open.get());
                });
            });
        });
        glib::timeout_add_local_once(Duration::from_millis(1500), move || {
            let image = gtk::WidgetPaintable::new(Some(&view));
            let snapshot = gtk::Snapshot::new();
            image.snapshot(&snapshot, view.width() as f64, view.height() as f64);
            if let (Some(node), Some(renderer)) = (snapshot.to_node(), view.renderer()) {
                let texture = renderer.render_texture(&node, None);
                let _ = texture.save_to_png("target/nitrosense-preview.png");
            }
            let (gear, panel, toggle) = test_drawer.unwrap();
            gear.emit_clicked();
            let opened = panel.is_visible() && !content.is_sensitive();
            gear.emit_clicked();
            let closed = !panel.is_visible() && content.is_sensitive();
            gear.emit_clicked();
            toggle.emit_clicked();
            let window = view.clone();
            glib::timeout_add_local_once(Duration::from_millis(800), move || {
                if opened
                    && closed
                    && panel.is_visible()
                    && toggle.label().as_deref() == Some(tr("Off", "Desligado"))
                    && toggle.is_sensitive()
                {
                    let paint = gtk::WidgetPaintable::new(Some(&panel));
                    let shot = gtk::Snapshot::new();
                    paint.snapshot(&shot, panel.width() as f64, panel.height() as f64);
                    if let (Some(node), Some(renderer)) = (shot.to_node(), window.renderer()) {
                        let _ = renderer
                            .render_texture(&node, None)
                            .save_to_png("target/settings-preview.png");
                    }
                }
                window.close();
            });
        });
    }
    main_loop.run();
    timer.remove();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "opens GTK on an interactive desktop"]
    fn render_preview() {
        let start = std::time::SystemTime::now();
        run(true).unwrap();
        let content = Row::new(Horizontal, 0);
        let mut drawer = settings::Drawer::new(
            &gtk::HeaderBar::new(),
            &gtk::Overlay::new(),
            &content,
            &Queue::default(),
        );
        let (gear, panel, battery) = drawer.test_handles();
        gear.emit_clicked();
        drawer.refresh(
            &json!({"battery-limit":{"enabled":false},"usb-charging":{"enabled":false}}),
            false,
            None,
        );
        drawer.begin(&Action::Device("battery-limit".into(), "on".into()));
        drawer.updated(&json!({"setting":"battery-limit","enabled":true}));
        assert!(battery.is_sensitive() && battery.has_css_class("active"));
        drawer.updated(&json!({"setting":"usb-charging","enabled":true}));
        assert!(battery.is_sensitive() && battery.has_css_class("active"));
        drawer.failed("Falha simulada");
        assert!(gear.is_sensitive());
        gear.emit_clicked();
        assert!(!panel.is_visible() && content.is_sensitive());
        let image = std::fs::metadata("target/nitrosense-preview.png").unwrap();
        let settings = std::fs::metadata("target/settings-preview.png").unwrap();
        assert!(settings.modified().unwrap() >= start);
        assert!(image.modified().unwrap() >= start && image.len() > 1000);
    }
    #[test]
    fn profiles_follow_source_and_model() {
        let visible = |state: Value| {
            control::MODES
                .iter()
                .filter_map(|&(_, id)| visible_mode(&state, id).then_some(id))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            visible(json!({"power":"ac"})),
            ["quiet", "balanced", "performance"]
        );
        assert_eq!(visible(json!({"power":"battery"})), ["balanced", "eco"]);
        assert_eq!(
            visible(json!({"power":"ac","basicModes":["eco","balanced"]})),
            ["balanced"]
        );
        assert!(visible(json!({})).is_empty());
    }
    #[test]
    fn preview_keeps_cpu_gpu_targets_separate() {
        let mut sample = preview();
        sample.simulate(Action::Custom([4000, 5000].map(Target::Rpm)));
        assert_eq!(sample.rpm, json!({"cpu":4000,"gpu":5000}));
        assert_eq!(sample.state["fan"], "custom");
        sample.simulate(Action::Change(Setting::Fan, "auto".into()));
        assert_eq!(sample.rpm, preview().rpm);
    }

    #[test]
    fn simulated_settings_do_not_persist() {
        let mut sample = preview();
        sample.simulate(Action::Device("usb-charging".into(), "on".into()));
        assert_eq!(sample.settings.unwrap()["usb-charging"]["enabled"], true);
        assert_eq!(
            preview().settings.unwrap()["usb-charging"]["enabled"],
            false
        );
    }
}
