"""Cuts and mixes the sounds of the game from real recordings: python make_sounds.py <output folder>

The recordings lie in `recordings/`, their authors are named there. Needs numpy and ffmpeg (libvorbis).
"""

import subprocess
import sys
from pathlib import Path

import numpy as np

RATE = 48000
HERE = Path(__file__).resolve().parent / "recordings"


def ffmpeg(*args, data=None):
    return subprocess.run(["ffmpeg", "-v", "error", "-y", *args], input=data, capture_output=True, check=True).stdout


def take(name, pitch=1.0, start=0.0, long=None, low=70, high=16000):
    """A recording without silence at the ends and without rumble. `pitch` 0.5 = an octave lower and twice as long."""
    file = next(HERE.glob(name + ".*"))
    x = np.frombuffer(ffmpeg("-i", str(file), "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"), np.float32).astype(float)
    x = pass_band(x, low, high)
    loud = np.abs(x) > np.abs(x).max() * 0.02
    x = x[np.argmax(loud): len(x) - np.argmax(loud[::-1])]
    x = x[int(start * RATE):]
    if long:
        x = x[: int(long * RATE)]
    if pitch != 1.0:
        at = np.arange(0, len(x) - 1, pitch)
        x = np.interp(at, np.arange(len(x)), x)
    return soft_ends(x / np.abs(x).max())


def pass_band(x, low, high):
    """Smooth filter in the frequency domain: no phase shift, no clicks at the ends."""
    n = len(x) * 2
    f = np.fft.rfftfreq(n, 1 / RATE)
    gain = 1 / (1 + (low / np.maximum(f, 1e-3)) ** 6) / (1 + (f / high) ** 6)
    return np.fft.irfft(np.fft.rfft(x, n) * gain, n)[: len(x)]


def soft_ends(x, rise=0.002, fall=0.03):
    x = x.copy()
    a, b = int(rise * RATE), min(int(fall * RATE), len(x) // 2)
    x[:a] *= np.linspace(0, 1, a)
    x[-b:] *= 0.5 + 0.5 * np.cos(np.linspace(0, np.pi, b))
    return x


def mix(*parts):
    """Each part: (when it starts in seconds, how loud, the sound)."""
    out = np.zeros(max(int(at * RATE) + len(x) for at, _, x in parts))
    for at, level, x in parts:
        a = int(at * RATE)
        out[a: a + len(x)] += x * level
    return out


def room(x, seconds=0.35, level=0.10):
    """The air of a small room around a sound."""
    rng = np.random.default_rng(7)
    t = np.arange(int(seconds * RATE)) / RATE
    tail = pass_band(rng.standard_normal(len(t)) * np.exp(-t / (seconds / 6)), 300, 5000)
    n = len(x) + len(t)
    wet = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(tail, n), n)
    out = np.concatenate([x, np.zeros(len(t))])
    return soft_ends(out + wet / np.abs(wet).max() * level * np.abs(x).max())


def rain():
    """The loop goes round four times while the same loop, a little higher, goes round five times: nobody hears the seam."""
    x = np.frombuffer(ffmpeg("-i", str(next(HERE.glob("rain_on*"))), "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"), np.float32).astype(float)
    n = len(x) * 4
    at = np.arange(n) * 1.25 % len(x)
    second = np.interp(at, np.arange(len(x) + 1), np.append(x, x[0]))
    out = np.tile(x, 4) + 0.5 * second
    f = np.fft.rfftfreq(n, 1 / RATE)
    out = np.fft.irfft(np.fft.rfft(out) / (1 + (90 / np.maximum(f, 1e-3)) ** 4) / (1 + (f / 7000) ** 4), n)
    return out


def crickets(seam=4.0):
    """A night in the forest, both ears. The end melts into the beginning, so the loop has no seam."""
    x = np.frombuffer(ffmpeg("-i", str(next(HERE.glob("crickets_*"))), "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-"), np.float32).astype(float).reshape(-1, 2)
    n = len(x) * 2
    f = np.fft.rfftfreq(n, 1 / RATE)[:, None]
    # the thin ringing above 5 kHz steps back behind the cricket itself, a quiet night must not hiss
    x = np.fft.irfft(np.fft.rfft(x, n, axis=0) / (1 + (250 / np.maximum(f, 1e-3)) ** 4) / (1 + (f / 4500) ** 4), n, axis=0)[: len(x)]
    # the recording fades in and out a little at its very ends
    x = x[int(0.2 * RATE): -int(0.2 * RATE)]
    k = int(seam * RATE)
    t = np.linspace(0, np.pi / 2, k)[:, None]
    return np.concatenate([x[-k:] * np.cos(t) + x[:k] * np.sin(t), x[k:-k]])


def sounds():
    s = {}
    # a finger in the jelly: small, wet, over at once
    s["press-1"] = take("squish_01", 0.92)
    s["press-2"] = take("squish_02", 0.92)
    s["press-3"] = take("squish_03", 0.92)
    # a cat lies down: the same jelly with a soft round body under it
    for i, (skin, pitch) in enumerate([("squish_03", 0.80), ("squish_06", 0.86), ("squish_01", 0.78)]):
        s[f"land-{i + 1}"] = mix((0, 0.55, take("mud_18", 1.15 - 0.07 * i, high=2500)), (0.012, 0.85, take(skin, pitch)))
    s["lift"] = take("mud_13", 1.12, high=9000)
    s["turn"] = take("slime_06", 1.10, high=9000)
    s["refuse"] = mix((0, 1, take("mud_25", 0.84)), (0.125, 0.8, take("mud_25", 0.70)))
    s["purr"] = take("cat_purractive_loop", 1.0, start=0.6, long=1.7, low=110, high=6000)
    s["purr"] *= np.sin(np.linspace(0, np.pi, len(s["purr"]))) ** 0.6
    s["mew-1"] = take("cat_softmew", 1.28, low=260, high=9000)
    s["mew-2"] = take("cat_mewpurr", 1.35, low=260, high=9000)
    s["splat"] = mix((0, 0.9, take("squishsplat_impact", 0.86)), (0.03, 0.5, take("slime_16", 0.95)))
    s["hop"] = mix((0, 0.8, take("squishpop", 1.1)), (0.01, 0.35, take("mud_06", 1.3)))
    # paper and stickers
    s["click"] = take("kenney_drop_004", 0.72, high=9000)
    s["back"] = take("kenney_drop_002", 0.62, high=9000)
    s["hint"] = room(take("kenney_question_002", 1.0))
    song = [(0.00, 1.0), (0.11, 1.2599), (0.22, 1.4983), (0.36, 2.0)]
    plucks = [(at, 0.8, take("kenney_pluck_002", p * 0.56)) for at, p in song]
    s["win"] = room(mix(*plucks, (0.02, 0.35, take("squish_02", 1.0)), (0.40, 0.45, s["mew-1"])), 0.6, 0.14)
    s["evening"] = rain()
    s["crickets"] = crickets()
    return s


# how loud each one is on the average of its loudest 50 ms, in dB: the ear judges by that, not by the peak
LEVEL = {"evening": -32, "crickets": -42, "purr": -24, "click": -22, "back": -23, "hint": -21, "win": -19, "mew-1": -23, "mew-2": -23}
USUAL = -20


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, x in sounds().items():
        n = int(0.05 * RATE)
        # what never stops is judged by its whole length
        power = np.mean(x * x) if name in ("evening", "crickets") else np.convolve(x * x, np.ones(n) / n, "valid").max()
        x = x * 10 ** (LEVEL.get(name, USUAL) / 20) / np.sqrt(power)
        # nothing is ever cut off: what would be too high is bent softly
        x = np.where(np.abs(x) > 0.6, np.sign(x) * (0.6 + 0.36 * np.tanh((np.abs(x) - 0.6) / 0.36)), x)
        raw = x.astype("<f4").tobytes()
        args = ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-serial_offset", "1"]
        ears = str(x.shape[1] if x.ndim > 1 else 1)
        ffmpeg("-f", "f32le", "-ar", str(RATE), "-ac", ears, "-i", "-", "-c:a", "libvorbis", "-q:a", "6", *args, str(out / f"{name}.ogg"), data=raw)
        print(f"{name:9s} {len(x) / RATE:6.2f} s  peak {np.abs(x).max():.2f}")


if __name__ == "__main__":
    main()
