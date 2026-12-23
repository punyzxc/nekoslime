"""Makes every sound of the game from formulas: python make_sounds.py <output folder>

Needs numpy and ffmpeg (libvorbis). The same script always gives the same sounds.
"""

import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 48000
rng = np.random.default_rng(20261223)


def clock(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def low_pass(x, hz, order=2):
    """Smooth filter in the frequency domain: no phase shift, no clicks at the ends."""
    n = len(x) * 2
    f = np.fft.rfftfreq(n, 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x, n) / (1 + (f / hz) ** (2 * order)), n)[: len(x)]


def band(x, low, high):
    return low_pass(x, high) - low_pass(x, low)


def noise(seconds):
    return rng.standard_normal(int(seconds * RATE))


def shape(t, attack, decay):
    return (1 - np.exp(-t / attack)) * np.exp(-t / decay)


def high_pass(x, hz):
    return x - low_pass(x, hz)


def ring(source, centre, width):
    """A resonance whose pitch moves with time, like a mouth changing its shape."""
    out = np.zeros(len(source))
    r = np.exp(-np.pi * width / RATE)
    turn = 2 * r * np.cos(2 * np.pi * centre / RATE)
    one = two = 0.0
    for i in range(len(source)):
        one, two = source[i] + turn[i] * one - r * r * two, one
        out[i] = one
    return out / np.abs(out).max()


def bubble(hz, decay):
    """One tiny bubble that opens in something thick: it is over before it becomes a note."""
    t = clock(decay * 7)
    pitch = hz * (1 + 0.35 * np.minimum(t / (decay * 3), 1))
    return np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * shape(t, 0.0012, decay)


def wet(seconds, path, bubbles, smack=0.05, pull=0.0, thick=1.0):
    """Slime that is pressed or let go.

    `path`: how the hollow between the slime and the surface changes, in Hz, from start to end. `bubbles`: how many
    open on the way. `smack`: how long it is pressed. `pull`: how much it sticks and lets go in little steps.
    """
    t = clock(seconds)
    centre = np.interp(t / smack / 2.2, np.linspace(0, 1, len(path)), path)
    # thick slime does not hiss evenly: it lets go in grains
    grains = noise(seconds) * (rng.random(len(t)) < 0.05) * 4 + 0.35 * noise(seconds)
    if pull:
        step = 34 + 26 * np.minimum(t / smack, 1) + 6 * low_pass(noise(seconds), 30) * 20
        teeth = np.maximum(np.sin(2 * np.pi * np.cumsum(step) / RATE), 0) ** 3
        grains *= 1 - pull + pull * teeth
    push = np.sin(0.5 * np.pi * np.minimum(t / 0.012, 1)) ** 2 * np.exp(-((t / smack) ** 1.5))
    body = ring(low_pass(grains, 2600) * push, centre, 190 / thick)
    lips = ring(low_pass(grains, 4200) * push, centre * 2.35, 420)
    out = body + 0.34 * lips
    for _ in range(bubbles):
        at = rng.gamma(1.6, smack * 0.55)
        if at > seconds - 0.05:
            continue
        one = bubble(rng.uniform(520, 1500), rng.uniform(0.0035, 0.009))
        i = int(at * RATE)
        one = one[: len(out) - i]
        out[i : i + len(one)] += one * rng.uniform(0.10, 0.34) * np.exp(-at / (smack * 2.5))
    return out / np.abs(out).max()


def wobble(seconds, hz, beat, decay, depth=0.16):
    """The body keeps trembling after a touch. Dull and breathy, so it is felt more than heard as a note."""
    t = clock(seconds)
    swing = np.sin(2 * np.pi * beat * t) * np.exp(-t / decay)
    phase = 2 * np.pi * np.cumsum(hz * (1 + depth * swing)) / RATE
    tone = np.sin(phase) + 0.30 * np.sin(2 * phase + 0.6) + 0.12 * np.sin(3 * phase)
    air = ring(noise(seconds), hz * 1.9 * (1 + depth * swing), 160)
    beats = 0.62 + 0.38 * np.cos(2 * np.pi * beat * t)
    rise = np.sin(0.5 * np.pi * np.minimum(t / 0.022, 1)) ** 2
    return (0.55 * tone + 0.60 * air) * beats * rise * np.exp(-t / decay)


def mix(seconds, *parts):
    out = np.zeros(int(seconds * RATE))
    for at, level, sound in parts:
        i = int(at * RATE)
        n = min(len(sound), len(out) - i)
        out[i : i + n] += level * sound[:n]
    return out


def bell(hz, seconds, decay):
    """Something between a kalimba and a music box, soft at the start."""
    t = clock(seconds)
    partials = [(1, 1, 1), (2.0, 0.28, 0.55), (3.01, 0.12, 0.3), (5.4, 0.05, 0.12)]
    return sum(
        a * np.sin(2 * np.pi * hz * k * t) * shape(t, 0.005, decay * d) for k, a, d in partials
    )


def room(x, seconds=0.5, level=0.16):
    """A small warm room around the sound."""
    tail = low_pass(noise(seconds), 2200) * np.exp(-clock(seconds) / (seconds / 5))
    tail /= np.sqrt((tail**2).sum())
    n = len(x) + len(tail)
    wet = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(tail, n), n)
    out = np.zeros(n)
    out[: len(x)] = x
    return out + level * wet


def purr():
    """A cat breathing with pleasure somewhere near, more air than rumble."""
    t = clock(0.85)
    beat = 27 + 1.5 * np.sin(2 * np.pi * 1.3 * t)
    pulse = np.maximum(np.sin(2 * np.pi * np.cumsum(beat) / RATE), 0) ** 2
    body = band(noise(0.85), 260, 900)
    body /= np.abs(body).max()
    return body * (0.25 + pulse) * np.sin(np.pi * t / t[-1]) ** 1.4


def win():
    notes = [(0.00, 523.25), (0.13, 659.26), (0.26, 783.99), (0.42, 1046.5), (0.62, 1318.5)]
    chime = [(at, 0.5, bell(hz, 2.6, 0.75)) for at, hz in notes]
    t = clock(3.0)
    pad = sum(np.sin(2 * np.pi * hz * t + p) for hz, p in [(261.6, 0), (329.6, 1), (392.0, 2)])
    pad *= (1 - np.exp(-t / 0.35)) * np.exp(-t / 0.9)
    return mix(3.4, *chime, (0.1, 0.11, pad))


def evening(seconds=56, seam=6):
    """Air behind the window, far crickets, a clock in the next room. Loops without a seam."""
    total = seconds + seam
    t = clock(total)
    out = []
    for side in range(2):
        air = band(noise(total), 220, 900)
        air /= np.sqrt((air**2).mean())
        swell = 0.75 + 0.25 * np.sin(2 * np.pi * t / 14 + side) * np.sin(2 * np.pi * t / 9.3)
        out.append(0.026 * air * swell)
    for k in range(5):
        hz, pan, level = rng.uniform(3700, 4500), rng.uniform(0.15, 0.85), rng.uniform(0.3, 1)
        song = np.zeros_like(t)
        at = rng.uniform(0, 3)
        while at < total - 1:
            for j in range(rng.integers(2, 5)):
                c = clock(0.045)
                chirp = np.sin(2 * np.pi * hz * c) * np.sin(np.pi * c / 0.045) ** 2
                i = int((at + j * 0.062) * RATE)
                song[i : i + len(c)] += chirp[: len(song) - i]
            at += rng.uniform(0.9, 2.6)
        song = low_pass(song, 5200) * 0.011 * level
        out[0] += song * (1 - pan)
        out[1] += song * pan
    tick = band(noise(0.05), 500, 1500) * shape(clock(0.05), 0.001, 0.007)
    tick /= np.abs(tick).max()
    ticks = np.zeros_like(t)
    for s in range(int(total)):
        i = int((s + 0.4) * RATE)
        ticks[i : i + len(tick)] += tick * (0.02 if s % 2 else 0.014)
    ticks = low_pass(ticks, 1600)
    both = np.stack([out[0] + ticks * 0.7, out[1] + ticks], axis=1)
    # the last seconds flow into the first ones
    n, k = seconds * RATE, seam * RATE
    u = np.linspace(0, np.pi / 2, k)[:, None]
    both[:k] = both[:k] * np.sin(u) + both[n : n + k] * np.cos(u)
    return both[:n]


def finish(x, peak):
    """Takes away everything heavy, fades the ends to silence and sets the loudness."""
    x = high_pass(x, 210)
    n = int(0.012 * RATE)
    x[-n:] *= np.linspace(1, 0, n)
    x[:48] *= np.linspace(0, 1, 48)
    return x / np.abs(x).max() * peak


def sounds():
    # a poke: a short soft squish and a little tremble
    for i, hz in enumerate((345, 380, 320), 1):
        squish = wet(0.22, [560, 900, 760], 5, smack=0.045)
        yield f"press-{i}", finish(room(mix(0.32, (0, 1, squish), (0.018, 0.55, wobble(0.28, hz, 12, 0.075))), 0.2, 0.07), 0.30)
    # lying down: the body spreads, air leaves from under it, then it trembles
    for i, hz in enumerate((292, 268, 314), 1):
        spread = wet(0.34, [980, 640, 520, 700], 11, smack=0.075)
        yield f"land-{i}", finish(room(mix(0.55, (0, 1, spread), (0.035, 0.62, wobble(0.48, hz, 9.5, 0.13))), 0.26, 0.08), 0.34)
    # taking it from the table: it stretches, sticks and lets go
    stretch = mix(0.42, (0, 0.8, wet(0.30, [480, 620, 1050, 1500], 8, smack=0.105, pull=0.75)), (0.17, 0.5, wet(0.16, [900, 1500], 3, smack=0.028)))
    yield "lift", finish(room(stretch, 0.22, 0.07), 0.27)
    turn = mix(0.36, (0, 0.8, wet(0.2, [620, 980], 4, smack=0.04, pull=0.4)), (0.085, 1, wet(0.22, [980, 700, 820], 4, smack=0.045)), (0.10, 0.35, wobble(0.24, 372, 12, 0.06)))
    yield "turn", finish(room(turn, 0.22, 0.07), 0.26)
    # "no room here", said kindly
    refuse = mix(0.5, (0, 0.9, wet(0.2, [700, 520], 4, smack=0.045)), (0.13, 1, wet(0.26, [600, 430], 5, smack=0.055)), (0.13, 0.5, wobble(0.34, 262, 8, 0.10)))
    yield "refuse", finish(room(refuse, 0.24, 0.08), 0.28)
    hint = mix(1.5, (0, 0.7, bell(783.99, 1.3, 0.35)), (0.12, 0.8, bell(1174.7, 1.3, 0.42)))
    yield "hint", finish(room(hint, 0.8, 0.2), 0.30)
    yield "purr", finish(purr(), 0.20)
    yield "win", finish(room(win(), 1.0, 0.22), 0.42)
    t = clock(0.09)
    wood = (np.sin(2 * np.pi * 880 * t) + 0.35 * np.sin(2 * np.pi * 1480 * t)) * shape(t, 0.0025, 0.010)
    yield "click", finish(room(wood, 0.12, 0.08), 0.20)
    yield "evening", evening()


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        for name, x in sounds():
            channels = 1 if x.ndim == 1 else x.shape[1]
            raw = Path(temp) / f"{name}.wav"
            with wave.open(str(raw), "wb") as w:
                w.setnchannels(channels)
                w.setsampwidth(2)
                w.setframerate(RATE)
                w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())
            out = folder / f"{name}.ogg"
            command = ["ffmpeg", "-v", "error", "-y", "-i", raw, "-c:a", "libvorbis", "-q:a", "5"]
            subprocess.run([*command, "-bitexact", "-map_metadata", "-1", out], check=True)
            rms = 20 * np.log10(np.sqrt((x**2).mean()))
            power = np.abs(np.fft.rfft(x if x.ndim == 1 else x[:, 0])) ** 2
            low = power[: int(300 * len(x) / RATE)].sum() / power.sum()
            print(f"{name:10} {len(x) / RATE:6.2f} s  peak {np.abs(x).max():.2f}  rms {rms:6.1f} dB  below 300 Hz {low:4.0%}  {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
