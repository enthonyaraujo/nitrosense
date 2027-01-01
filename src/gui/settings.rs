use super::tr;
// SPDX-License-Identifier: GPL-3.0-or-later
use super::{active, button, device, label, Action, Queue, Row};
use gtk::{
    prelude::*,
    Button, Label,
    Orientation::{Horizontal, Vertical},
};
use serde_json::Value;
use std::{cell::Cell, rc::Rc};

struct OptionRow {
    key: &'static str,
    button: Button,
    spinner: gtk::Spinner,
    enabled: Rc<Cell<bool>>,
}

pub(super) struct Drawer {
    rows: Vec<OptionRow>,
    hardware: Row,
    feedback: Label,
    #[cfg(test)]
    gear: Button,
    pending: Option<(&'static str, bool)>,
    #[cfg(test)]
    panel: gtk::ScrolledWindow,
}

impl Drawer {
    #[cfg(test)]
    pub fn test_handles(&self) -> (Button, gtk::ScrolledWindow, Button) {
        (
            self.gear.clone(),
            self.panel.clone(),
            self.rows[0].button.clone(),
        )
    }
    pub fn new(
        header: &gtk::HeaderBar,
        overlay: &gtk::Overlay,
        content: &Row,
        queue: &Queue,
    ) -> Self {
        let gear = Button::from_icon_name("emblem-system-symbolic");
        gear.set_tooltip_text(Some(tr("Settings", "Configurações")));
        header.pack_end(&gear);

        let panel = gtk::ScrolledWindow::builder()
            .width_request(440)
            .halign(gtk::Align::End)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .visible(false)
            .build();
        panel.add_css_class("drawer");
        let body = Row::new(Vertical, 12);
        body.add_css_class("drawer-body");
        panel.set_child(Some(&body));
        overlay.add_overlay(&panel);
        let title = label(tr("Settings", "Configurações"), "drawer-title");
        title.set_xalign(0.);
        body.append(&title);
        let hardware = Row::new(Vertical, 12);
        body.append(&hardware);
        let opened = panel.clone();
        let background = content.clone();
        gear.connect_clicked(move |button| {
            let show = !opened.is_visible();
            opened.set_visible(show);
            active(button, show);
            background.set_sensitive(!show);
            if show {
                background.add_css_class("behind-drawer");
            } else {
                background.remove_css_class("behind-drawer");
            }
        });
        let mut rows = Vec::new();
        for (name, key) in [
            tr("Battery charge limit (80%)", "Limite de carga (80%)"),
            tr(
                "Turn off keyboard backlight after 30 s",
                "Apagar teclado após 30 s",
            ),
            tr("Power-off USB charging", "Carga USB com o PC desligado"),
        ]
        .into_iter()
        .zip(device::KEYS)
        {
            let row = Row::new(Horizontal, 8);
            let title = Label::new(Some(name));
            title.set_hexpand(true);
            title.set_xalign(0.);
            row.append(&title);
            let spinner = gtk::Spinner::new();
            spinner.set_visible(false);
            row.append(&spinner);
            let enabled = Rc::new(Cell::new(false));
            let value = enabled.clone();
            let b = button(&row, "—", queue, move || {
                Action::Device(key.into(), if value.get() { "off" } else { "on" }.into())
            });
            b.set_sensitive(false);
            hardware.append(&row);
            rows.push(OptionRow {
                key,
                button: b,
                spinner,
                enabled,
            });
        }
        let feedback = label("", "muted");
        feedback.set_wrap(true);
        feedback.set_max_width_chars(44);
        feedback.set_xalign(0.);
        body.append(&feedback);
        Self {
            rows,
            hardware,
            feedback,
            #[cfg(test)]
            gear,
            pending: None,
            #[cfg(test)]
            panel,
        }
    }

    pub fn begin(&mut self, action: &Action) {
        if let Action::Device(key, op) = action {
            if let Some(row) = self.rows.iter().find(|r| r.key == key) {
                self.pending = Some((row.key, op == "on"));
                self.hardware.set_sensitive(false);
                self.feedback.set_text("");
                row.spinner.set_visible(true);
                row.spinner.start();
                row.button.set_label(tr("Applying…", "Aplicando…"));
            }
        }
    }

    pub fn failed(&mut self, error: &str) {
        self.pending = None;
        self.hardware.set_sensitive(false);
        self.feedback.set_text(error);
        for r in &self.rows {
            r.spinner.stop();
            r.spinner.set_visible(false);
            r.button.set_label(tr("Unavailable", "Indisponível"));
            active(&r.button, false);
        }
    }

    pub fn updated(&mut self, row: &Value) {
        let key = crate::label(row, "setting");
        self.refresh(&serde_json::json!({(key): row}), false, None);
    }

    pub fn refresh(&mut self, values: &Value, demo: bool, error: Option<&str>) {
        self.hardware.set_sensitive(true);
        for r in &self.rows {
            let Some(row) = values.get(r.key) else {
                continue;
            };
            let enabled = row["enabled"].as_bool();
            r.enabled.set(enabled.unwrap_or_default());
            r.button.set_label(match enabled {
                Some(true) => tr("On", "Ligado"),
                Some(false) => tr("Off", "Desligado"),
                None => tr("Unavailable", "Indisponível"),
            });
            active(&r.button, r.enabled.get());
            r.button
                .set_sensitive(enabled.is_some() && row["writable"] != false);
            r.spinner.stop();
            r.spinner.set_visible(false);
        }
        if let Some((key, wanted)) = self.pending.take() {
            self.feedback.set_text(error.unwrap_or_else(|| {
                if values[key]["enabled"].as_bool() != Some(wanted) {
                    tr(
                        "Could not verify the change.",
                        "Não foi possível confirmar a alteração.",
                    )
                } else if demo {
                    tr("Simulated change.", "Alteração simulada.")
                } else {
                    tr(
                        "Device confirmed the change.",
                        "Alteração confirmada pelo dispositivo.",
                    )
                }
            }));
        } else {
            self.feedback.set_text(error.unwrap_or(""));
        }
    }
}
