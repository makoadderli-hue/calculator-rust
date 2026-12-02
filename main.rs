// Скрыть консольное окно в релизной сборке на Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use eframe::egui::{self, Color32, RichText, Stroke};
use engine::{eval, format_f64, format_int, group, AngleMode, EvalCtx};
use serde::{Deserialize, Serialize};

// ───────────────────────── Настройки ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Mode {
    Standard,
    Scientific,
    Programmer,
}

impl Mode {
    const ALL: [Mode; 3] = [Mode::Standard, Mode::Scientific, Mode::Programmer];
    fn label(self) -> &'static str {
        match self {
            Mode::Standard => "Обычный",
            Mode::Scientific => "Инженерный",
            Mode::Programmer => "Программист",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Theme {
    Dark,
    Light,
    Amoled,
    Ocean,
}

impl Theme {
    const ALL: [Theme; 4] = [Theme::Dark, Theme::Light, Theme::Amoled, Theme::Ocean];
    fn label(self) -> &'static str {
        match self {
            Theme::Dark => "Тёмная",
            Theme::Light => "Светлая",
            Theme::Amoled => "AMOLED (чёрная)",
            Theme::Ocean => "Океан",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    theme: Theme,
    accent: [u8; 3],
    zoom: f32,
    key_font: f32,
    display_font: f32,
    key_height: f32,
    fit_height: bool,
    gap: f32,
    radius: f32,
    precision: usize,
    angle: AngleMode,
    always_on_top: bool,
    mode: Mode,
    base: u32,
    show_history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            accent: [0, 120, 212],
            zoom: 1.0,
            key_font: 20.0,
            display_font: 44.0,
            key_height: 52.0,
            fit_height: true,
            gap: 4.0,
            radius: 8.0,
            precision: 12,
            angle: AngleMode::Deg,
            always_on_top: false,
            mode: Mode::Standard,
            base: 10,
            show_history: false,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    settings: Settings,
    history: Vec<(String, String)>,
    memory: f64,
}

// ───────────────────────── Палитра ─────────────────────────

struct Palette {
    bg: Color32,
    panel: Color32,
    digit: Color32,
    func: Color32,
    text: Color32,
    sub: Color32,
    dark: bool,
}

fn palette(t: Theme) -> Palette {
    match t {
        Theme::Dark => Palette {
            bg: Color32::from_rgb(32, 32, 32),
            panel: Color32::from_rgb(43, 43, 43),
            digit: Color32::from_rgb(64, 64, 64),
            func: Color32::from_rgb(50, 50, 50),
            text: Color32::from_rgb(245, 245, 245),
            sub: Color32::from_rgb(160, 160, 160),
            dark: true,
        },
        Theme::Light => Palette {
            bg: Color32::from_rgb(243, 243, 243),
            panel: Color32::from_rgb(252, 252, 252),
            digit: Color32::from_rgb(255, 255, 255),
            func: Color32::from_rgb(232, 232, 232),
            text: Color32::from_rgb(20, 20, 20),
            sub: Color32::from_rgb(100, 100, 100),
            dark: false,
        },
        Theme::Amoled => Palette {
            bg: Color32::from_rgb(0, 0, 0),
            panel: Color32::from_rgb(10, 10, 10),
            digit: Color32::from_rgb(28, 28, 28),
            func: Color32::from_rgb(16, 16, 16),
            text: Color32::from_rgb(240, 240, 240),
            sub: Color32::from_rgb(140, 140, 140),
            dark: true,
        },
        Theme::Ocean => Palette {
            bg: Color32::from_rgb(13, 27, 42),
            panel: Color32::from_rgb(19, 36, 56),
            digit: Color32::from_rgb(38, 58, 84),
            func: Color32::from_rgb(27, 45, 68),
            text: Color32::from_rgb(224, 232, 240),
            sub: Color32::from_rgb(130, 150, 175),
            dark: true,
        },
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn contrast(c: Color32) -> Color32 {
    let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if lum > 150.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

const ACCENT_PRESETS: [[u8; 3]; 6] = [
    [0, 120, 212],
    [16, 163, 127],
    [232, 74, 95],
    [245, 158, 11],
    [139, 92, 246],
    [236, 72, 153],
];

// ───────────────────────── Клавиши ─────────────────────────

#[derive(Clone, Copy)]
enum Act {
    Ins(&'static str),
    Clear,
    Back,
    Equals,
    Negate,
    Wrap(&'static str, &'static str),
    Angle,
    Mem(u8),
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Digit,
    Func,
    Op,
    Equals,
}

#[derive(Clone, Copy)]
struct Key {
    label: &'static str,
    act: Act,
    kind: Kind,
}

fn d(l: &'static str) -> Key {
    Key { label: l, act: Act::Ins(l), kind: Kind::Digit }
}
fn o(l: &'static str, ins: &'static str) -> Key {
    Key { label: l, act: Act::Ins(ins), kind: Kind::Op }
}
fn f(l: &'static str, ins: &'static str) -> Key {
    Key { label: l, act: Act::Ins(ins), kind: Kind::Func }
}
fn a(l: &'static str, act: Act, kind: Kind) -> Key {
    Key { label: l, act, kind }
}

fn layout(mode: Mode) -> Vec<Vec<Key>> {
    let mem = || {
        vec![
            a("MC", Act::Mem(0), Kind::Func),
            a("MR", Act::Mem(1), Kind::Func),
            a("M+", Act::Mem(2), Kind::Func),
            a("M−", Act::Mem(3), Kind::Func),
        ]
    };
    let eq = || a("=", Act::Equals, Kind::Equals);
    match mode {
        Mode::Standard => vec![
            mem(),
            vec![a("C", Act::Clear, Kind::Func), f("(", "("), f(")", ")"), a("←", Act::Back, Kind::Func)],
            vec![a("1/x", Act::Wrap("1/(", ")"), Kind::Func), f("x²", "^2"), f("√", "sqrt("), o("÷", "/")],
            vec![d("7"), d("8"), d("9"), o("×", "*")],
            vec![d("4"), d("5"), d("6"), o("−", "-")],
            vec![d("1"), d("2"), d("3"), o("+", "+")],
            vec![a("±", Act::Negate, Kind::Func), d("0"), d("."), eq()],
        ],
        Mode::Scientific => vec![
            mem(),
            vec![a("DEG", Act::Angle, Kind::Func), f("π", "π"), f("e", "e"), a("C", Act::Clear, Kind::Func), a("←", Act::Back, Kind::Func)],
            vec![f("sin", "sin("), f("cos", "cos("), f("tan", "tan("), f("ln", "ln("), f("log", "log(")],
            vec![f("asin", "asin("), f("acos", "acos("), f("atan", "atan("), f("√", "sqrt("), f("3√", "cbrt(")],
            vec![f("x²", "^2"), f("x^y", "^"), f("n!", "!"), f("(", "("), f(")", ")")],
            vec![d("7"), d("8"), d("9"), o("÷", "/"), o("mod", "%")],
            vec![d("4"), d("5"), d("6"), o("×", "*"), a("1/x", Act::Wrap("1/(", ")"), Kind::Func)],
            vec![d("1"), d("2"), d("3"), o("−", "-"), f("|x|", "abs(")],
            vec![a("±", Act::Negate, Kind::Func), d("0"), d("."), o("+", "+"), eq()],
        ],
        Mode::Programmer => vec![
            vec![a("AC", Act::Clear, Kind::Func), a("←", Act::Back, Kind::Func), f("(", "("), f(")", ")"), o("÷", "/")],
            vec![d("A"), d("7"), d("8"), d("9"), o("×", "*")],
            vec![d("B"), d("4"), d("5"), d("6"), o("−", "-")],
            vec![d("C"), d("1"), d("2"), d("3"), o("+", "+")],
            vec![d("D"), d("E"), d("F"), d("0"), eq()],
            vec![f("AND", "&"), f("OR", "|"), f("XOR", "^"), f("NOT", "~"), o("MOD", "%")],
            vec![f("<<", "<<"), f(">>", ">>"), a("±", Act::Negate, Kind::Func)],
        ],
    }
}

fn balanced(s: &str) -> bool {
    let mut depth = 0i32;
    for c in s.chars() {
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        }
    }
    depth == 0
}

// ───────────────────────── Приложение ─────────────────────────

struct CalcApp {
    s: Settings,
    history: Vec<(String, String)>,
    memory: f64,
    expr: String,
    shown: String,
    fresh: bool,
    error: Option<String>,
    last: f64,
    show_settings: bool,
    applied_top: bool,
    last_zoom: f32,
}

impl CalcApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let saved: Saved = cc
            .storage
            .and_then(|st| eframe::get_value(st, eframe::APP_KEY))
            .unwrap_or_default();
        Self {
            s: saved.settings,
            history: saved.history,
            memory: saved.memory,
            expr: String::new(),
            shown: "0".into(),
            fresh: false,
            error: None,
            last: 0.0,
            show_settings: false,
            applied_top: false,
            last_zoom: 1.0,
        }
    }

    fn prog(&self) -> bool {
        self.s.mode == Mode::Programmer
    }

    fn ectx(&self) -> EvalCtx {
        EvalCtx {
            angle: self.s.angle,
            programmer: self.prog(),
            base: if self.prog() { self.s.base } else { 10 },
            ans: self.last,
        }
    }

    fn fmt(&self, v: f64) -> String {
        if self.prog() {
            format_int(v, self.s.base)
        } else {
            format_f64(v, self.s.precision)
        }
    }

    fn insert(&mut self, t: &str) {
        if self.fresh {
            let c = t.chars().next().unwrap_or(' ');
            if !"+-*/^%&|<>!×÷−".contains(c) {
                self.expr.clear();
            }
            self.fresh = false;
        }
        self.error = None;
        if self.expr.chars().count() < 200 {
            self.expr.push_str(t);
        }
    }

    fn backspace(&mut self) {
        self.error = None;
        if self.fresh {
            self.expr.clear();
            self.fresh = false;
            return;
        }
        if self.expr.ends_with('(') && !self.prog() {
            self.expr.pop();
            while self.expr.chars().last().map_or(false, |c| c.is_alphabetic() && c != 'π') {
                self.expr.pop();
            }
        } else {
            self.expr.pop();
        }
    }

    fn equals(&mut self) {
        if self.expr.trim().is_empty() {
            return;
        }
        match eval(&self.expr, &self.ectx()) {
            Ok(v) => {
                let res = self.fmt(v);
                if res != self.expr {
                    self.history.push((self.expr.clone(), res.clone()));
                    if self.history.len() > 200 {
                        self.history.remove(0);
                    }
                }
                self.last = v;
                self.expr = res;
                self.fresh = true;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn negate(&mut self) {
        let e = self.expr.clone();
        if e.is_empty() {
            return;
        }
        let new = if e.starts_with("-(") && e.ends_with(')') && balanced(&e[2..e.len() - 1]) {
            e[2..e.len() - 1].to_string()
        } else if let Some(r) = e.strip_prefix('-') {
            r.to_string()
        } else {
            format!("-({e})")
        };
        self.expr = new;
        self.fresh = false;
    }

    fn current_value(&self) -> Option<f64> {
        eval(&self.expr, &self.ectx()).ok()
    }

    fn press(&mut self, act: Act) {
        match act {
            Act::Ins(t) => self.insert(t),
            Act::Clear => {
                self.expr.clear();
                self.error = None;
                self.fresh = false;
            }
            Act::Back => self.backspace(),
            Act::Equals => self.equals(),
            Act::Negate => self.negate(),
            Act::Wrap(pre, post) => {
                if !self.expr.is_empty() {
                    self.expr = format!("{pre}{}{post}", self.expr);
                    self.fresh = false;
                    self.error = None;
                }
            }
            Act::Angle => self.s.angle = self.s.angle.next(),
            Act::Mem(op) => match op {
                0 => self.memory = 0.0,
                1 => {
                    let t = self.fmt(self.memory);
                    let t = if self.memory < 0.0 { format!("({t})") } else { t };
                    self.insert(&t);
                }
                2 => self.memory += self.current_value().unwrap_or(0.0),
                _ => self.memory -= self.current_value().unwrap_or(0.0),
            },
        }
    }

    fn key_char(&mut self, c: char) {
        let prog = self.prog();
        match c {
            '0'..='9' | 'a'..='f' | 'A'..='F' if prog => {
                if let Some(dv) = c.to_digit(16) {
                    if dv < self.s.base {
                        self.insert(&c.to_ascii_uppercase().to_string());
                    }
                }
            }
            '0'..='9' => self.insert(&c.to_string()),
            '.' | ',' if !prog => self.insert("."),
            '+' | '-' | '*' | '/' | '(' | ')' | '^' | '%' | '&' | '|' | '~' => {
                self.insert(&c.to_string())
            }
            '!' if !prog => self.insert("!"),
            '<' | '>' if prog => self.insert(&c.to_string()),
            '=' => self.equals(),
            _ => {}
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Text(t) => {
                    for c in t.chars() {
                        self.key_char(c);
                    }
                }
                egui::Event::Paste(t) => {
                    for c in t.chars().filter(|c| !c.is_whitespace()) {
                        self.key_char(c);
                    }
                }
                egui::Event::Copy => ctx.copy_text(self.shown.clone()),
                egui::Event::Key { key, pressed: true, .. } => match key {
                    egui::Key::Enter => self.equals(),
                    egui::Key::Backspace => self.backspace(),
                    egui::Key::Escape | egui::Key::Delete => self.press(Act::Clear),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn set_base(&mut self, b: u32) {
        if b == self.s.base {
            return;
        }
        let v = self.current_value();
        self.s.base = b;
        match v {
            Some(v) => {
                self.expr = format_int(v, b);
                self.fresh = true;
            }
            None => self.expr.clear(),
        }
        self.error = None;
    }

    fn apply_style(&mut self, ctx: &egui::Context) {
        let pal = palette(self.s.theme);
        let acc = Color32::from_rgb(self.s.accent[0], self.s.accent[1], self.s.accent[2]);
        let mut v = if pal.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = pal.bg;
        v.window_fill = pal.panel;
        v.extreme_bg_color = pal.panel;
        v.override_text_color = Some(pal.text);
        v.selection.bg_fill = acc;
        v.selection.stroke = Stroke::new(1.0, contrast(acc));
        v.hyperlink_color = acc;
        ctx.set_visuals(v);

        // Масштаб: подхватываем Ctrl +/- и ползунок из настроек.
        let z = ctx.zoom_factor();
        if (z - self.last_zoom).abs() > 1e-4 {
            self.s.zoom = z;
            self.last_zoom = z;
        } else if (self.s.zoom - z).abs() > 1e-4 {
            ctx.set_zoom_factor(self.s.zoom);
            self.last_zoom = self.s.zoom;
        }

        if self.applied_top != self.s.always_on_top {
            let lvl = if self.s.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(lvl));
            self.applied_top = self.s.always_on_top;
        }
    }
}

fn scaled(base: f32, text: &str, limit: usize) -> f32 {
    let n = text.chars().count();
    if n > limit {
        (base * limit as f32 / n as f32).max(14.0)
    } else {
        base
    }
}

impl eframe::App for CalcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_style(ctx);
        self.handle_input(ctx);

        let pal = palette(self.s.theme);
        let acc = Color32::from_rgb(self.s.accent[0], self.s.accent[1], self.s.accent[2]);
        let op_col = mix(pal.func, acc, 0.25);

        // Предпросмотр результата
        let preview = eval(&self.expr, &self.ectx()).ok();
        if self.expr.is_empty() {
            self.shown = "0".into();
        } else if self.fresh {
            self.shown = self.expr.clone();
        } else if let Some(v) = preview {
            self.shown = self.fmt(v);
        }

        // ── верхняя панель ──
        let mode_before = self.s.mode;
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::new("mode_combo", "")
                    .selected_text(self.s.mode.label())
                    .show_ui(ui, |ui| {
                        for m in Mode::ALL {
                            ui.selectable_value(&mut self.s.mode, m, m.label());
                        }
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Настройки").clicked() {
                        self.show_settings = !self.show_settings;
                    }
                    ui.toggle_value(&mut self.s.show_history, "История");
                });
            });
        });
        if self.s.mode != mode_before {
            self.expr.clear();
            self.error = None;
            self.fresh = false;
        }

        // ── история ──
        if self.s.show_history {
            let mut pick: Option<String> = None;
            let mut clear = false;
            egui::SidePanel::right("history")
                .resizable(true)
                .default_width(190.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("История");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Очистить").clicked() {
                                clear = true;
                            }
                        });
                    });
                    ui.separator();
                    if self.history.is_empty() {
                        ui.label(RichText::new("Пока пусто").color(pal.sub));
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (e, r) in self.history.iter().rev() {
                            ui.label(RichText::new(e).small().color(pal.sub));
                            let resp = ui
                                .add(
                                    egui::Label::new(RichText::new(format!("= {r}")).size(18.0))
                                        .sense(egui::Sense::click()),
                                )
                                .on_hover_text("Нажмите, чтобы вставить результат");
                            if resp.clicked() {
                                pick = Some(r.clone());
                            }
                            ui.separator();
                        }
                    });
                });
            if clear {
                self.history.clear();
            }
            if let Some(r) = pick {
                self.fresh = false;
                self.insert(&r);
            }
        }

        // ── основная область ──
        let mut pressed: Option<Act> = None;
        let mut new_base: Option<u32> = None;
        let prog = self.prog();
        let base = self.s.base;
        let gap = self.s.gap;
        let radius = self.s.radius;
        let key_font = self.s.key_font;
        let angle_label = self.s.angle.label();

        egui::CentralPanel::default().show(ctx, |ui| {
            // дисплей
            egui::Frame::default()
                .fill(pal.panel)
                .rounding(radius)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        let mut tag = String::new();
                        if self.memory != 0.0 {
                            tag.push_str("M  ");
                        }
                        if self.s.mode == Mode::Scientific {
                            tag.push_str(angle_label);
                        }
                        ui.label(RichText::new(tag).small().color(pal.sub));

                        let small = if self.fresh {
                            self.history
                                .last()
                                .map(|h| format!("{} =", h.0))
                                .unwrap_or_default()
                        } else {
                            self.expr.clone()
                        };
                        let sz = scaled(self.s.display_font * 0.42, &small, 28);
                        ui.label(RichText::new(small).size(sz).color(pal.sub));

                        if let Some(err) = &self.error {
                            ui.label(RichText::new(err).size(20.0).color(Color32::from_rgb(230, 80, 80)));
                        } else {
                            let sz = scaled(self.s.display_font, &self.shown, 12);
                            ui.label(RichText::new(&self.shown).size(sz).strong());
                        }
                    });
                });

            // строки HEX / DEC / OCT / BIN
            if prog {
                ui.add_space(gap);
                let val = preview.unwrap_or(self.last);
                let val = if self.expr.is_empty() { 0.0 } else { val };
                for (b, name, grp) in [(16u32, "HEX", 4usize), (10, "DEC", 3), (8, "OCT", 3), (2, "BIN", 4)] {
                    ui.horizontal(|ui| {
                        let r = ui.selectable_label(base == b, RichText::new(name).monospace());
                        ui.label(RichText::new(group(&format_int(val, b), grp)).monospace());
                        if r.clicked() {
                            new_base = Some(b);
                        }
                    });
                }
            }

            ui.add_space(gap);

            // клавиатура
            let rows = layout(self.s.mode);
            let n_rows = rows.len() as f32;
            let h = if self.s.fit_height {
                ((ui.available_height() - gap * (n_rows - 1.0)) / n_rows).clamp(28.0, 120.0)
            } else {
                self.s.key_height
            };
            ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
            for row in &rows {
                let n = row.len() as f32;
                let w = ((ui.available_width() - gap * (n - 1.0)) / n).max(20.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                    for key in row {
                        let fill = match key.kind {
                            Kind::Digit => pal.digit,
                            Kind::Func => pal.func,
                            Kind::Op => op_col,
                            Kind::Equals => acc,
                        };
                        let tcol = if key.kind == Kind::Equals { contrast(acc) } else { pal.text };
                        let enabled = if prog && key.kind == Kind::Digit {
                            key.label
                                .chars()
                                .next()
                                .and_then(|c| c.to_digit(16))
                                .map_or(true, |dv| dv < base)
                        } else {
                            true
                        };
                        let label = if let Act::Angle = key.act { angle_label } else { key.label };
                        let btn = egui::Button::new(RichText::new(label).size(key_font).color(tcol))
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .rounding(radius)
                            .min_size(egui::vec2(w, h));
                        let resp = ui.add_enabled(enabled, btn);
                        if resp.clicked() {
                            pressed = Some(key.act);
                        }
                        if resp.has_focus() {
                            resp.surrender_focus();
                        }
                    }
                });
            }
        });

        if let Some(b) = new_base {
            self.set_base(b);
        }
        if let Some(act) = pressed {
            self.press(act);
        }

        // ── окно настроек ──
        let mut open = self.show_settings;
        {
            let s = &mut self.s;
            egui::Window::new("Настройки").open(&mut open).resizable(false).show(ctx, |ui| {
                egui::Grid::new("settings_grid").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Тема");
                    egui::ComboBox::new("theme_combo", "")
                        .selected_text(s.theme.label())
                        .show_ui(ui, |ui| {
                            for t in Theme::ALL {
                                ui.selectable_value(&mut s.theme, t, t.label());
                            }
                        });
                    ui.end_row();

                    ui.label("Акцентный цвет");
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut s.accent);
                        for c in ACCENT_PRESETS {
                            let b = egui::Button::new("")
                                .fill(Color32::from_rgb(c[0], c[1], c[2]))
                                .rounding(11.0)
                                .min_size(egui::vec2(22.0, 22.0));
                            if ui.add(b).clicked() {
                                s.accent = c;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Масштаб окна");
                    ui.add(egui::Slider::new(&mut s.zoom, 0.7..=2.0));
                    ui.end_row();

                    ui.label("Размер шрифта кнопок");
                    ui.add(egui::Slider::new(&mut s.key_font, 12.0..=40.0));
                    ui.end_row();

                    ui.label("Размер шрифта дисплея");
                    ui.add(egui::Slider::new(&mut s.display_font, 24.0..=72.0));
                    ui.end_row();

                    ui.label("Кнопки по высоте окна");
                    ui.checkbox(&mut s.fit_height, "растягивать");
                    ui.end_row();

                    ui.label("Высота кнопок");
                    let fit = s.fit_height;
                    ui.add_enabled(!fit, egui::Slider::new(&mut s.key_height, 30.0..=100.0));
                    ui.end_row();

                    ui.label("Промежуток");
                    ui.add(egui::Slider::new(&mut s.gap, 0.0..=16.0));
                    ui.end_row();

                    ui.label("Скругление");
                    ui.add(egui::Slider::new(&mut s.radius, 0.0..=40.0));
                    ui.end_row();

                    ui.label("Значащих цифр");
                    ui.add(egui::Slider::new(&mut s.precision, 4..=15));
                    ui.end_row();

                    ui.label("Углы (инженерный)");
                    ui.horizontal(|ui| {
                        for m in AngleMode::ALL {
                            ui.radio_value(&mut s.angle, m, m.label());
                        }
                    });
                    ui.end_row();

                    ui.label("Поверх всех окон");
                    ui.checkbox(&mut s.always_on_top, "включить");
                    ui.end_row();
                });
                ui.separator();
                if ui.button("Сбросить настройки").clicked() {
                    *s = Settings {
                        mode: s.mode,
                        base: s.base,
                        show_history: s.show_history,
                        ..Settings::default()
                    };
                }
            });
        }
        self.show_settings = open;
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = Saved {
            settings: self.s.clone(),
            history: self.history.clone(),
            memory: self.memory,
        };
        eframe::set_value(storage, eframe::APP_KEY, &saved);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 700.0])
            .with_min_inner_size([300.0, 420.0])
            .with_title("Калькулятор"),
        ..Default::default()
    };
    eframe::run_native(
        "rust-calculator",
        options,
        Box::new(|cc| Ok(Box::new(CalcApp::new(cc)))),
    )
}
