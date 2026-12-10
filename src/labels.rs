//! Planches d'étiquettes A4 en PDF vectoriel : chaque module du QR est un rectangle,
//! donc net à toutes les tailles, et le fichier reste minuscule.

use crate::qr::Qr;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};

/// Millimètres -> points PDF (1 pouce = 25,4 mm = 72 pt).
pub const MM: f64 = 72.0 / 25.4;
pub const A4_W: f64 = 210.0 * MM;
pub const A4_H: f64 = 297.0 * MM;

/// Zone de silence normalisée du QR (4 modules, spécification).
pub const QUIET: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub cols: u32,
    pub rows: u32,
    pub margin: f64,
    pub gap: f64,
    pub qr: f64,
    pub caption: bool,
    pub font: f64,
}

impl Default for Sheet {
    fn default() -> Self {
        Sheet {
            cols: 3,
            rows: 8,
            margin: 10.0,
            gap: 3.0,
            qr: 40.0,
            caption: true,
            font: 7.0,
        }
    }
}

impl Sheet {
    pub fn per_page(&self) -> usize {
        (self.cols.max(1) * self.rows.max(1)) as usize
    }

    pub fn pages(&self, count: usize) -> usize {
        count.div_ceil(self.per_page().max(1))
    }

    pub fn cell_size(&self) -> (f64, f64) {
        let cols = self.cols.max(1) as f64;
        let rows = self.rows.max(1) as f64;
        (
            (A4_W - 2.0 * self.margin * MM - (cols - 1.0) * self.gap * MM) / cols,
            (A4_H - 2.0 * self.margin * MM - (rows - 1.0) * self.gap * MM) / rows,
        )
    }

    /// Coin inférieur gauche de la cellule `index` (repère PDF, origine en bas).
    pub fn cell(&self, index: usize) -> (f64, f64) {
        let cols = self.cols.max(1) as usize;
        let rows = self.rows.max(1) as usize;
        let (cell_w, cell_h) = self.cell_size();

        let slot = index % self.per_page();
        let col = slot % cols;
        let row = (slot / cols) % rows;

        let x = self.margin * MM + col as f64 * (cell_w + self.gap * MM);
        let y_top = A4_H - self.margin * MM - row as f64 * (cell_h + self.gap * MM);
        (x, y_top - cell_h)
    }
}

pub struct Item {
    pub qr: Qr,
    pub caption: String,
}

/// Texte -> octets WinAnsi, avec les trois caractères à échapper dans un flux PDF.
fn escape_winansi(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        let code = c as u32;
        let byte = if code < 256 { code as u8 } else { b'?' };
        match byte {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'(' => out.extend_from_slice(b"\\("),
            b')' => out.extend_from_slice(b"\\)"),
            b'\n' | b'\r' => out.push(b' '),
            _ => out.push(byte),
        }
    }
    out
}

/// Écrit une planche. Retourne le nombre de pages.
pub fn write_pdf(path: &std::path::Path, items: &[Item], sheet: &Sheet) -> Result<usize, String> {
    if items.is_empty() {
        return Err("aucune étiquette".to_string());
    }

    let pages = sheet.pages(items.len());
    let per = sheet.per_page();
    let (cell_w, cell_h) = sheet.cell_size();

    // Identifiants fixes : 3 = arbre des pages, 5 = police, 6 = catalogue.
    let pages_id: ObjectId = (3, 0);
    let font_id: ObjectId = (5, 0);
    let mut next_id = 10u32;

    let mut doc = Document::with_version("1.5");
    let mut kids: Vec<Object> = Vec::new();

    for page_index in 0..pages {
        let slice = &items[page_index * per..usize::min((page_index + 1) * per, items.len())];
        let mut content: Vec<u8> = Vec::new();
        content.extend_from_slice(b"0 0 0 rg\n");

        for (slot, item) in slice.iter().enumerate() {
            let index = page_index * per + slot;
            let (cx, cy) = sheet.cell(index);

            // QR centré horizontalement, en haut de la cellule, 2 mm de respiration.
            let qr_mm = sheet.qr.min(cell_w / MM).min(cell_h / MM - 6.0).max(10.0);
            let qr = qr_mm * MM;
            let x0 = cx + (cell_w - qr) / 2.0;
            let y0 = cy + cell_h - 2.0 * MM - qr;

            let modules = item.qr.total(QUIET) as f64;
            let m = qr / modules;
            for row in 0..item.qr.width {
                for col in 0..item.qr.width {
                    if !item.qr.is_dark(col, row) {
                        continue;
                    }
                    let mx = x0 + (col as f64 + QUIET as f64) * m;
                    let my = y0 + qr - (row as f64 + QUIET as f64 + 1.0) * m;
                    content.extend_from_slice(
                        format!("{mx:.3} {my:.3} {:.3} {:.3} re\n", m + 0.02, m + 0.02)
                            .as_bytes(),
                    );
                }
            }
            content.extend_from_slice(b"f\n");

            if sheet.caption && !item.caption.is_empty() {
                let text = escape_winansi(&item.caption);
                // Largeur approximative de Helvetica : 0,5 em par caractère.
                let width = text.len() as f64 * sheet.font * 0.5;
                let tx = cx + (cell_w - width) / 2.0;
                let ty = (y0 - 3.0 * MM).max(2.0 * MM);
                content.extend_from_slice(
                    format!("BT /F1 {:.1} Tf {tx:.2} {ty:.2} Td (", sheet.font).as_bytes(),
                );
                content.extend_from_slice(&text);
                content.extend_from_slice(b") Tj ET\n");
            }
        }
        content.extend_from_slice(b"Q\n");

        let content_id: ObjectId = (next_id, 0);
        next_id += 1;
        let page_id: ObjectId = (next_id, 0);
        next_id += 1;

        doc.objects.insert(
            content_id,
            Object::Stream(Stream::new(dictionary! {}, content)),
        );
        doc.objects.insert(
            page_id,
            Object::Dictionary(dictionary! {
                "Type" => "Page",
                "Parent" => Object::Reference(pages_id),
                "MediaBox" => vec![Object::Integer(0), Object::Integer(0), Object::Real(A4_W), Object::Real(A4_H)],
                "Contents" => content_id,
                "Resources" => dictionary! {
                    "Font" => dictionary! { "F1" => font_id },
                },
            }),
        );
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => pages as i64,
        }),
    );
    doc.objects.insert(
        (6, 0),
        Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
        }),
    );
    doc.trailer.set("Root", Object::Reference((6, 0)));
    doc.objects.insert(
        font_id,
        Object::Dictionary(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        }),
    );

    doc.compress();
    doc.save(path)
        .map_err(|e| format!("écriture impossible : {e}"))?;
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr;

    fn items(n: usize) -> Vec<Item> {
        (0..n)
            .map(|i| Item {
                qr: qr::encode(&format!("https://example.org/{i}"), qr::Level::M).unwrap(),
                caption: format!("Ligne {i}"),
            })
            .collect()
    }

    #[test]
    fn nombre_de_pages() {
        let sheet = Sheet::default();
        assert_eq!(sheet.per_page(), 24);
        assert_eq!(sheet.pages(1), 1);
        assert_eq!(sheet.pages(24), 1);
        assert_eq!(sheet.pages(25), 2);
    }

    #[test]
    fn cellules_dans_la_page() {
        let sheet = Sheet::default();
        let (cw, ch) = sheet.cell_size();
        for index in 0..sheet.per_page() {
            let (x, y) = sheet.cell(index);
            assert!(x >= 0.0 && y >= 0.0);
            assert!(x + cw <= A4_W + 0.001, "cellule {index} dépasse à droite");
            assert!(y + ch <= A4_H + 0.001, "cellule {index} dépasse en haut");
        }
    }

    #[test]
    fn pdf_ecrit_et_relu() {
        let dir = std::env::temp_dir().join(format!("timbre-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("planche.pdf");

        let pages = write_pdf(&path, &items(30), &Sheet::default()).unwrap();
        assert_eq!(pages, 2);

        let doc = lopdf::Document::load(&path).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        assert!(std::fs::metadata(&path).unwrap().len() > 1000);
    }
}
