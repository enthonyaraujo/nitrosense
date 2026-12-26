// SPDX-License-Identifier: GPL-3.0-or-later
// Rust port of PNSense's Cairo fan geometry (src/fangauge.c).
use gtk::cairo::{Context, Error, FillRule, RadialGradient};
use std::collections::VecDeque;
use std::f64::consts::{FRAC_PI_2, TAU};

pub fn rotor(c: &Context, w: i32, h: i32, angle: f64, rpm: u64) -> Result<(), Error> {
    let scale = w.min(h) as f64 / 146.;
    c.translate(w as f64 / 2., h as f64 / 2.);
    c.scale(scale, scale);
    let circle = |r| {
        c.new_sub_path();
        c.arc(0., 0., r, 0., TAU);
    };
    let rim = RadialGradient::new(0., 0., 40., 0., 0., 71.);
    rim.add_color_stop_rgb(0., 0.05, 0.05, 0.05);
    rim.add_color_stop_rgb(0.78, 0.08, 0.08, 0.08);
    rim.add_color_stop_rgb(1., 0.17, 0.17, 0.18);
    circle(71.);
    c.set_source(&rim)?;
    c.fill_preserve()?;
    c.set_source_rgb(0.28, 0.28, 0.3);
    c.set_line_width(0.8);
    c.stroke()?;
    c.save()?;
    for _ in 0..48 {
        c.move_to(66., 0.);
        c.line_to(69., 0.);
        c.stroke()?;
        c.rotate(TAU / 48.);
    }
    c.restore()?;
    c.save()?;
    c.set_fill_rule(FillRule::EvenOdd);
    circle(61.5);
    circle(45.5);
    c.clip();
    let metal = RadialGradient::new(0., 0., 45., 0., 0., 62.);
    metal.add_color_stop_rgb(0., 0.14, 0.14, 0.15);
    metal.add_color_stop_rgb(0.286, 0.23, 0.23, 0.27);
    metal.add_color_stop_rgb(1., 0.43, 0.43, 0.47);
    c.rotate(angle);
    for _ in 0..11 {
        c.move_to(43., 2.);
        c.curve_to(53., 1., 57., -11., 58., -21.);
        c.curve_to(62., -17., 63., -13., 62., -9.);
        c.curve_to(58., 3., 52., 11., 43., 12.);
        c.close_path();
        c.set_source(&metal)?;
        c.fill()?;
        c.rotate(TAU / 11.);
    }
    c.restore()?;
    circle(42.);
    c.set_source_rgb(0.105, 0.105, 0.105);
    c.fill_preserve()?;
    c.set_line_width(2.5);
    c.set_source_rgb(0.48, 0.24, 0.13);
    c.stroke()?;
    c.arc(
        0.,
        0.,
        42.,
        -FRAC_PI_2,
        TAU * (rpm as f64 / 8000.).min(1.) - FRAC_PI_2,
    );
    c.set_source_rgb(1., 0.4, 0.14);
    c.stroke()
}

pub fn graph(c: &Context, w: i32, h: i32, history: &VecDeque<Option<u64>>) -> Result<(), Error> {
    let (x, y) = (w as f64 - 34., h as f64 - 20.);
    c.translate(28., 10.);
    c.set_font_size(10.);
    c.set_line_width(1.);
    for i in 0..=4 {
        let a = i as f64 / 4.;
        c.set_source_rgb(0.19, 0.19, 0.19);
        c.move_to(x * a, 0.);
        c.line_to(x * a, y);
        c.move_to(0., y * a);
        c.line_to(x, y * a);
        c.stroke()?;
        if i % 2 == 0 {
            c.set_source_rgb(0.6, 0.6, 0.6);
            c.move_to(-24., a * y + 3.);
            c.show_text(&(100 - i * 25).to_string())?;
        }
    }
    // show_text leaves the current point at the end of the axis label.
    c.new_path();
    c.set_line_width(2.);
    c.set_source_rgb(1., 0.4, 0.14);
    for (i, v) in history.iter().enumerate() {
        if let Some(t) = v {
            let a = x * (120 - history.len() + i) as f64 / 119.;
            let b = y * (1. - (*t as f64 / 100.).min(1.));
            c.line_to(a, b);
            if i + 1 == history.len() {
                c.stroke()?;
                c.arc(a, b, 2.5, 0., TAU);
                c.fill()?;
            }
        } else {
            c.stroke()?;
        }
    }
    c.stroke()
}
