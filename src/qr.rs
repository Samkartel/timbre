//! Encodage QR et export PNG. Aucun réseau, aucune bibliothèque native.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    L,
    M,
    Q,
    H,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::L, Level::M, Level::Q, Level::H];

    pub fn code(self) -> &'static str {
        match self {
            Level::L => "L",
            Level::M => "M",
            Level::Q => "Q",
            Level::H => "H",
        }
    }

    pub fn from_code(code: &str) -> Level {
        match code.trim().to_uppercase().as_str() {
            "L" => Level::L,
            "Q" => Level::Q,
            "H" => Level::H,
            _ => Level::M,
        }
    }

    fn native(self) -> qrcode::EcLevel {
        match self {
            Level::L => qrcode::EcLevel::L,
            Level::M => qrcode::EcLevel::M,
            Level::Q => qrcode::EcLevel::Q,
            Level::H => qrcode::EcLevel::H,
        }
    }
}

#[derive(Debug)]
pub struct TextTooLong;

impl fmt::Display for TextTooLong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("text too long for a QR code")
    }
}

/// Une matrice QR : `width` modules de côté, `dark` en ligne.
pub struct Qr {
    pub width: usize,
    dark: Vec<bool>,
}

impl Qr {
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.width + x]
    }

    /// Nombre de modules de côté, zone de silence comprise.
    pub fn total(&self, quiet: u32) -> usize {
        self.width + 2 * quiet as usize
    }
}

pub fn encode(text: &str, level: Level) -> Result<Qr, TextTooLong> {
    let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), level.native())
        .map_err(|_| TextTooLong)?;
    let width = code.width();
    let dark = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Ok(Qr { width, dark })
}

/// PNG en niveaux de gris, `scale` pixels par module, zone de silence `quiet`.
pub fn to_png(qr: &Qr, scale: u32, quiet: u32) -> Result<Vec<u8>, String> {
    let scale = scale.max(1);
    let modules = qr.total(quiet) as u32;
    let size = modules * scale;
    let mut pixels = vec![255u8; (size * size) as usize];

    for y in 0..qr.width {
        for x in 0..qr.width {
            if !qr.is_dark(x, y) {
                continue;
            }
            let px = (x as u32 + quiet) * scale;
            let py = (y as u32 + quiet) * scale;
            for dy in 0..scale {
                let row = ((py + dy) * size) as usize;
                for dx in 0..scale {
                    pixels[row + (px + dx) as usize] = 0;
                }
            }
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("PNG : {e}"))?;
        writer
            .write_image_data(&pixels)
            .map_err(|e| format!("PNG : {e}"))?;
    }
    Ok(out)
}

/// SVG minimal : un rectangle par module, net à l'impression, quelques Ko.
pub fn to_svg(qr: &Qr, quiet: u32) -> String {
    let total = qr.total(quiet) as f64;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\">\n<rect width=\"{total}\" height=\"{total}\" fill=\"#ffffff\"/>\n<g fill=\"#101014\">\n"
    );
    for y in 0..qr.width {
        for x in 0..qr.width {
            if qr.is_dark(x, y) {
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\"/>\n",
                    x + quiet as usize,
                    y + quiet as usize
                ));
            }
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plus_de_correction_plus_de_modules() {
        let low = encode("https://example.org/un-lien-un-peu-long", Level::L).unwrap();
        let high = encode("https://example.org/un-lien-un-peu-long", Level::H).unwrap();
        assert!(high.width > low.width);
        assert!(low.width >= 21);
    }

    #[test]
    fn texte_trop_long_refuse() {
        assert!(encode(&"x".repeat(4000), Level::H).is_err());
    }

    #[test]
    fn png_valide() {
        let qr = encode("bonjour", Level::M).unwrap();
        let png = to_png(&qr, 4, 4).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    }

    #[test]
    fn png_contient_la_zone_de_silence() {
        let qr = encode("bonjour", Level::M).unwrap();
        let png = to_png(&qr, 1, 4).unwrap();
        let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]) as usize;
        assert_eq!(width, qr.width + 8);
    }

    #[test]
    fn svg_un_rectangle_par_module() {
        let qr = encode("bonjour", Level::M).unwrap();
        let svg = to_svg(&qr, 4);
        assert!(svg.starts_with("<svg"));
        let dark = (0..qr.width)
            .flat_map(|y| (0..qr.width).map(move |x| (x, y)))
            .filter(|(x, y)| qr.is_dark(*x, *y))
            .count();
        assert_eq!(svg.matches("<rect").count(), dark + 1);
    }
}
