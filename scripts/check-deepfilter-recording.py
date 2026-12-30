"""Measure the harness output against the synthetic SAPI speech, not a private recording."""
from pathlib import Path
import json
import numpy as np

folder = Path(__file__).resolve().parent.parent / "dist/deepfilter-research"
clean = np.fromfile(folder / "clean.f32", np.float32).astype(np.float64)
noisy = np.fromfile(folder / "noisy.f32", np.float32).astype(np.float64)
output = np.fromfile(folder / "cleaned.f32", np.float32).astype(np.float64)
size = 1 << (2 * len(clean) - 1).bit_length()
cross = np.fft.irfft(np.fft.rfft(output, size) * np.fft.rfft(clean[::-1], size), size)
lag = int(np.argmax(cross[len(clean) - 1:len(clean) - 1 + 4800]))
length = min(len(clean), len(output) - lag)
reference = clean[:length]
result = output[lag:lag + length]


def score(signal):
    gain = np.dot(signal, reference) / np.dot(reference, reference)
    projected = reference * gain
    return float(10 * np.log10((np.dot(projected, projected) + 1e-20) / (np.sum((signal - projected) ** 2) + 1e-20))), float(gain)


before, _ = score(noisy[:length])
after, gain = score(result)
assert np.isfinite(output).all() and np.max(np.abs(output)) <= 1
assert gain > 0.25, f"Speech lost: gain {gain}"
assert after > before, f"No improvement: {before} -> {after}"
report = {"synthetic_speech_seconds": len(clean) / 48000, "alignment_delay_ms": lag / 48,
          "input_si_snr_db": before, "output_si_snr_db": after, "improvement_db": after - before, "speech_gain": gain}
(folder.parent / "qa-deepfilter-quality.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
print(json.dumps(report))
