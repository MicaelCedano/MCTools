//! Escritura de PDF de las etiquetas (4×3 pulgadas por página).

use super::fonts::{cp1252, Face, StdFont, TtfFont};
use super::layout::{ImageData, Op, Page};
use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

struct RefAlloc(i32);
impl RefAlloc {
    fn next(&mut self) -> Ref {
        self.0 += 1;
        Ref::new(self.0)
    }
}

/// Fuente usada en el documento.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum FontKey {
    Ttf(usize),
    Std(&'static str),
    Zapf,
}

struct TtfUse {
    font: Arc<TtfFont>,
    glyphs: BTreeSet<u16>,
    /// gid -> carácter (para ToUnicode)
    chars: BTreeMap<u16, char>,
}

fn ttf_key(f: &Arc<TtfFont>) -> usize {
    Arc::as_ptr(f) as usize
}

fn pdf_name(i: usize) -> Vec<u8> {
    format!("F{}", i + 1).into_bytes()
}

/// Genera el PDF de las páginas dadas.
pub fn write_pdf(pages: &[Page]) -> Vec<u8> {
    let mut alloc = RefAlloc(0);
    let catalog_id = alloc.next();
    let tree_id = alloc.next();
    let mut pdf = Pdf::new();

    // 1) Recolectar fuentes y glifos usados.
    let mut ttf_uses: BTreeMap<usize, TtfUse> = BTreeMap::new();
    let mut font_keys: Vec<FontKey> = Vec::new();
    let add_key = |k: FontKey, keys: &mut Vec<FontKey>| {
        if !keys.contains(&k) {
            keys.push(k);
        }
    };
    for page in pages {
        for op in &page.ops {
            if let Op::Text { face, text, .. } = op {
                match face {
                    Face::Ttf(f) => {
                        let u = ttf_uses.entry(ttf_key(f)).or_insert_with(|| TtfUse {
                            font: f.clone(),
                            glyphs: BTreeSet::new(),
                            chars: BTreeMap::new(),
                        });
                        let fc = f.face();
                        for c in text.chars() {
                            let g = f.glyph(&fc, c);
                            u.glyphs.insert(g);
                            u.chars.entry(g).or_insert(c);
                        }
                        add_key(FontKey::Ttf(ttf_key(f)), &mut font_keys);
                    }
                    Face::Std(s) => {
                        add_key(FontKey::Std(s.base_name()), &mut font_keys);
                        if text.chars().any(|c| cp1252(c).is_none()) {
                            add_key(FontKey::Zapf, &mut font_keys);
                        }
                    }
                }
            }
        }
    }

    // 2) Subconjuntos de las fuentes TrueType: gid original -> gid nuevo.
    let mut remaps: HashMap<usize, subsetter::GlyphRemapper> = HashMap::new();
    for (k, u) in &ttf_uses {
        let glyphs: Vec<u16> = u.glyphs.iter().copied().collect();
        remaps.insert(*k, subsetter::GlyphRemapper::new_from_glyphs_sorted(&glyphs));
    }

    // 3) Escribir fuentes.
    let mut font_refs: Vec<(FontKey, Ref)> = Vec::new();
    for key in &font_keys {
        let id = alloc.next();
        match key {
            FontKey::Std(name) => {
                let mut f = pdf.type1_font(id);
                f.base_font(Name(name.as_bytes()));
                f.encoding_predefined(Name(b"WinAnsiEncoding"));
            }
            FontKey::Zapf => {
                pdf.type1_font(id).base_font(Name(b"ZapfDingbats"));
            }
            FontKey::Ttf(k) => {
                let u = &ttf_uses[k];
                let remap = &remaps[k];
                let face = u.font.face();
                let cid_id = alloc.next();
                let desc_id = alloc.next();
                let file_id = alloc.next();
                let cmap_id = alloc.next();
                let base = format!("AAAAAA+{}", sanitize_ps_name(&u.font.name));

                pdf.type0_font(id)
                    .base_font(Name(base.as_bytes()))
                    .encoding_predefined(Name(b"Identity-H"))
                    .descendant_font(cid_id)
                    .to_unicode(cmap_id);

                let mut cid = pdf.cid_font(cid_id);
                cid.subtype(CidFontType::Type2);
                cid.base_font(Name(base.as_bytes()));
                cid.system_info(SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 });
                cid.font_descriptor(desc_id);
                cid.cid_to_gid_map_predefined(Name(b"Identity"));
                {
                    let mut w = cid.widths();
                    for &g in &u.glyphs {
                        let new = remap.get(g).unwrap_or(0);
                        w.consecutive(new, [u.font.glyph_width(&face, g) as f32]);
                    }
                }
                cid.finish();

                let upem = face.units_per_em() as f32;
                let s = 1000.0 / upem;
                let bbox = face.global_bounding_box();
                let mut desc = pdf.font_descriptor(desc_id);
                desc.name(Name(base.as_bytes()))
                    .flags(FontFlags::NON_SYMBOLIC)
                    .bbox(Rect::new(
                        bbox.x_min as f32 * s,
                        bbox.y_min as f32 * s,
                        bbox.x_max as f32 * s,
                        bbox.y_max as f32 * s,
                    ))
                    .italic_angle(0.0)
                    .ascent(face.ascender() as f32 * s)
                    .descent(face.descender() as f32 * s)
                    .cap_height(face.capital_height().unwrap_or(face.ascender()) as f32 * s)
                    .stem_v(80.0)
                    .font_file2(file_id);
                desc.finish();

                let subset = subsetter::subset(&u.font.data, 0, remap).unwrap_or_else(|_| u.font.data.clone());
                let compressed = compress_to_vec_zlib(&subset, 6);
                pdf.stream(file_id, &compressed)
                    .filter(Filter::FlateDecode)
                    .pair(Name(b"Length1"), subset.len() as i32);

                // ToUnicode
                let mut cmap = String::from(
                    "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
                );
                let entries: Vec<(u16, char)> = u
                    .chars
                    .iter()
                    .map(|(g, c)| (remap.get(*g).unwrap_or(0), *c))
                    .collect();
                for chunk in entries.chunks(100) {
                    cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
                    for (g, c) in chunk {
                        let mut buf = [0u16; 2];
                        let hex: String = c.encode_utf16(&mut buf).iter().map(|u| format!("{:04X}", u)).collect();
                        cmap.push_str(&format!("<{:04X}> <{}>\n", g, hex));
                    }
                    cmap.push_str("endbfchar\n");
                }
                cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
                pdf.stream(cmap_id, cmap.as_bytes());
            }
        }
        font_refs.push((key.clone(), id));
    }
    let font_index = |k: &FontKey| font_refs.iter().position(|(kk, _)| kk == k).unwrap();

    // 4) Imágenes (una sola vez por imagen distinta).
    let mut image_refs: Vec<(usize, Ref)> = Vec::new();
    for page in pages {
        for op in &page.ops {
            if let Op::Image { image, .. } = op {
                if image_refs.iter().any(|(k, _)| *k == image.key()) {
                    continue;
                }
                let id = alloc.next();
                write_image(&mut pdf, &mut alloc, id, image);
                image_refs.push((image.key(), id));
            }
        }
    }
    let image_index = |k: usize| image_refs.iter().position(|(kk, _)| *kk == k).unwrap();

    // 5) Páginas.
    let mut page_ids = Vec::new();
    for page in pages {
        let page_id = alloc.next();
        let content_id = alloc.next();
        page_ids.push(page_id);

        let mut used_fonts: BTreeSet<usize> = BTreeSet::new();
        let mut used_images: BTreeSet<usize> = BTreeSet::new();
        let mut content = Content::new();
        for op in &page.ops {
            match op {
                Op::Image { image, x, y, w, h } => {
                    let idx = image_index(image.key());
                    used_images.insert(idx);
                    content.save_state();
                    content.transform([*w as f32, 0.0, 0.0, *h as f32, *x as f32, *y as f32]);
                    let name = format!("Im{}", idx + 1);
                    content.x_object(Name(name.as_bytes()));
                    content.restore_state();
                }
                Op::Text { face, size, x, y, text, gray } => {
                    content.set_fill_gray(*gray as f32);
                    match face {
                        Face::Ttf(f) => {
                            let key = FontKey::Ttf(ttf_key(f));
                            let idx = font_index(&key);
                            used_fonts.insert(idx);
                            let remap = &remaps[&ttf_key(f)];
                            let fc = f.face();
                            let mut bytes = Vec::new();
                            for c in text.chars() {
                                let g = remap.get(f.glyph(&fc, c)).unwrap_or(0);
                                bytes.extend_from_slice(&g.to_be_bytes());
                            }
                            content.begin_text();
                            content.set_font(Name(&pdf_name(idx)), *size as f32);
                            content.next_line(*x as f32, *y as f32);
                            content.show(Str(&bytes));
                            content.end_text();
                        }
                        Face::Std(s) => {
                            draw_std_text(&mut content, *s, *size, *x, *y, text, &font_index, &mut used_fonts);
                        }
                    }
                    if *gray != 0.0 {
                        content.set_fill_gray(0.0);
                    }
                }
            }
        }
        let data = compress_to_vec_zlib(&content.finish(), 6);
        pdf.stream(content_id, &data).filter(Filter::FlateDecode);

        let mut p = pdf.page(page_id);
        p.media_box(Rect::new(0.0, 0.0, page.width as f32, page.height as f32));
        p.parent(tree_id);
        p.contents(content_id);
        {
            let mut res = p.resources();
            {
                let mut fonts = res.fonts();
                for idx in &used_fonts {
                    fonts.pair(Name(&pdf_name(*idx)), font_refs[*idx].1);
                }
            }
            {
                let mut xo = res.x_objects();
                for idx in &used_images {
                    let name = format!("Im{}", idx + 1);
                    xo.pair(Name(name.as_bytes()), image_refs[*idx].1);
                }
            }
        }
        p.finish();
    }

    pdf.catalog(catalog_id).pages(tree_id);
    pdf.pages(tree_id).kids(page_ids.iter().copied()).count(page_ids.len() as i32);
    let info_id = alloc.next();
    pdf.document_info(info_id).producer(pdf_writer::TextStr("McTools")).creator(pdf_writer::TextStr("McTools"));
    pdf.finish()
}

#[allow(clippy::too_many_arguments)]
fn draw_std_text(
    content: &mut Content,
    font: StdFont,
    size: f64,
    x: f64,
    y: f64,
    text: &str,
    font_index: &dyn Fn(&FontKey) -> usize,
    used: &mut BTreeSet<usize>,
) {
    // Agrupar en tramos codificables en WinAnsi y tramos de sustitución (ZapfDingbats).
    let main_idx = font_index(&FontKey::Std(font.base_name()));
    let face = Face::Std(font);
    let mut pen = x;
    let mut run: Vec<u8> = Vec::new();
    let mut run_missing = false;
    let mut run_start = x;
    let flush = |content: &mut Content, run: &mut Vec<u8>, missing: bool, start: f64, used: &mut BTreeSet<usize>| {
        if run.is_empty() {
            return;
        }
        let idx = if missing { font_index(&FontKey::Zapf) } else { main_idx };
        used.insert(idx);
        content.begin_text();
        content.set_font(Name(&pdf_name(idx)), size as f32);
        content.next_line(start as f32, y as f32);
        content.show(Str(run));
        content.end_text();
        run.clear();
    };
    for (c, adv) in text.chars().zip(face.char_advances(text)) {
        let enc = cp1252(c);
        let missing = enc.is_none();
        if missing != run_missing {
            flush(content, &mut run, run_missing, run_start, used);
            run_missing = missing;
            run_start = pen;
        }
        run.push(enc.unwrap_or(b'n'));
        pen += adv * size * 0.001;
    }
    flush(content, &mut run, run_missing, run_start, used);
}

fn write_image(pdf: &mut Pdf, alloc: &mut RefAlloc, id: Ref, image: &ImageData) {
    match image {
        ImageData::Gray(g) => {
            let data = compress_to_vec_zlib(&g.pixels, 6);
            let mut x = pdf.image_xobject(id, &data);
            x.filter(Filter::FlateDecode);
            x.width(g.width as i32);
            x.height(g.height as i32);
            x.color_space().device_gray();
            x.bits_per_component(8);
        }
        ImageData::Rgba(img) => {
            let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
            let has_alpha = img.pixels().any(|p| p[3] != 255);
            let mask_id = if has_alpha { Some(alloc.next()) } else { None };
            let data = compress_to_vec_zlib(&rgb, 6);
            let mut x = pdf.image_xobject(id, &data);
            x.filter(Filter::FlateDecode);
            x.width(img.width() as i32);
            x.height(img.height() as i32);
            x.color_space().device_rgb();
            x.bits_per_component(8);
            if let Some(m) = mask_id {
                x.s_mask(m);
            }
            x.finish();
            if let Some(m) = mask_id {
                let alpha: Vec<u8> = img.pixels().map(|p| p[3]).collect();
                let data = compress_to_vec_zlib(&alpha, 6);
                let mut s = pdf.image_xobject(m, &data);
                s.filter(Filter::FlateDecode);
                s.width(img.width() as i32);
                s.height(img.height() as i32);
                s.color_space().device_gray();
                s.bits_per_component(8);
            }
        }
    }
}

fn sanitize_ps_name(n: &str) -> String {
    n.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

/// Guarda el PDF en un archivo temporal y devuelve su ruta.
pub fn write_temp_pdf(pages: &[Page], prefix: &str) -> std::io::Result<std::path::PathBuf> {
    let bytes = write_pdf(pages);
    let dir = std::env::temp_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = dir.join(format!("{prefix}{}_{stamp}.pdf", std::process::id()));
    std::fs::write(&path, bytes)?;
    Ok(path)
}
