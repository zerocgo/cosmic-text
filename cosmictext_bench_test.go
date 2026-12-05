package cosmictext

import (
	"strings"
	"testing"
)

var benchParagraph = strings.Repeat("Zero-cgo rich text shaping, bidirectional layout, and glyph rasterization powered by cosmic-text and scarf. ", 4)

func BenchmarkMeasureParagraph(b *testing.B) {
	initTestLib(b)
	fs := NewFontSystem()
	defer fs.Close()

	metrics := Metrics{FontSize: 16, LineHeight: 22}
	attrs := DefaultAttrs()
	b.ResetTimer()
	for b.Loop() {
		_ = fs.Measure(benchParagraph, metrics, 480, WrapWord, attrs)
	}
}

func BenchmarkTextBufferShapeAndMeasure(b *testing.B) {
	initTestLib(b)
	fs := NewFontSystem()
	defer fs.Close()

	metrics := Metrics{FontSize: 16, LineHeight: 22}
	buf := fs.NewBuffer(metrics)
	defer buf.Close()
	w := float32(480)
	buf.SetSize(fs, &w, nil)
	attrs := DefaultAttrs()

	b.ResetTimer()
	for b.Loop() {
		buf.SetText(fs, benchParagraph, attrs)
		buf.Shape(fs)
		_ = buf.Measure()
	}
}

func BenchmarkTextBufferRenderRgbaInto512x256(b *testing.B) {
	initTestLib(b)
	fs := NewFontSystem()
	defer fs.Close()

	metrics := Metrics{FontSize: 16, LineHeight: 22}
	buf := fs.NewBuffer(metrics)
	defer buf.Close()
	w, h := float32(512), float32(256)
	buf.SetSize(fs, &w, &h)
	buf.SetText(fs, benchParagraph, DefaultAttrs())
	buf.Shape(fs)

	dst := make([]byte, 512*256*4)
	white := Color{R: 255, G: 255, B: 255, A: 255}
	b.ResetTimer()
	for b.Loop() {
		if _, err := buf.RenderRgbaInto(fs, 512, 256, white, dst); err != nil {
			b.Fatalf("RenderRgbaInto: %v", err)
		}
	}
}
