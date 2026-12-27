use super::*;

const BASE: Color = Color::Rgb {
    r: 13,
    g: 13,
    b: 13,
};
const EDGE: Color = Color::Rgb {
    r: 63,
    g: 63,
    b: 66,
};
const ON: Color = Color::Rgb {
    r: 57,
    g: 34,
    b: 22,
};

struct Canvas {
    buf: Vec<u8>,
    x: u16,
    y: u16,
}
impl Canvas {
    fn line(&mut self, x: u16, y: u16, w: u16, fg: Color, bg: Color, text: &str) -> io::Result<()> {
        let s: String = text
            .chars()
            .filter(|c| !c.is_control())
            .take(w as usize)
            .collect();
        queue!(
            self.buf,
            MoveTo(self.x + x, self.y + y),
            Bg(bg),
            Fg(fg),
            Print(format!("{s:<width$}", width = w as usize))
        )
    }
}
const W: u16 = 58;
impl Dashboard {
    pub(super) fn draw(&self) -> io::Result<()> {
        let (width, height) = terminal::size()?;
        let h = height.min(21);
        let mut c = Canvas {
            buf: Vec::new(),
            x: width.saturating_sub(W) / 2,
            y: (height - h) / 2,
        };
        queue!(c.buf, Bg(BASE), Clear(ClearType::All))?;
        if width < 60 || height < 20 {
            c.line(
                0,
                0,
                width.saturating_sub(1),
                ORANGE,
                BASE,
                self.tr("Resize to 60 x 20 or larger. Q quits."),
            )?;
        } else {
            let lang = |pt, en| if self.pt { pt } else { en };
            c.line(0, 0, 5, TEXT, BASE, "Nitro")?;
            c.line(5, 0, 5, ORANGE, BASE, "Sense")?;
            c.line(
                11,
                0,
                47,
                MUTED,
                BASE,
                &format!("{:>47}", self.model.trim_start_matches("Nitro ")),
            )?;
            for (i, title) in [
                lang("Desempenho", "Performance"),
                lang("Dispositivo", "Device"),
            ]
            .into_iter()
            .enumerate()
            {
                let active = self.device_page == (i == 1);
                let text = if active {
                    format!("[ {title} ]")
                } else {
                    format!("  {title}")
                };
                c.line(
                    i as u16 * 17,
                    1,
                    15,
                    if active { ACTIVE } else { MUTED },
                    if active { ON } else { BASE },
                    &text,
                )?;
            }
            for y in [2, h - 4] {
                c.line(0, y, W, EDGE, BASE, &"─".repeat(W as usize))?;
            }
            if self.device_page {
                for (i, key) in device::KEYS.iter().enumerate() {
                    let y = 4 + i as u16 * 4;
                    let row = &self.settings[*key];
                    let enabled = row["enabled"].as_bool();
                    let title = self.tr([
                        "BATTERY CHARGE LIMIT",
                        "KEYBOARD BACKLIGHT",
                        "POWER-OFF USB CHARGING",
                    ][i]);
                    c.line(0, y, W, ORANGE, BASE, title)?;
                    if enabled.is_none() || row["writable"] == false {
                        let note = self.tr(if enabled.is_some() {
                            "read only"
                        } else if self.pages[1].task.is_some() {
                            "loading..."
                        } else {
                            "unavailable"
                        });
                        c.line(36, y, 22, MUTED, BASE, &format!("{note:>22}"))?;
                    }
                    for j in 0..2 {
                        let n = i * 2 + j;
                        let text = self.tr([
                            "On    Limit to 80%",
                            "Off   Allow full charge",
                            "On    Turn off after 30 seconds",
                            "Off   Disable the 30-second timeout",
                            "On    Supply power while off",
                            "Off   Stop power-off charging",
                        ][n]);
                        self.option(
                            &mut c,
                            y + 1 + j as u16,
                            n,
                            text,
                            enabled == Some(j == 0),
                            "",
                        )?;
                    }
                }
            } else {
                let s = &self.state;
                let ac = label(s, "power") == "ac";
                for (i, key) in ["cpu", "gpu"].iter().enumerate() {
                    let (heading, value) = if i == 0 {
                        (
                            lang("Fonte", "Power"),
                            self.tr(if ac { "AC" } else { label(s, "power") }),
                        )
                    } else {
                        (lang("Modo", "Mode"), self.tr(label(s, "mode")))
                    };
                    let y = 3 + i as u16;
                    c.line(
                        0,
                        y,
                        W,
                        TEXT,
                        BASE,
                        &format!(
                            "{}   {:6}  {:>9}       {heading:<7} {value}",
                            key.to_uppercase(),
                            crate::temperature(s, key),
                            speed(&self.speeds, key)
                        ),
                    )?;
                    c.line(6, y, 6, ACTIVE, BASE, &crate::temperature(s, key))?;
                }
                let start = h - 15;
                c.line(
                    0,
                    start,
                    W,
                    ORANGE,
                    BASE,
                    lang("MODO DE DESEMPENHO", "PERFORMANCE MODE"),
                )?;
                let hint = if self.firmware.is_empty() {
                    gpu_hint(s)
                } else {
                    format!("WMI  {}", self.tr(&self.firmware))
                };
                c.line(
                    22,
                    start,
                    36,
                    MUTED,
                    BASE,
                    &format!("{:>36}", self.tr(&hint)),
                )?;
                c.line(
                    0,
                    start + 6,
                    W,
                    ORANGE,
                    BASE,
                    lang("VENTOINHAS", "FAN CONTROL"),
                )?;
                for (i, (kind, name)) in OPTIONS.iter().enumerate() {
                    let note = match *name {
                        "eco" if ac => lang("(só na bateria)", "(battery only)"),
                        "quiet" | "performance" if label(s, "power") == "battery" => {
                            lang("(só na tomada)", "(AC only)")
                        }
                        _ => "",
                    };
                    self.option(
                        &mut c,
                        start + 1 + i as u16 + 2 * u16::from(i >= 4),
                        i,
                        self.tr(name),
                        label(s, kind.key()) == *name,
                        note,
                    )?;
                }
                if self.manual_available() {
                    for (i, key) in ["CPU", "GPU"].iter().enumerate() {
                        let y = start + 9 + i as u16;
                        let manual = self.is_manual(i);
                        let target = self.fan_targets()[i];
                        let pos = ((target / fan::STEP - 1) * 22 / 7) as usize;
                        let slider = format!("{}●{}", "━".repeat(pos), "─".repeat(22 - pos));
                        let text = format!("manual {key}   {slider}    {target:4} RPM");
                        self.option(
                            &mut c,
                            y,
                            6 + i,
                            &text,
                            false,
                            if manual { "*" } else { "" },
                        )?;
                        c.line(
                            18,
                            y,
                            23,
                            if manual || self.selected == 6 + i {
                                ORANGE
                            } else {
                                MUTED
                            },
                            if self.selected == 6 + i { ON } else { BASE },
                            &slider,
                        )?;
                    }
                } else {
                    c.line(
                        0,
                        start + 9,
                        W,
                        MUTED,
                        BASE,
                        self.tr("Manual control requires two positive RPM readings."),
                    )?;
                }
            }
            c.line(
                0,
                h - 3,
                W,
                if self.failed { Color::Red } else { TEXT },
                BASE,
                &self.status_text(),
            )?;
            let controls = if self.custom_selected() {
                lang(
                    "↑↓ selecionar   A Auto   ←→ ajustar   R atualizar",
                    "↑↓ select   A Auto   ←→ adjust   R refresh",
                )
            } else {
                lang(
                    "↑↓ selecionar   Enter aplicar   R atualizar",
                    "↑↓ select       Enter apply     R refresh",
                )
            };
            c.line(0, h - 2, W, TEXT, BASE, controls)?;
            c.line(
                0,
                h - 1,
                W,
                MUTED,
                BASE,
                lang(
                    "Tab aba         W firmware        Q sair",
                    "Tab page        W firmware      Q quit",
                ),
            )?;
        }
        queue!(c.buf, ResetColor)?;
        let mut out = stdout().lock();
        out.write_all(&c.buf)?;
        out.flush()
    }
    fn option(
        &self,
        c: &mut Canvas,
        y: u16,
        i: usize,
        text: &str,
        active: bool,
        note: &str,
    ) -> io::Result<()> {
        let selected = self.selected == i;
        let bg = if selected { ON } else { BASE };
        let fg = if selected {
            ORANGE
        } else if note.is_empty() {
            TEXT
        } else {
            MUTED
        };
        c.line(
            0,
            y,
            W,
            fg,
            bg,
            &format!("{} {}  {text}", if selected { ">" } else { " " }, i + 1),
        )?;
        let note = if active { self.tr("* current") } else { note };
        let len = note.chars().count() as u16;
        if len > 0 {
            c.line(
                W - len,
                y,
                len,
                if active { ACTIVE } else { MUTED },
                bg,
                note,
            )?;
        }
        Ok(())
    }
}
