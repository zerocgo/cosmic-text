package cosmictext

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	scarf "github.com/ekesti/scarf/runtime"
)

func testLibPath(t testing.TB) string {
	t.Helper()
	if p := os.Getenv("SCARF_TEST_LIB"); p != "" {
		return p
	}
	return filepath.Join("target", "release", scarf.PlatformLibFilename(DefaultLibName))
}

func initDefaultForTest(t testing.TB) {
	t.Helper()
	SetDefaultOptions(scarf.WithPath(testLibPath(t)))
	if err := Init(); err != nil {
		t.Fatalf("Init: %v", err)
	}
}

func TestEmptyFontSystemAndErrors(t *testing.T) {
	initDefaultForTest(t)

	fs := FontSystemNewEmpty()
	defer fs.Close()

	if got := fs.FontFaceCount(); got != 0 {
		t.Fatalf("FontFaceCount = %d, want 0", got)
	}

	metrics := Metrics{FontSize: 16, LineHeight: 20}
	sz := fs.Measure("hello\nworld", metrics, 0, WrapWord{}, DefaultAttrs())
	if sz.LineCount != 2 || sz.Height < 40 {
		t.Fatalf("Measure = %+v, want 2 lines with height >= 40", sz)
	}

	if glyphs := fs.LayoutGlyphs("hello", metrics, 100, WrapWord{}, DefaultAttrs()); len(glyphs) != 0 {
		t.Fatalf("expected 0 glyphs for empty font system, got %d", len(glyphs))
	}

	// Invalid bytes do not crash and leave face count unchanged.
	fs.LoadFontBytes([]byte("not a font"))
	if got := fs.FontFaceCount(); got != 0 {
		t.Fatalf("FontFaceCount after invalid bytes = %d, want 0", got)
	}

	white := Color{R: 255, G: 255, B: 255, A: 255}

	// BufferTooSmall typed error.
	_, err := fs.RenderRgbaInto("hi", metrics, 16, 16, WrapWord{}, AlignLeft{}, white, DefaultAttrs(), make([]byte, 8))
	var tooSmall CosmicErrorBufferTooSmall
	if !errors.As(err, &tooSmall) || tooSmall.Need != 16*16*4 || tooSmall.Got != 8 {
		t.Fatalf("expected CosmicErrorBufferTooSmall{Need:1024 Got:8}, got %T (%v)", err, err)
	}

	// InvalidDimensions typed error.
	_, err = fs.RenderRgbaInto("hi", metrics, 0, 16, WrapWord{}, AlignLeft{}, white, DefaultAttrs(), nil)
	var invalidDim CosmicErrorInvalidDimensions
	if !errors.As(err, &invalidDim) || invalidDim.Width != 0 || invalidDim.Height != 16 {
		t.Fatalf("expected CosmicErrorInvalidDimensions{0, 16}, got %T (%v)", err, err)
	}

	_, err = fs.RenderImage("hi", metrics, 0, 16, WrapWord{}, AlignLeft{}, white, DefaultAttrs())
	if !errors.As(err, &invalidDim) {
		t.Fatalf("RenderImage expected CosmicErrorInvalidDimensions, got %T (%v)", err, err)
	}

	// LoadFontFile typed error for missing file.
	err = fs.LoadFontFile("/nonexistent/path/to/font.ttf")
	var fontErr CosmicErrorFont
	if !errors.As(err, &fontErr) {
		t.Fatalf("expected CosmicErrorFont, got %T (%v)", err, err)
	}
}

func TestSystemFontsMeasureLayoutAndRender(t *testing.T) {
	initDefaultForTest(t)

	fs := NewFontSystem()
	defer fs.Close()

	metrics := Metrics{FontSize: 18, LineHeight: 24}
	text := "Hello cosmic-text from zero-cgo Go!"
	attrs := DefaultAttrs()

	sz := fs.Measure(text, metrics, 120, WrapWord{}, attrs)
	if sz.LineCount < 1 || sz.Height < 24 {
		t.Fatalf("Measure = %+v, want >= 1 line and height >= 24", sz)
	}

	glyphs := fs.LayoutGlyphs(text, metrics, 120, WrapWord{}, attrs)

	white := Color{R: 255, G: 255, B: 255, A: 255}
	img, err := fs.RenderImage(text, metrics, 160, 80, WrapWord{}, AlignLeft{}, white, attrs)
	if err != nil {
		t.Fatalf("RenderImage: %v", err)
	}
	if img.Bounds().Dx() != 160 || img.Bounds().Dy() != 80 {
		t.Fatalf("bounds = %v, want 160x80", img.Bounds())
	}

	ob, err := fs.RenderRgba(text, metrics, 160, 80, WrapWord{}, AlignCenter{}, white, attrs)
	if err != nil {
		t.Fatalf("RenderRgba: %v", err)
	}
	defer ob.Close()
	if ob.Len() != 160*80*4 {
		t.Fatalf("OwnedBytes len = %d, want %d", ob.Len(), 160*80*4)
	}

	// RenderRgbaInto alpha-blends onto caller-owned buffer.
	canvas := make([]byte, 160*80*4)
	for i := 0; i < len(canvas); i += 4 {
		canvas[i] = 10
		canvas[i+1] = 20
		canvas[i+2] = 30
		canvas[i+3] = 255
	}
	layout, err := fs.RenderRgbaInto(text, metrics, 160, 80, WrapWord{}, AlignLeft{}, white, attrs, canvas)
	if err != nil {
		t.Fatalf("RenderRgbaInto: %v", err)
	}
	if layout.LineCount < 1 {
		t.Fatalf("RenderRgbaInto layout = %+v", layout)
	}

	if fs.FontFaceCount() > 0 {
		if sz.Width <= 0 {
			t.Fatalf("expected positive width with system fonts, got %+v", sz)
		}
		if len(glyphs) == 0 {
			t.Fatalf("expected non-empty positioned glyphs with system fonts")
		}
		for _, g := range glyphs {
			if g.Start > g.End || g.End > uint(len(text)) {
				t.Fatalf("glyph byte range out of bounds: %+v", g)
			}
		}

		nonZeroAlpha := false
		for i := 3; i < len(img.Pix); i += 4 {
			if img.Pix[i] > 0 {
				nonZeroAlpha = true
				break
			}
		}
		if !nonZeroAlpha {
			t.Fatalf("expected non-zero alpha pixels in rendered image")
		}

		blendedChanged := false
		for i := 0; i < len(canvas); i += 4 {
			if canvas[i] != 10 || canvas[i+1] != 20 || canvas[i+2] != 30 {
				blendedChanged = true
				break
			}
		}
		if !blendedChanged {
			t.Fatalf("expected RenderRgbaInto to blend text onto background canvas")
		}
	}
}
