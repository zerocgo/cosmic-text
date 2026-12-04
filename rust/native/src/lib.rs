#[scarf::bridge]
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub mod cosmictext {
    use std::sync::{Mutex, PoisonError};

    use cosmic_text as ct;
    use scarf::OwnedBytes;

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Metrics {
        pub font_size: f32,
        pub line_height: f32,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LayoutSize {
        pub width: f32,
        pub height: f32,
        pub line_count: usize,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Color {
        pub r: u8,
        pub g: u8,
        pub b: u8,
        pub a: u8,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Wrap {
        None,
        Glyph,
        Word,
        WordOrGlyph,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Align {
        Left,
        Right,
        Center,
        Justified,
        End,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Weight {
        Thin,
        ExtraLight,
        Light,
        Normal,
        Medium,
        SemiBold,
        Bold,
        ExtraBold,
        Black,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Style {
        Normal,
        Italic,
        Oblique,
    }

    #[scarf(export)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum CosmicError {
        InvalidDimensions { width: u32, height: u32 },
        BufferTooSmall { need: usize, got: usize },
        Font(String),
    }

    #[scarf(record)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Attrs {
        pub family: Option<String>,
        pub weight: Weight,
        pub style: Style,
        pub monospace: bool,
    }

    #[scarf(record)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct PositionedGlyph {
        pub line_index: usize,
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub start: usize,
        pub end: usize,
    }

    #[scarf(object)]
    pub struct FontSystem {
        inner: Mutex<ct::FontSystem>,
        cache: Mutex<ct::SwashCache>,
    }

    fn sanitize_metrics(metrics: Metrics) -> ct::Metrics {
        let font_size = if metrics.font_size.is_finite() && metrics.font_size > 0.0 {
            metrics.font_size
        } else {
            14.0
        };
        let line_height = if metrics.line_height.is_finite() && metrics.line_height > 0.0 {
            metrics.line_height
        } else {
            font_size * 1.2
        };
        ct::Metrics::new(font_size, line_height)
    }

    fn to_wrap(wrap: Wrap) -> ct::Wrap {
        match wrap {
            Wrap::None => ct::Wrap::None,
            Wrap::Glyph => ct::Wrap::Glyph,
            Wrap::Word => ct::Wrap::Word,
            Wrap::WordOrGlyph => ct::Wrap::WordOrGlyph,
        }
    }

    fn to_align(align: Align) -> ct::Align {
        match align {
            Align::Left => ct::Align::Left,
            Align::Right => ct::Align::Right,
            Align::Center => ct::Align::Center,
            Align::Justified => ct::Align::Justified,
            Align::End => ct::Align::End,
        }
    }

    fn to_weight(weight: Weight) -> ct::Weight {
        match weight {
            Weight::Thin => ct::Weight::THIN,
            Weight::ExtraLight => ct::Weight::EXTRA_LIGHT,
            Weight::Light => ct::Weight::LIGHT,
            Weight::Normal => ct::Weight::NORMAL,
            Weight::Medium => ct::Weight::MEDIUM,
            Weight::SemiBold => ct::Weight::SEMIBOLD,
            Weight::Bold => ct::Weight::BOLD,
            Weight::ExtraBold => ct::Weight::EXTRA_BOLD,
            Weight::Black => ct::Weight::BLACK,
        }
    }

    fn to_style(style: Style) -> ct::Style {
        match style {
            Style::Normal => ct::Style::Normal,
            Style::Italic => ct::Style::Italic,
            Style::Oblique => ct::Style::Oblique,
        }
    }

    fn build_attrs(attrs: &Attrs) -> ct::Attrs<'_> {
        let mut out = ct::Attrs::new()
            .weight(to_weight(attrs.weight))
            .style(to_style(attrs.style));
        if let Some(family) = attrs.family.as_deref()
            && !family.is_empty()
        {
            out = out.family(ct::Family::Name(family));
        } else if attrs.monospace {
            out = out.family(ct::Family::Monospace);
        }
        out
    }

    fn build_buffer(
        fs: &mut ct::FontSystem,
        text: &str,
        metrics: Metrics,
        width: Option<f32>,
        height: Option<f32>,
        wrap: Wrap,
        align: Option<Align>,
        attrs: &Attrs,
    ) -> ct::Buffer {
        let mut buffer = ct::Buffer::new(fs, sanitize_metrics(metrics));
        buffer.set_wrap(to_wrap(wrap));
        buffer.set_size(width, height);
        let ct_attrs = build_attrs(attrs);
        buffer.set_text(text, &ct_attrs, ct::Shaping::Advanced, align.map(to_align));
        buffer.shape_until_scroll(fs, false);
        buffer
    }

    fn empty_layout_size(text: &str, metrics: Metrics) -> LayoutSize {
        if text.is_empty() {
            return LayoutSize {
                width: 0.0,
                height: 0.0,
                line_count: 0,
            };
        }
        let m = sanitize_metrics(metrics);
        let line_count = text.split('\n').count();
        LayoutSize {
            width: 0.0,
            height: line_count as f32 * m.line_height,
            line_count,
        }
    }

    fn compute_layout_size(buffer: &ct::Buffer) -> LayoutSize {
        let mut max_w: f32 = 0.0;
        let mut total_h: f32 = 0.0;
        let mut line_count: usize = 0;
        for run in buffer.layout_runs() {
            max_w = max_w.max(run.line_w);
            total_h = total_h.max(run.line_top + run.line_height);
            line_count += 1;
        }
        LayoutSize {
            width: max_w,
            height: total_h,
            line_count,
        }
    }

    #[inline]
    fn blend_pixel(dst: &mut [u8], sr: u8, sg: u8, sb: u8, sa: u8) {
        if sa == 0 {
            return;
        }
        if sa == 255 {
            dst[0] = sr;
            dst[1] = sg;
            dst[2] = sb;
            dst[3] = 255;
            return;
        }
        let sa16 = u16::from(sa);
        let inv = 255 - sa16;
        let sp_r = (u16::from(sr) * sa16 + 127) / 255;
        let sp_g = (u16::from(sg) * sa16 + 127) / 255;
        let sp_b = (u16::from(sb) * sa16 + 127) / 255;

        let out_r = sp_r + (u16::from(dst[0]) * inv + 127) / 255;
        let out_g = sp_g + (u16::from(dst[1]) * inv + 127) / 255;
        let out_b = sp_b + (u16::from(dst[2]) * inv + 127) / 255;
        let out_a = sa16 + (u16::from(dst[3]) * inv + 127) / 255;

        dst[0] = out_r.min(255) as u8;
        dst[1] = out_g.min(255) as u8;
        dst[2] = out_b.min(255) as u8;
        dst[3] = out_a.min(255) as u8;
    }

    fn rgba_byte_len(width: u32, height: u32) -> Result<usize, CosmicError> {
        if width == 0 || height == 0 {
            return Err(CosmicError::InvalidDimensions { width, height });
        }
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(CosmicError::InvalidDimensions { width, height })
    }

    impl FontSystem {
        #[scarf(export)]
        pub fn new() -> Self {
            Self {
                inner: Mutex::new(ct::FontSystem::new()),
                cache: Mutex::new(ct::SwashCache::new()),
            }
        }

        #[scarf(export)]
        pub fn new_empty() -> Self {
            Self {
                inner: Mutex::new(ct::FontSystem::new_with_locale_and_db(
                    "en-US".to_string(),
                    ct::fontdb::Database::new(),
                )),
                cache: Mutex::new(ct::SwashCache::new()),
            }
        }

        #[scarf(export)]
        pub fn load_font_bytes(&self, data: &[u8]) {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            fs.db_mut().load_font_data(data.to_vec());
        }

        #[scarf(export)]
        pub fn load_font_file(&self, path: &str) -> Result<(), CosmicError> {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            fs.db_mut()
                .load_font_file(path)
                .map_err(|e| CosmicError::Font(e.to_string()))
        }

        #[scarf(export)]
        pub fn font_face_count(&self) -> usize {
            let fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            fs.db().len()
        }

        #[scarf(export)]
        pub fn measure(
            &self,
            text: &str,
            metrics: Metrics,
            max_width: f32,
            wrap: Wrap,
            attrs: Attrs,
        ) -> LayoutSize {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            if fs.db().is_empty() {
                return empty_layout_size(text, metrics);
            }
            let width = (max_width.is_finite() && max_width > 0.0).then_some(max_width);
            let buffer = build_buffer(&mut fs, text, metrics, width, None, wrap, None, &attrs);
            compute_layout_size(&buffer)
        }

        #[scarf(export)]
        pub fn render_rgba_into(
            &self,
            text: &str,
            metrics: Metrics,
            width: u32,
            height: u32,
            wrap: Wrap,
            align: Align,
            color: Color,
            attrs: Attrs,
            dst: &mut [u8],
        ) -> Result<LayoutSize, CosmicError> {
            let byte_len = rgba_byte_len(width, height)?;
            if dst.len() < byte_len {
                return Err(CosmicError::BufferTooSmall {
                    need: byte_len,
                    got: dst.len(),
                });
            }
            let target = &mut dst[..byte_len];
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            if fs.db().is_empty() {
                return Ok(empty_layout_size(text, metrics));
            }
            let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buffer = build_buffer(
                &mut fs,
                text,
                metrics,
                Some(width as f32),
                Some(height as f32),
                wrap,
                Some(align),
                &attrs,
            );
            let layout = compute_layout_size(&buffer);
            let stride = width as usize * 4;
            buffer.draw(
                &mut fs,
                &mut cache,
                ct::Color::rgba(color.r, color.g, color.b, color.a),
                |x, y, w, h, px_color| {
                    let sa = px_color.a();
                    if sa == 0 || w == 0 || h == 0 {
                        return;
                    }
                    let x0 = x.max(0);
                    let y0 = y.max(0);
                    let x1 = i64::from(x)
                        .saturating_add(i64::from(w))
                        .min(i64::from(width));
                    let y1 = i64::from(y)
                        .saturating_add(i64::from(h))
                        .min(i64::from(height));
                    if x1 <= i64::from(x0) || y1 <= i64::from(y0) {
                        return;
                    }
                    let sr = px_color.r();
                    let sg = px_color.g();
                    let sb = px_color.b();
                    for py in (y0 as usize)..(y1 as usize) {
                        let row = &mut target[py * stride..(py + 1) * stride];
                        for px in (x0 as usize)..(x1 as usize) {
                            let off = px * 4;
                            blend_pixel(&mut row[off..off + 4], sr, sg, sb, sa);
                        }
                    }
                },
            );
            Ok(layout)
        }

        #[scarf(export)]
        pub fn render_rgba(
            &self,
            text: &str,
            metrics: Metrics,
            width: u32,
            height: u32,
            wrap: Wrap,
            align: Align,
            color: Color,
            attrs: Attrs,
        ) -> Result<OwnedBytes, CosmicError> {
            let byte_len = rgba_byte_len(width, height)?;
            let mut buf = vec![0u8; byte_len];
            self.render_rgba_into(
                text, metrics, width, height, wrap, align, color, attrs, &mut buf,
            )?;
            Ok(OwnedBytes::new(buf))
        }

        #[scarf(export)]
        pub fn layout_glyphs(
            &self,
            text: &str,
            metrics: Metrics,
            max_width: f32,
            wrap: Wrap,
            attrs: Attrs,
        ) -> Vec<PositionedGlyph> {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            if fs.db().is_empty() {
                return Vec::new();
            }
            let width = (max_width.is_finite() && max_width > 0.0).then_some(max_width);
            let buffer = build_buffer(&mut fs, text, metrics, width, None, wrap, None, &attrs);
            let mut glyphs = Vec::new();
            for run in buffer.layout_runs() {
                for g in run.glyphs {
                    glyphs.push(PositionedGlyph {
                        line_index: run.line_i,
                        x: g.x,
                        y: run.line_y + g.y,
                        w: g.w,
                        start: g.start,
                        end: g.end,
                    });
                }
            }
            glyphs
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cosmictext::{
        Align, Attrs, Color, CosmicError, FontSystem, Metrics, Style, Weight, Wrap,
    };

    fn default_attrs() -> Attrs {
        Attrs {
            family: None,
            weight: Weight::Normal,
            style: Style::Normal,
            monospace: false,
        }
    }

    #[test]
    fn empty_font_system_counts_and_errors() {
        let fs = FontSystem::new_empty();
        assert_eq!(fs.font_face_count(), 0);

        let metrics = Metrics {
            font_size: 16.0,
            line_height: 20.0,
        };
        let size = fs.measure("hello\nworld", metrics, 0.0, Wrap::Word, default_attrs());
        assert_eq!(size.line_count, 2);
        assert!(size.height >= 40.0);

        let err = fs
            .render_rgba_into(
                "hi",
                metrics,
                0,
                16,
                Wrap::Word,
                Align::Left,
                Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                default_attrs(),
                &mut [],
            )
            .unwrap_err();
        assert_eq!(
            err,
            CosmicError::InvalidDimensions {
                width: 0,
                height: 16
            }
        );

        let mut small = [0u8; 8];
        let err = fs
            .render_rgba_into(
                "hi",
                metrics,
                10,
                10,
                Wrap::Word,
                Align::Left,
                Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                default_attrs(),
                &mut small,
            )
            .unwrap_err();
        assert_eq!(err, CosmicError::BufferTooSmall { need: 400, got: 8 });

        let err = fs.load_font_file("/nonexistent/path/font.ttf").unwrap_err();
        assert!(matches!(err, CosmicError::Font(_)));
    }

    #[test]
    fn system_font_measure_layout_and_render() {
        let fs = FontSystem::new();
        let metrics = Metrics {
            font_size: 16.0,
            line_height: 20.0,
        };
        let layout = fs.measure(
            "Hello cosmic-text",
            metrics,
            200.0,
            Wrap::Word,
            default_attrs(),
        );
        assert!(layout.line_count >= 1);
        assert!(layout.height >= 20.0);

        let glyphs = fs.layout_glyphs("Hello", metrics, 200.0, Wrap::Word, default_attrs());
        let rgba = fs
            .render_rgba(
                "Hello",
                metrics,
                128,
                32,
                Wrap::Word,
                Align::Left,
                Color {
                    r: 255,
                    g: 128,
                    b: 64,
                    a: 255,
                },
                default_attrs(),
            )
            .unwrap();
        assert_eq!(rgba.len(), 128 * 32 * 4);

        if fs.font_face_count() > 0 {
            assert!(layout.width > 0.0);
            assert!(!glyphs.is_empty());
            let non_zero_alpha = rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0);
            assert!(non_zero_alpha, "expected rendered glyph pixels");
        }
    }
}
