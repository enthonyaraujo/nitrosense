// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows dashboard based on PNSense 0.3.0. Only the GTK thread owns widgets.
mod draw;
mod settings;
use super::{control, dashboard_action, device, model, Action, AppResult, Session, Setting};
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

fn read(settings: bool) -> AppResult<Sample> {
    let (name, mut state, rpm) = if let Some(name) = model::basic_model() {
        let mut v = crate::v15::check()?;
        let speeds = v["rpm"].take();
        (name, v, speeds)
    } else {
        let name = model::require_profile()?.model;
        let mut session = Session::open()?;
        let v = control::status(&mut session)?;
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
        settings: settings.then(device::settings),
    })
}

fn preview() -> Sample {
    Sample {
        model: "Prévia • dados simulados".into(),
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
            }
            Action::Custom([crate::fan::Target::Rpm(cpu), crate::fan::Target::Rpm(gpu)]) => {
                self.state["fan"] = json!("custom");
                self.rpm = json!({"cpu":cpu,"gpu":gpu});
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
    head.set_markup(&format!("<span foreground='#ffffff'>◢</span>  {title}"));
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
struct Meter {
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
        card.append(&label(&format!("VENTOINHA {name}"), "small"));
        let face = gtk::Overlay::new();
        card.append(&face);
        let area = DrawingArea::new();
        area.set_content_height(165);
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
                    if area.is_mapped()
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
    logo.set_markup("Nitro<span foreground='#bcbcbc'>Sense</span>");
    logo.set_xalign(0.);
    brand.append(&logo);
    let subtitle = label("Conectando…", "muted");
    subtitle.set_xalign(0.);
    brand.append(&subtitle);
    header.pack_start(&brand);
    header.set_title_widget(Some(&Label::new(None)));
    window.set_titlebar(Some(&header));
    let queue = Queue::default();
    let content = Row::new(Horizontal, 12);
    content.add_css_class("content");
    let scroll = gtk::ScrolledWindow::builder().child(&content).build();
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scroll));
    window.set_child(Some(&overlay));
    let mut drawer = settings::Drawer::new(&header, &overlay, &scroll, &queue);
    let left = Row::new(Vertical, 12);
    left.set_size_request(510, -1);
    left.set_hexpand(true);
    content.append(&left);
    let body = panel(&left, "CONTROLE DAS VENTOINHAS");
    body.set_vexpand(true);
    let fanbar = segments(&body);
    let auto = button(&fanbar, "Automático", &queue, || {
        Action::Change(Setting::Fan, "auto".into())
    });
    let max = button(&fanbar, "Máximo", &queue, || {
        Action::Change(Setting::Fan, "max".into())
    });
    let custom = Button::with_label("Manual");
    fanbar.append(&custom);
    let fans = Row::new(Horizontal, 12);
    fans.set_homogeneous(true);
    fans.set_vexpand(true);
    body.append(&fans);
    let manual = Row::new(Horizontal, 10);
    let sliders = ["CPU", "GPU"].map(|name| {
        let col = Row::new(Vertical, 0);
        col.set_hexpand(true);
        col.append(&label(name, "small"));
        let scale = gtk::Scale::with_range(Horizontal, 1., 8., 1.);
        scale.set_digits(0);
        scale.set_draw_value(true);
        scale.set_value(3.);
        scale.set_round_digits(0);
        scale.set_format_value_func(|_, v| format!("{v:.0}000 RPM"));
        col.append(&scale);
        manual.append(&col);
        scale
    });
    let targets = sliders.clone();
    button(&manual, "Aplicar", &queue, move || {
        Action::Custom(targets.each_ref().map(|s| s.value().round() as u64 * 1000).map(crate::fan::Target::Rpm))
    });
    manual.set_visible(false);
    body.append(&manual);
    let edit = manual.clone();
    custom.connect_clicked(move |_| edit.set_visible(!edit.is_visible()));
    let message = label("Lendo o hardware…", "muted");
    message.set_xalign(0.);
    message.set_wrap(true);
    message.set_max_width_chars(60);
    body.append(&message);
    let plan = panel(&left, "PLANO DE ENERGIA");
    let supply = segments(&plan);
    let sources = ["Tomada", "Bateria"].map(|n| {
        let b = Button::with_label(n);
        b.set_can_target(false);
        b.set_focusable(false);
        supply.append(&b);
        b
    });
    let modes = Row::new(Vertical, 6);
    plan.append(&modes);
    let mut buttons = vec![];
    for pair in [
        [("Eco", "eco"), ("Silencioso", "quiet")],
        [("Equilibrado", "balanced"), ("Desempenho", "performance")],
    ] {
        let row = Row::new(Horizontal, 6);
        row.set_homogeneous(true);
        modes.append(&row);
        for (title, id) in pair {
            let b = button(&row, title, &queue, move || {
                Action::Change(Setting::Mode, id.into())
            });
            buttons.push((id, b));
        }
    }
    let note = label("—", "muted");
    note.set_xalign(0.);
    plan.append(&note);
    let right = Row::new(Vertical, 0);
    right.set_hexpand(true);
    right.set_size_request(420, -1);
    content.append(&right);
    let monitor = panel(&right, "MONITORAMENTO");
    monitor.set_vexpand(true);
    let legend = Row::new(Horizontal, 6);
    let key = label("▏ Temperatura", "warn");
    key.set_hexpand(true);
    key.set_xalign(0.);
    legend.append(&key);
    legend.append(&label("Últimas 120 leituras", "muted"));
    monitor.append(&legend);
    let meters = ["CPU", "GPU"].map(|n| Meter::new(&fans, &monitor, n));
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
    window.connect_close_request(move |_| {
        if pending.get() {
            return glib::Propagation::Stop;
        }
        exit.quit();
        glib::Propagation::Proceed
    });
    type Reading = (AppResult<Sample>, Option<String>);
    let mut job: Option<thread::JoinHandle<Reading>> = None;
    let mut simulated = demo.then(preview);
    let mut next = Instant::now();
    let mut refresh_settings = Instant::now();
    let mut initialized = false;
    #[cfg(test)]
    let test_drawer = demo.then(|| drawer.test_handles());
    let timer = glib::timeout_add_local(Duration::from_millis(100), move || {
        if job.as_ref().is_some_and(|j| j.is_finished()) {
            let (result, notice) = job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| (Err("Falha na leitura do hardware".into()), None));
            writing.set(false);
            next = Instant::now() + Duration::from_secs(3);
            match result {
                Err(e) => {
                    drawer.failed(&e);
                    refresh_settings = Instant::now();
                    queue.take();
                    subtitle.set_text("Hardware indisponível");
                    message.set_text(&e);
                    left.set_sensitive(false);

                    note.set_text("Abra o terminal como administrador em um modelo compatível.");
                    for m in &meters {
                        m.update(None, None);
                    }
                }
                Ok(sample) => {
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
                        active(b, state["fan"] == key);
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
                    if !custom.is_sensitive() {
                        manual.set_visible(false);
                    }
                    if !initialized && valid {
                        for (k, slider) in ["cpu", "gpu"].into_iter().zip(&sliders) {
                            slider.set_value(rpm[k].as_u64().unwrap().div_ceil(1000).min(8) as f64);
                        }
                        initialized = true;
                    }
                    for (id, b) in &buttons {
                        active(b, state["mode"] == *id);
                        b.set_sensitive(
                            demo || state["basicModes"]
                                .as_array()
                                .is_some_and(|v| v.iter().any(|x| x == *id)),
                        );
                    }
                    active(&sources[0], state["power"] == "ac");
                    active(&sources[1], state["power"] == "battery");
                    note.set_text(if demo {
                        "Prévia sem acesso ao hardware"
                    } else if state["power"] == "ac" {
                        "Na tomada • preferências por fonte de energia"
                    } else if state["power"] == "battery" {
                        "Na bateria • preferências por fonte de energia"
                    } else {
                        "Fonte de energia desconhecida"
                    });
                    if let Some(values) = values {
                        drawer.refresh(&values, demo, notice.as_deref());
                    }
                    message.set_text(notice.as_deref().unwrap_or(match state["fan"].as_str() {
                        Some("auto") => "O firmware controla as ventoinhas da CPU e GPU.",
                        Some("max") => "Ventoinhas em velocidade máxima.",
                        Some("custom") => "Controle manual das ventoinhas.",
                        _ => "Aguardando leitura das ventoinhas.",
                    }));
                }
            }
        }
        if job.is_none() && (Instant::now() >= next || queue.borrow().is_some()) {
            let action = queue.take();
            let changed = action.is_some();
            if changed {
                writing.set(true);
                left.set_sensitive(false);
                if let Some(a) = &action {
                    drawer.begin(a);
                }
                message.set_text("Aplicando e verificando…");
            }
            let config = changed || Instant::now() >= refresh_settings;
            if config {
                refresh_settings = Instant::now() + Duration::from_secs(30);
            }
            if let Some(sample) = &mut simulated {
                if let Some(a) = action {
                    sample.simulate(a);
                }
                let snapshot = sample.clone();
                job = Some(thread::spawn(move || (Ok(snapshot), None)));
                return glib::ControlFlow::Continue;
            }
            job = Some(thread::spawn(move || {
                let notice = action.and_then(|a| match dashboard_action(&a) {
                    Ok(_) if matches!(a, Action::Device(..)) => None,
                    Ok(v) => Some(crate::render(&a, &v)),
                    Err(e) => Some(e),
                });
                (read(config), notice)
            }));
        }
        glib::ControlFlow::Continue
    });
    window.present();
    #[cfg(test)]
    if demo {
        let view = window.clone();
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
            let opened = panel.is_visible() && !scroll.is_sensitive();
            gear.emit_clicked();
            let closed = !panel.is_visible() && scroll.is_sensitive();
            gear.emit_clicked();
            toggle.emit_clicked();
            let window = view.clone();
            glib::timeout_add_local_once(Duration::from_millis(800), move || {
                if opened
                    && closed
                    && panel.is_visible()
                    && toggle.label().as_deref() == Some("Desligado")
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
        let scroll = gtk::ScrolledWindow::new();
        let mut drawer = settings::Drawer::new(
            &gtk::HeaderBar::new(),
            &gtk::Overlay::new(),
            &scroll,
            &Queue::default(),
        );
        let (gear, panel, _) = drawer.test_handles();
        gear.emit_clicked();
        drawer.failed("Falha simulada");
        assert!(gear.is_sensitive());
        gear.emit_clicked();
        assert!(!panel.is_visible() && scroll.is_sensitive());
        let image = std::fs::metadata("target/nitrosense-preview.png").unwrap();
        let settings = std::fs::metadata("target/settings-preview.png").unwrap();
        assert!(settings.modified().unwrap() >= start);
        assert!(image.modified().unwrap() >= start && image.len() > 1000);
    }
    #[test]
    fn preview_keeps_cpu_gpu_targets_separate() {
        let mut sample = preview();
        sample.simulate(Action::Custom([4000, 5000].map(crate::fan::Target::Rpm)));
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
