#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Sense, Stroke};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use timbre::i18n::{fill, Lang, Strings};
use timbre::labels::{self, Item as Label, Sheet};
use timbre::qr::{self, Level, Qr};
use timbre::settings::{Settings, PNG_SIZES, SCALES};

// --- Charte « Papier » (bibliothèque de styles, 01-papier.md) ---
const BG: Color32 = Color32::from_rgb(0xF2, 0xF1, 0xEE);
const RAISED: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF7);
const SUNKEN: Color32 = Color32::from_rgb(0xE9, 0xE8, 0xE4);
const INK: Color32 = Color32::from_rgb(0x10, 0x10, 0x14);
const MUTED: Color32 = Color32::from_rgba_premultiplied(0x0A, 0x0A, 0x0C, 0x9E);
const FAINT: Color32 = Color32::from_rgba_premultiplied(0x07, 0x07, 0x08, 0x6B);
const LINE: Color32 = Color32::from_rgba_premultiplied(0x03, 0x03, 0x03, 0x29);
const LINE_STRONG: Color32 = Color32::from_rgba_premultiplied(0x06, 0x06, 0x08, 0x66);
const ACCENT: Color32 = Color32::from_rgb(0x2D, 0x81, 0xFF);
const ACCENT_INK: Color32 = Color32::from_rgb(0x16, 0x59, 0xC4);
const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E);
const PAPER: Color32 = Color32::from_rgb(0xF2, 0xF1, 0xEE);

fn medium() -> FontFamily {
    FontFamily::Name(Arc::from("medium"))
}
fn semibold() -> FontFamily {
    FontFamily::Name(Arc::from("semibold"))
}
fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

const ICON_BGRA: &[u8] = include_bytes!("../assets/icon/icon.bgra");

fn app_icon() -> egui::IconData {
    let mut rgba = ICON_BGRA.to_vec();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    egui::IconData {
        rgba,
        width: 256,
        height: 256,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Qr,
    Sheet,
    Settings,
}

enum Status {
    Info(String),
    Error(String),
    Note(String),
}

struct Timbre {
    settings: Settings,
    applied_zoom: f32,
    tab: Tab,
    input: String,
    preview: usize,
    sheet_page: usize,
    status: Option<Status>,
    last: Option<PathBuf>,
    textures: Vec<(String, egui::TextureHandle)>,
}

impl Timbre {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        style(&cc.egui_ctx);
        let settings = Settings::load();
        cc.egui_ctx.set_zoom_factor(settings.zoom());
        // Un fichier .txt passé en argument remplit la liste (une ligne = un QR).
        let input = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .find(|p| {
                p.is_file()
                    && p.extension()
                        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("txt"))
                        .unwrap_or(false)
            })
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_else(|| {
                "https://github.com/Samkartel\nhttps://github.com/Samkartel/papier\nWIFI:T:WPA;S:Atelier;P:bonjour2026;;\nmailto:contact@exemple.fr\n"
                    .to_string()
            });
        let tab = match std::env::var("TIMBRE_VUE")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "planche" | "sheet" => Tab::Sheet,
            "reglages" | "settings" => Tab::Settings,
            _ => Tab::Qr,
        };
        Self {
            applied_zoom: settings.zoom(),
            settings,
            tab,
            input,
            preview: 0,
            sheet_page: 0,
            status: None,
            last: None,
            textures: Vec::new(),
        }
    }

    fn strings(&self) -> &'static Strings {
        self.settings.lang.strings()
    }

    /// Lignes non vides : une par QR code.
    fn entries(&self) -> Vec<&str> {
        self.input
            .lines()
            .map(|l| l.trim_end())
            .filter(|l| !l.trim().is_empty())
            .collect()
    }

    fn sheet(&self) -> Sheet {
        Sheet {
            cols: self.settings.cols,
            rows: self.settings.rows,
            margin: self.settings.margin,
            gap: self.settings.gap,
            qr: self.settings.qr_mm,
            caption: self.settings.caption,
            font: 7.0,
        }
    }

    /// « 4 entrées » quand tout tient sur une page, sinon « 4 étiquettes · 3 pages ».
    fn count_text(&self, s: &Strings) -> String {
        let count = self.entries().len();
        let pages = self.sheet().pages(count.max(1));
        if pages <= 1 {
            format!("{count} {}", s.entries)
        } else {
            fill(
                s.labels_count,
                &[
                    ("count", count.to_string()),
                    ("pages", pages.to_string()),
                ],
            )
        }
    }

    fn texture(&mut self, ctx: &egui::Context, text: &str) -> Option<egui::TextureHandle> {
        let key = format!("{}|{}", self.settings.level.code(), text);
        if let Some((_, handle)) = self.textures.iter().find(|(k, _)| *k == key) {
            return Some(handle.clone());
        }
        let qr = qr::encode(text, self.settings.level).ok()?;
        let image = color_image(&qr, 4);
        let handle = ctx.load_texture(key.clone(), image, egui::TextureOptions::NEAREST);
        if self.textures.len() > 200 {
            self.textures.clear();
        }
        self.textures.push((key, handle.clone()));
        Some(handle)
    }

    fn export_png(&mut self) -> Option<PathBuf> {
        let text = self.entries().get(self.preview)?.to_string();
        let qr = qr::encode(&text, self.settings.level).ok()?;
        let total = qr.total(labels::QUIET) as u32;
        let scale = (self.settings.png_size / total).max(1);
        let bytes = qr::to_png(&qr, scale, labels::QUIET).ok()?;

        let path = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name("timbre.png")
            .save_file()?;
        std::fs::write(&path, bytes).ok()?;
        Some(path)
    }

    fn export_svg(&mut self) -> Option<PathBuf> {
        let text = self.entries().get(self.preview)?.to_string();
        let qr = qr::encode(&text, self.settings.level).ok()?;
        let svg = qr::to_svg(&qr, labels::QUIET);

        let path = rfd::FileDialog::new()
            .add_filter("SVG", &["svg"])
            .set_file_name("timbre.svg")
            .save_file()?;
        std::fs::write(&path, svg).ok()?;
        Some(path)
    }

    fn export_pdf(&mut self) -> Option<PathBuf> {
        let s = self.strings();
        let texts: Vec<String> = self.entries().iter().map(|t| t.to_string()).collect();
        if texts.is_empty() {
            self.status = Some(Status::Error(s.empty_input.to_string()));
            return None;
        }
        let mut items = Vec::with_capacity(texts.len());
        for text in &texts {
            match qr::encode(text, self.settings.level) {
                Ok(code) => items.push(Label {
                    qr: code,
                    caption: caption_for(text),
                }),
                Err(_) => {
                    self.status = Some(Status::Error(format!(
                        "{} : {}",
                        s.too_long,
                        truncate(text, 40)
                    )));
                    return None;
                }
            }
        }

        let path = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("planche.pdf")
            .save_file()?;
        match labels::write_pdf(&path, &items, &self.sheet()) {
            Ok(_) => Some(path),
            Err(error) => {
                self.status = Some(Status::Error(error));
                None
            }
        }
    }
}

/// Légende par défaut : le texte de la ligne, raccourci.
fn caption_for(text: &str) -> String {
    let t = text.trim();
    if t.starts_with("WIFI:") {
        return "Wi-Fi".to_string();
    }
    if t.starts_with("SMSTO:") {
        return "SMS".to_string();
    }
    if let Some(rest) = t.strip_prefix("mailto:") {
        return rest.to_string();
    }
    if let Some(rest) = t.strip_prefix("tel:") {
        return rest.to_string();
    }
    truncate(t, 28)
}

fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

fn color_image(qr: &Qr, px: usize) -> egui::ColorImage {
    let modules = qr.total(labels::QUIET) as usize;
    let size = modules * px;
    let mut image = egui::ColorImage::filled([size, size], Color32::WHITE);
    for y in 0..qr.width {
        for x in 0..qr.width {
            if !qr.is_dark(x, y) {
                continue;
            }
            for dy in 0..px {
                for dx in 0..px {
                    let ix = (x + labels::QUIET as usize) * px + dx;
                    let iy = (y + labels::QUIET as usize) * px + dy;
                    image.pixels[iy * size + ix] = Color32::BLACK;
                }
            }
        }
    }
    image
}

// --- polices et style -------------------------------------------------------

fn load_font(fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8], family: FontFamily) {
    fonts
        .font_data
        .insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    fonts
        .families
        .entry(family)
        .or_default()
        .insert(0, name.to_owned());
}

const ARCHIVO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Archivo-Regular.ttf");
const ARCHIVO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Archivo-Medium.ttf");
const ARCHIVO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Archivo-SemiBold.ttf");

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    load_font(&mut fonts, "archivo", ARCHIVO_REGULAR, FontFamily::Proportional);
    load_font(&mut fonts, "archivo-medium", ARCHIVO_MEDIUM, medium());
    load_font(&mut fonts, "archivo-semibold", ARCHIVO_SEMIBOLD, semibold());

    for candidate in ["CascadiaMono.ttf", "consola.ttf"] {
        if let Ok(bytes) = std::fs::read(format!("C:\\Windows\\Fonts\\{candidate}")) {
            fonts
                .font_data
                .insert("mono-ui".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "mono-ui".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = RAISED;
    visuals.extreme_bg_color = RAISED;
    visuals.faint_bg_color = SUNKEN;
    visuals.override_text_color = Some(INK);
    visuals.hyperlink_color = ACCENT_INK;
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(0x09, 0x18, 0x30, 0x30);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.fg_stroke.color = INK;
        widget.fg_stroke.width = 1.0;
        widget.corner_radius = CornerRadius::ZERO;
    }
    visuals.widgets.noninteractive.fg_stroke.color = MUTED;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.weak_bg_fill = RAISED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.hovered.weak_bg_fill = SUNKEN;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.active.weak_bg_fill = SUNKEN;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, INK);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    style.text_styles.insert(egui::TextStyle::Heading, FontId::new(22.0, semibold()));
    style.text_styles.insert(egui::TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Button, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    ctx.set_style(style);
}

fn label_mono(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    ui.label(RichText::new(text.to_uppercase()).font(mono(size)).color(color));
}

fn primary(ui: &mut egui::Ui, label: &str, enabled: bool, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, 36.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    let fill = if !enabled {
        SUNKEN
    } else if hovered {
        Color32::from_rgb(0x2A, 0x2A, 0x31)
    } else {
        INK
    };
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label.to_uppercase(),
        mono(11.0),
        if enabled { PAPER } else { FAINT },
    );
    enabled && response.clicked()
}

fn secondary(ui: &mut egui::Ui, label: &str) -> bool {
    let text = RichText::new(label.to_uppercase()).font(mono(10.0)).color(INK);
    ui.add(
        egui::Button::new(text)
            .fill(RAISED)
            .stroke(Stroke::new(1.0_f32, LINE_STRONG))
            .corner_radius(CornerRadius::ZERO)
            .min_size(egui::vec2(0.0, 28.0)),
    )
    .clicked()
}

fn chip(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let text = RichText::new(label.to_uppercase())
        .font(mono(10.0))
        .color(if active { PAPER } else { MUTED });
    ui.add(
        egui::Button::new(text)
            .fill(if active { INK } else { Color32::TRANSPARENT })
            .stroke(if active {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, LINE)
            })
            .corner_radius(CornerRadius::ZERO)
            .min_size(egui::vec2(0.0, 26.0)),
    )
    .clicked()
}

fn toggle(ui: &mut egui::Ui, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, CornerRadius::ZERO, INK);
        let c = rect.center();
        painter.line_segment(
            [egui::pos2(c.x - 4.0, c.y), egui::pos2(c.x - 1.0, c.y + 3.0)],
            Stroke::new(1.6_f32, PAPER),
        );
        painter.line_segment(
            [egui::pos2(c.x - 1.0, c.y + 3.0), egui::pos2(c.x + 4.5, c.y - 3.5)],
            Stroke::new(1.6_f32, PAPER),
        );
    } else {
        painter.rect_filled(rect, CornerRadius::ZERO, RAISED);
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, if response.hovered() { LINE_STRONG } else { LINE }),
            egui::StrokeKind::Inside,
        );
    }
    response.clicked()
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .fill(RAISED)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui);
        });
}

fn setting_text(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(title).size(13.0).color(INK));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(11.0).color(FAINT));
        }
    });
}

fn open_file(path: &Path) {
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

fn reveal(path: &Path) {
    let arg = format!("/select,{}", path.display());
    let _ = std::process::Command::new("explorer").arg(arg).spawn();
}

// --- application ------------------------------------------------------------

impl eframe::App for Timbre {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let zoom = self.settings.zoom();
        if (self.applied_zoom - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
            self.applied_zoom = zoom;
        }

        // Un fichier .txt déposé remplace le contenu (une ligne = un QR).
        let mut dropped: Option<PathBuf> = None;
        ctx.input(|i| {
            for file in &i.raw.dropped_files {
                if let Some(path) = &file.path {
                    if path
                        .extension()
                        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("txt"))
                        .unwrap_or(false)
                    {
                        dropped = Some(path.clone());
                    }
                }
            }
        });
        if let Some(path) = dropped {
            if let Ok(text) = std::fs::read_to_string(&path) {
                self.input = text;
                self.preview = 0;
                self.tab = Tab::Qr;
            }
        }

        let s = self.strings();
        let zoom_label = format!("v{}", env!("CARGO_PKG_VERSION"));

        egui::TopBottomPanel::top("bandeau")
            .frame(egui::Frame::default().fill(RAISED).inner_margin(Margin::symmetric(16, 10)))
            .show(ctx, |ui| {
                let line_y = ui.max_rect().bottom() + 10.0;
                ui.painter().hline(ui.max_rect().x_range(), line_y, Stroke::new(1.0_f32, LINE));

                ui.horizontal(|ui| {
                    ui.label(RichText::new("TIMBRE").font(FontId::new(17.0, semibold())).color(INK));
                    let (sep, _) = ui.allocate_exact_size(egui::vec2(1.0, 16.0), Sense::hover());
                    ui.painter()
                        .vline(sep.center().x, sep.y_range(), Stroke::new(1.0_f32, LINE_STRONG));
                    label_mono(ui, s.mono_tagline, 10.0, MUTED);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(zoom_label).font(mono(10.0)).color(FAINT));
                        let settings_text = RichText::new(s.settings.to_uppercase())
                            .font(mono(10.0))
                            .color(MUTED);
                        if ui
                            .add(
                                egui::Button::new(settings_text)
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::new(1.0_f32, LINE))
                                    .corner_radius(CornerRadius::ZERO)
                                    .min_size(egui::vec2(0.0, 24.0)),
                            )
                            .clicked()
                        {
                            self.tab = Tab::Settings;
                            self.status = None;
                        }
                        let lang_text = RichText::new(self.settings.lang.tag())
                            .font(mono(10.0))
                            .color(INK);
                        if ui
                            .add(
                                egui::Button::new(lang_text)
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::new(1.0_f32, LINE_STRONG))
                                    .corner_radius(CornerRadius::ZERO)
                                    .min_size(egui::vec2(34.0, 24.0)),
                            )
                            .clicked()
                        {
                            self.tab = Tab::Settings;
                            self.status = None;
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("pied")
            .frame(egui::Frame::default().fill(RAISED).inner_margin(Margin::symmetric(16, 8)))
            .show(ctx, |ui| {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().top() - 8.0,
                    Stroke::new(1.0_f32, LINE),
                );
                label_mono(ui, s.footer, 9.5, FAINT);
            });

        egui::SidePanel::left("onglets")
            .exact_width(236.0)
            .frame(egui::Frame::default().fill(BG).inner_margin(Margin::symmetric(12, 16)))
            .show(ctx, |ui| {
                ui.painter().vline(
                    ui.max_rect().right() + 12.0,
                    ui.max_rect().y_range(),
                    Stroke::new(1.0_f32, LINE),
                );
                label_mono(ui, "Outil", 10.0, FAINT);
                ui.add_space(8.0);

                for (tab, name) in [
                    (Tab::Qr, s.tab_qr),
                    (Tab::Sheet, s.tab_sheet),
                    (Tab::Settings, s.tab_settings),
                ] {
                    let selected = self.tab == tab;
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 32.0),
                        Sense::click(),
                    );
                    let painter = ui.painter();
                    if selected {
                        painter.rect_filled(rect, CornerRadius::ZERO, INK);
                    } else if response.hovered() {
                        painter.rect_filled(rect, CornerRadius::ZERO, SUNKEN);
                    }
                    painter.text(
                        egui::pos2(rect.left() + 10.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        name.to_uppercase(),
                        mono(10.5),
                        if selected { PAPER } else { INK },
                    );
                    if response.clicked() {
                        self.tab = tab;
                        self.status = None;
                    }
                    ui.add_space(4.0);
                }

                let count_label = self.count_text(s);
                ui.add_space(12.0);
                card(ui, |ui| {
                    ui.label(RichText::new(count_label).size(11.5).color(MUTED));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(Margin::symmetric(22, 18)))
            .show(ctx, |ui| {
                match self.tab {
                    Tab::Qr => self.qr_view(ui, ctx),
                    Tab::Sheet => self.sheet_view(ui, ctx),
                    Tab::Settings => self.settings_view(ui),
                }
            });
    }
}

impl Timbre {
    fn qr_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let s = self.strings();

        ui.label(RichText::new(s.tab_qr).font(FontId::new(23.0, semibold())).color(INK));
        ui.add_space(2.0);
        ui.label(RichText::new(s.tagline).size(12.5).color(MUTED));
        ui.add_space(16.0);

        let entries: Vec<String> = self.entries().iter().map(|t| t.to_string()).collect();
        let level = self.settings.level;

        let mut export_png = false;
        let mut export_svg = false;

        ui.columns(2, |cols| {
            // --- gauche : contenu et options
            let left = &mut cols[0];
            card(left, |ui| {
                label_mono(ui, s.input_label, 10.0, MUTED);
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.input)
                        .desired_rows(7)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace)
                        .hint_text(s.input_hint),
                );
                ui.add_space(6.0);

                ui.add_space(10.0);
                let templates: [(&str, &str); 5] = [
                    ("URL", "https://"),
                    ("Wi-Fi", "WIFI:T:WPA;S:MonReseau;P:motdepasse;;"),
                    ("E-mail", "mailto:contact@exemple.fr"),
                    ("Tel", "tel:+33"),
                    ("SMS", "SMSTO:+33:message"),
                ];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for (name, template) in templates {
                        if chip(ui, name, false) {
                            if !self.input.is_empty() && !self.input.ends_with('\n') {
                                self.input.push('\n');
                            }
                            self.input.push_str(template);
                        }
                    }
                });
            });

            left.add_space(14.0);
            label_mono(left, s.level_label, 10.0, MUTED);
            left.add_space(6.0);
            card(left, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for candidate in Level::ALL {
                        let label = match candidate {
                            Level::L => "L · 7 %",
                            Level::M => "M · 15 %",
                            Level::Q => "Q · 25 %",
                            Level::H => "H · 30 %",
                        };
                        if chip(ui, label, level == candidate) {
                            self.settings.level = candidate;
                            self.settings.save();
                        }
                    }
                });
            });

            // --- droite : aperçu
            let right = &mut cols[1];
            label_mono(right, s.preview, 10.0, MUTED);
            right.add_space(6.0);
            card(right, |ui| {
                if entries.is_empty() {
                    ui.label(RichText::new(s.empty_input).size(12.0).color(FAINT));
                } else {
                    self.preview = self.preview.min(entries.len() - 1);
                    if entries.len() > 1 {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                            let shown = entries.len().min(12);
                            for index in 0..shown {
                                if chip(ui, &(index + 1).to_string(), self.preview == index) {
                                    self.preview = index;
                                }
                            }
                            if entries.len() > shown {
                                ui.label(
                                    RichText::new(format!("+{}", entries.len() - shown))
                                        .font(mono(9.5))
                                        .color(FAINT),
                                );
                            }
                        });
                        ui.add_space(8.0);
                    }
                    let current = entries[self.preview].clone();
                    match self.texture(ctx, &current) {
                        Some(texture) => {
                            let side = ui.available_width().min(240.0);
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(side, side),
                                Sense::hover(),
                            );
                            ui.painter().image(
                                texture.id(),
                                rect,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        }
                        None => {
                            ui.label(RichText::new(s.too_long).size(12.0).color(DANGER));
                        }
                    }
                    ui.add_space(8.0);
                    if let Ok(code) = qr::encode(&current, level) {
                        label_mono(
                            ui,
                            &format!("{} × {} · {}", code.width, code.width, truncate(&current, 32)),
                            9.5,
                            FAINT,
                        );
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary(ui, s.export_png, true, 190.0) {
                            export_png = true;
                        }
                        if secondary(ui, "SVG") {
                            export_svg = true;
                        }
                    });
                }
            });
        });

        if export_png {
            match self.export_png() {
                Some(path) => {
                    self.status = Some(Status::Info(fill(
                        self.strings().saved,
                        &[("path", path.display().to_string())],
                    )));
                    self.last = Some(path);
                }
                None => {}
            }
        }
        if export_svg {
            if let Some(path) = self.export_svg() {
                self.status = Some(Status::Info(fill(
                    self.strings().saved,
                    &[("path", path.display().to_string())],
                )));
                self.last = Some(path);
            }
        }

        ui.add_space(14.0);
        self.status_line(ui);
    }

    fn sheet_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let s = self.strings();
        let entries: Vec<String> = self.entries().iter().map(|t| t.to_string()).collect();

        ui.label(RichText::new(s.tab_sheet).font(FontId::new(23.0, semibold())).color(INK));
        ui.add_space(2.0);
        ui.label(RichText::new(s.tagline).size(12.5).color(MUTED));
        ui.add_space(16.0);

        // réglages de la planche
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                let presets: [(&str, u32, u32, f64, f64, f64); 3] = [
                    ("A4 · 3×8", 3, 8, 10.0, 3.0, 25.0),
                    ("A4 · 4×10", 4, 10, 6.0, 2.0, 18.0),
                    ("A4 · 2×7", 2, 7, 12.0, 4.0, 28.0),
                ];
                for (name, cols, rows, margin, gap, qr_mm) in presets {
                    let active = self.settings.cols == cols
                        && self.settings.rows == rows
                        && (self.settings.margin - margin).abs() < 0.01;
                    if chip(ui, name, active) {
                        self.settings.cols = cols;
                        self.settings.rows = rows;
                        self.settings.margin = margin;
                        self.settings.gap = gap;
                        self.settings.qr_mm = qr_mm;
                        self.sheet_page = 0;
                        self.settings.save();
                    }
                }
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 6.0);
                number_field(ui, s.cols, &mut self.settings.cols, 1.0, 1.0..=10.0);
                number_field(ui, s.rows, &mut self.settings.rows, 1.0, 1.0..=20.0);
                number_field(ui, s.margin, &mut self.settings.margin, 0.5, 0.0..=40.0);
                number_field(ui, s.gap, &mut self.settings.gap, 0.5, 0.0..=20.0);
                number_field(ui, s.qr_size, &mut self.settings.qr_mm, 1.0, 10.0..=120.0);

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                label_mono(ui, s.caption_on, 9.5, FAINT);
                if toggle(ui, self.settings.caption) {
                    self.settings.caption = !self.settings.caption;
                    self.settings.save();
                }
                if ui.ctx().input(|i| i.pointer.any_released()) {
                    self.settings.save();
                }
            });
        });

        ui.add_space(14.0);

        let sheet = self.sheet();
        let pages = sheet.pages(entries.len().max(1));
        let per = sheet.per_page();
        self.sheet_page = self.sheet_page.min(pages.saturating_sub(1));

        let mut export = false;

        let count_label = self.count_text(s);
        ui.horizontal(|ui| {
            label_mono(ui, &count_label, 10.0, MUTED);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary(ui, s.export_pdf, true, 250.0) {
                    export = true;
                }
            });
        });

        ui.add_space(6.0);

        card(ui, |ui| {
            let available = ui.available_size();
            let page_h = (available.y - 10.0).clamp(240.0, 470.0);
            let page_w = page_h * labels::A4_W as f32 / labels::A4_H as f32;
            let (slot, _) = ui.allocate_exact_size(
                egui::vec2(available.x, page_h + 4.0),
                Sense::hover(),
            );
            let rect = egui::Rect::from_min_size(
                egui::pos2(slot.left() + (slot.width() - page_w) / 2.0, slot.top()),
                egui::vec2(page_w, page_h),
            );
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
            painter.rect_stroke(
                rect,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, LINE_STRONG),
                egui::StrokeKind::Inside,
            );

            let sx = page_w / labels::A4_W as f32;
            let sy = page_h / labels::A4_H as f32;
            let (cw, ch) = sheet.cell_size();
            let first = self.sheet_page * per;

            for slot in 0..per {
                let index = first + slot;
                if index >= entries.len() {
                    break;
                }
                let (x, y) = sheet.cell(slot);
                let cell = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + x as f32 * sx, rect.top() + (labels::A4_H - y - ch) as f32 * sy),
                    egui::vec2(cw as f32 * sx, ch as f32 * sy),
                );
                painter.rect_stroke(
                    cell,
                    CornerRadius::ZERO,
                    Stroke::new(0.5_f32, LINE),
                    egui::StrokeKind::Inside,
                );

                let qr_side = ((sheet.qr * labels::MM) as f32 * sx)
                    .min(cell.width() * 0.92)
                    .min(cell.height() * 0.75);
                let qr_rect = egui::Rect::from_min_size(
                    egui::pos2(cell.center().x - qr_side / 2.0, cell.top() + cell.height() * 0.08),
                    egui::vec2(qr_side, qr_side),
                );
                if let Some(texture) = self.texture(ctx, &entries[index]) {
                    painter.image(
                        texture.id(),
                        qr_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                if sheet.caption {
                    painter.with_clip_rect(cell.shrink(1.0)).text(
                        egui::pos2(cell.center().x, qr_rect.bottom() + 3.0),
                        Align2::CENTER_TOP,
                        truncate(&entries[index], 26),
                        FontId::new((cell.height() * 0.11).clamp(5.0, 9.0), FontFamily::Proportional),
                        MUTED,
                    );
                }
            }
        });

        if pages > 1 {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for page in 0..pages {
                    if chip(
                        ui,
                        &fill(
                            s.page_of,
                            &[
                                ("page", (page + 1).to_string()),
                                ("pages", pages.to_string()),
                            ],
                        ),
                        self.sheet_page == page,
                    ) {
                        self.sheet_page = page;
                    }
                }
            });
        }

        if export {
            match self.export_pdf() {
                Some(path) => {
                    self.status = Some(Status::Info(fill(
                        self.strings().saved,
                        &[("path", path.display().to_string())],
                    )));
                    self.last = Some(path);
                    if self.settings.auto_open {
                        open_file(self.last.as_ref().unwrap());
                    }
                }
                None => {}
            }
        }

        ui.add_space(10.0);
        self.status_line(ui);
    }

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        let s = self.strings();

        ui.label(RichText::new(s.settings).font(FontId::new(23.0, semibold())).color(INK));
        ui.add_space(2.0);
        ui.label(RichText::new(s.settings_desc).size(12.5).color(MUTED));
        ui.add_space(18.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            label_mono(ui, s.sec_language, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for lang in Lang::ALL {
                        if chip(ui, lang.name(), self.settings.lang == lang) {
                            self.settings.lang = lang;
                            self.settings.save();
                        }
                    }
                });
            });

            ui.add_space(14.0);
            label_mono(ui, s.sec_qr, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    setting_text(ui, s.level_label, "");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for level in Level::ALL.iter().rev() {
                            if chip(ui, level.code(), self.settings.level == *level) {
                                self.settings.level = *level;
                                self.settings.save();
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    setting_text(ui, "PNG", "");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for size in PNG_SIZES.iter().rev() {
                            if chip(ui, &format!("{size} px"), self.settings.png_size == *size) {
                                self.settings.png_size = *size;
                                self.settings.save();
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    setting_text(ui, s.auto_open, s.auto_open_hint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toggle(ui, self.settings.auto_open) {
                            self.settings.auto_open = !self.settings.auto_open;
                            self.settings.save();
                        }
                    });
                });
            });

            ui.add_space(14.0);
            label_mono(ui, s.sec_display, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.scale_label).size(13.0).color(INK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for scale in SCALES.iter().rev() {
                            if chip(ui, &format!("{scale} %"), self.settings.scale == *scale) {
                                self.settings.scale = *scale;
                                self.settings.save();
                            }
                        }
                    });
                });
            });

            ui.add_space(18.0);
            if secondary(ui, s.reset) {
                self.settings = self.settings.reset_keeping_lang();
                self.settings.save();
                self.status = Some(Status::Note(s.reset_done.to_string()));
            }
            if let Some(Status::Note(text)) = &self.status {
                ui.add_space(8.0);
                ui.label(RichText::new(text).size(12.0).color(MUTED));
            }

            ui.add_space(20.0);
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.cursor().top(),
                Stroke::new(1.0_f32, LINE),
            );
            ui.add_space(10.0);

            label_mono(ui, s.sec_about, 10.0, MUTED);
            ui.add_space(6.0);
            let about = fill(
                s.about_text,
                &[("version", env!("CARGO_PKG_VERSION").to_string())],
            );
            ui.label(RichText::new(about).size(12.0).color(MUTED));
            ui.add_space(6.0);
            ui.hyperlink_to(
                RichText::new("github.com/Samkartel/timbre").font(mono(10.0)),
                "https://github.com/Samkartel/timbre",
            );
        });
    }

    fn status_line(&mut self, ui: &mut egui::Ui) {
        let s = self.strings();
        match &self.status {
            None => {}
            Some(Status::Note(text)) => {
                ui.label(RichText::new(text).size(12.0).color(MUTED));
            }
            Some(Status::Info(text)) => {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(dot, CornerRadius::ZERO, ACCENT);
                    ui.label(RichText::new(text).size(12.0).color(INK));
                });
                if let Some(path) = self.last.clone() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if path
                            .extension()
                            .map(|e| e.to_string_lossy().eq_ignore_ascii_case("pdf"))
                            .unwrap_or(false)
                        {
                            if secondary(ui, s.open_pdf) {
                                open_file(&path);
                            }
                        }
                        if secondary(ui, s.open_folder) {
                            reveal(&path);
                        }
                    });
                }
            }
            Some(Status::Error(text)) => {
                ui.label(RichText::new(text).size(12.0).color(DANGER));
            }
        }
    }
}

/// Libellé + champ numérique compact, alignés.
fn number_field(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut impl egui::emath::Numeric,
    speed: f64,
    range: std::ops::RangeInclusive<f64>,
) {
    label_mono(ui, label, 9.5, FAINT);
    ui.add(
        egui::DragValue::new(value)
            .speed(speed)
            .range(range)
            .fixed_decimals(0),
    );
}

/// Mode sans interface : `timbre --planche liste.txt planche.pdf`.
/// Une ligne du fichier = un QR code, la planche suit les réglages enregistrés.
fn cli_sheet(input: &Path, output: &Path) {
    let Ok(text) = std::fs::read_to_string(input) else {
        return;
    };
    let settings = Settings::load();
    let mut items = Vec::new();
    for line in text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if let Ok(code) = qr::encode(line, settings.level) {
            items.push(Label {
                qr: code,
                caption: caption_for(line),
            });
        }
    }
    let sheet = Sheet {
        cols: settings.cols,
        rows: settings.rows,
        margin: settings.margin,
        gap: settings.gap,
        qr: settings.qr_mm,
        caption: settings.caption,
        font: 7.0,
    };
    let _ = labels::write_pdf(output, &items, &sheet);
}

/// Mode sans interface : `timbre --png "texte" code.png`.
fn cli_png(text: &str, output: &Path) {
    let settings = Settings::load();
    if let Ok(code) = qr::encode(text, settings.level) {
        let total = code.total(labels::QUIET) as u32;
        let scale = (settings.png_size / total).max(1);
        if let Ok(bytes) = qr::to_png(&code, scale, labels::QUIET) {
            let _ = std::fs::write(output, bytes);
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        match args[1].as_str() {
            "--planche" if args.len() == 4 => {
                cli_sheet(Path::new(&args[2]), Path::new(&args[3]));
                return Ok(());
            }
            "--png" if args.len() == 4 => {
                cli_png(&args[2], Path::new(&args[3]));
                return Ok(());
            }
            // `--vue planche` ouvre directement l'onglet demandé (raccourci, captures).
            "--vue" if args.len() == 3 => {
                std::env::set_var("TIMBRE_VUE", &args[2]);
                run()
            }
            _ => run(),
        }
    } else {
        run()
    }
}

fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060.0, 720.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title("Timbre")
            .with_icon(app_icon())
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Timbre",
        options,
        Box::new(|cc| Ok(Box::new(Timbre::new(cc)))),
    )
}
