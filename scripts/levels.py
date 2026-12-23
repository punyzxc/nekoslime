"""Finds sets of cats that fill the 4x4 box and seats them on the table.

python scripts/levels.py list                      all sets with the number of ways to fill the box
python scripts/levels.py make <id> <name> cat cat  prints a level file

The game checks every level again when it starts, see `neko_content`.
"""
import itertools
import json
import math
import random
import sys
from functools import lru_cache
from pathlib import Path

CONTENT = Path(__file__).resolve().parent.parent / "assets" / "content"
CATS = {c["id"]: c for c in json.loads((CONTENT / "cats.json").read_text(encoding="utf8"))["cats"]}
THINGS = json.loads((CONTENT / "table.json").read_text(encoding="utf8"))["things"]
SIDE = 4


def turned(cells, q):
    for _ in range(q):
        cells = [(-y, x) for x, y in cells]
    return cells


@lru_cache(None)
def ways(cat):
    """Every way to lie in the box, as bit masks."""
    out = set()
    for q in range(4):
        cells = turned(CATS[cat]["cells"], q)
        for x, y in itertools.product(range(-3, 7), repeat=2):
            at = [(x + a, y + b) for a, b in cells]
            if all(0 <= a < SIDE and 0 <= b < SIDE for a, b in at):
                out.add(sum(1 << (b * SIDE + a) for a, b in at))
    return tuple(sorted(out))


def solutions(cats):
    @lru_cache(None)
    def go(left, taken):
        if not left:
            return 1
        hole = next(i for i in range(SIDE * SIDE) if not taken >> i & 1)
        return sum(go(left[:i] + left[i + 1 :], taken | m) for i, c in enumerate(left) for m in ways(c) if m >> hole & 1 and not m & taken)

    return go(tuple(sorted(cats)), 0)


def far(thing, p):
    """The same as `Thing::distance` in `neko_content`."""
    yaw, (x, z) = thing.get("yaw", 0), (p[0] - thing["at"][0], p[1] - thing["at"][1])
    s, c = math.sin(yaw), math.cos(yaw)
    x, z = x * c - z * s, x * s + z * c
    return math.hypot(max(abs(x) - thing["size"][0] / 2, 0), max(abs(z) - thing["size"][1] / 2, 0)) - thing.get("round", 0)


def calm(cat):
    """Turns in which a cat fits beside the box, and those of them that leave its ears free."""
    narrow, free = [], []
    for q in range(4):
        head, *body = turned(CATS[cat]["cells"], q)
        xs = [x for x, _ in (head, *body)]
        if max(xs) - min(xs) < 2:
            narrow.append(q)
            if not any(x == head[0] and y < head[1] for x, y in body):
                free.append(q)
    return narrow, free or narrow


def seats(cats, seed):
    """Quiet places on both sides of the box: far from each other, near enough to the hand."""
    rng = random.Random(seed)
    turns = {c: calm(c) for c in cats}

    def cells(s):
        x, z, q, cat = s
        return [(x + a, z + b) for a, b in turned(CATS[cat]["cells"], q)]

    def fits(s):
        # the near corners of the picture are behind the leaves, the middle of the near edge is under the buttons
        return all(2.86 <= abs(x) <= 4.72 - 0.34 * max(z - 0.9, 0) and -1.95 <= z <= 2.80 - 0.5 * max(4.0 - abs(x), 0) and (x > 0) == (s[0] > 0) and all(far(t, (x, z)) > 0.56 for t in THINGS) for x, z in cells(s))

    def cost(all_):
        c = 0.0
        points = [cells(s) for s in all_]
        for a, b in itertools.combinations(points, 2):
            d = min(max(abs(p[0] - q[0]), abs(p[1] - q[1])) for p in a for q in b)
            r = min(math.dist(p, q) for p in a for q in b)
            c += (8 if d < 1.06 else 0) + max(1.06 - d, 0) * 40 + math.exp(-2.2 * r) * 3
        sides = sum(len(p) if p[0][0] > 0 else -len(p) for p in points)
        c += sum(1.6 for _, _, q, cat in all_ if q not in turns[cat][1])  # better not upside down
        return c + 0.12 * abs(sides) + sum(0.05 * abs(abs(p[0][0]) - 3.7) for p in points)

    def seat(cat):
        while True:
            s = (rng.choice((-1, 1)) * rng.uniform(2.86, 4.72), rng.uniform(-1.95, 2.8), rng.choice(turns[cat][0]), cat)
            if fits(s):
                return s

    best = None
    for _ in range(18):
        now = [seat(c) for c in cats]
        price = cost(now)
        for step in range(2600):
            i = rng.randrange(len(now))
            x, z, q, cat = now[i]
            wide = 0.7 * (1 - step / 2600) + 0.04
            new = seat(cat) if rng.random() < 0.15 else (x + rng.gauss(0, wide), z + rng.gauss(0, wide), q, cat)
            if not fits(new):
                continue
            to = now[:i] + [new] + now[i + 1 :]
            p = cost(to)
            if p < price or rng.random() < math.exp((price - p) / (0.3 * (1 - step / 2600) + 1e-3)):
                now, price = to, p
        if best is None or price < best[0]:
            best = (price, now)
    for a, b in itertools.combinations([cells(s) for s in best[1]], 2):
        if min(max(abs(p[0] - q[0]), abs(p[1] - q[1])) for p in a for q in b) < 1.03:
            raise SystemExit(f"no room for {cats}")
    return best[1]


def make(level, name, cats, world="home"):
    lines = [f'    {{ "cat": "{c}", "turn": {q}, "wait": [{x:.2f}, {z:.2f}] }}' for x, z, q, c in seats(cats, level)]
    head = f'{{\n  "schema": 1,\n  "id": "{level}",\n  "version": 1,\n  "name": "{name}",\n  "world": "{world}",\n  "size": [4, 4],\n  "cats": [\n'
    return head + ",\n".join(lines) + "\n  ]\n}\n"


if __name__ == "__main__":
    if sys.argv[1] == "list":
        found = []
        for n in range(3, 9):
            for cats in itertools.combinations(CATS, n):
                if sum(len(CATS[c]["cells"]) for c in cats) == SIDE * SIDE and (k := solutions(cats)):
                    found.append((k, cats))
        for k, cats in sorted(found, key=lambda f: -f[0]):
            print(k, len(cats), *cats)
    else:
        _, _, level, name, *cats = sys.argv
        print(make(level, name, cats), end="")
