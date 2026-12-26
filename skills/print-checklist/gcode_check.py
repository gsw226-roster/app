#!/usr/bin/env python3
"""Check PrusaSlicer G-code for the print mistakes listed in SKILL.md.

FAIL  seams on the front (-Y) half of the outer walls: a visible vertical line
WARN  solid infill that starts suddenly (horizontal line), layers without fan, risky settings
Exit status 1 on FAIL, 2 when the file cannot be judged. Self-check: gcode_check.py --test
"""
import math
import re
import sys

WALLS = ("External perimeter", "Overhang perimeter")
MIN_LOOP = 15.0       # mm; the seam of a smaller loop is not a visible line
FRONT_LIMIT = 0.10    # share of the loops that may have the seam in front
WORD = re.compile(r"([XYEFS])(-?[\d.]+)")


def spans(heights, step):
    """Join neighbouring layers: [1, 1.2, 1.4, 5] -> "1-1.4, 5"."""
    out = []
    for z in sorted(set(heights)):
        if out and z - out[-1][1] <= step * 1.5:
            out[-1][1] = z
        else:
            out.append([z, z])
    return ", ".join("%g" % a if a == b else "%g-%g" % (a, b) for a, b in out)


def read(lines):
    config, layers = {}, []
    x = y = e = fan = 0.0
    relative, kind, loop = False, "", None

    def close():
        nonlocal loop
        if loop and loop["wall"] and layers:
            xy = loop["xy"]
            size = sum(math.dist(a, b) for a, b in zip(xy, xy[1:]))
            if size >= MIN_LOOP and math.dist(xy[0], xy[-1]) < 1.5:
                ys = [p[1] for p in xy]
                layers[-1]["loops"].append(xy[0][1] < (min(ys) + max(ys)) / 2)
        loop = None

    for line in lines:
        if line.startswith(";LAYER_CHANGE"):
            close()
            layers.append({"z": 0.0, "loops": [], "solid": 0.0, "wall": 0.0, "fan": False})
        elif line.startswith(";Z:") and layers:
            layers[-1]["z"] = float(line[3:])
        elif line.startswith(";TYPE:"):
            kind = line[6:].strip()
            if kind not in WALLS:
                close()
        elif line.startswith("; ") and " = " in line:
            key, value = line[2:].split(" = ", 1)
            config[key.strip()] = value.strip()
        elif line.startswith("M83"):
            relative = True
        elif line.startswith("M82"):
            relative = False
        elif line.startswith("M107"):
            fan = 0.0
        elif line.startswith("M106"):
            fan = float(dict(WORD.findall(line)).get("S", 255))
        elif line.startswith("G92"):
            e = float(dict(WORD.findall(line)).get("E", e))
        elif line.startswith(("G1 ", "G0 ")):
            word = dict(WORD.findall(line.split(";")[0]))
            nx, ny = float(word.get("X", x)), float(word.get("Y", y))
            push = float(word["E"]) - (0 if relative else e) if "E" in word else 0.0
            if "E" in word and not relative:
                e = float(word["E"])
            length = math.hypot(nx - x, ny - y)
            if length and push > 0 and layers:
                layer = layers[-1]
                layer["fan"] = layer["fan"] or fan > 0
                if kind in WALLS:
                    if loop is None:
                        loop = {"xy": [(x, y)], "wall": False}
                    loop["wall"] = loop["wall"] or kind == WALLS[0]
                    loop["xy"].append((nx, ny))
                    layer["wall"] += length
                elif "olid infill" in kind or "Bridge" in kind:
                    layer["solid"] += length
            elif length or push < 0:
                close()
            x, y = nx, ny
    close()
    return config, layers


def check(config, layers):
    """Return (fails, warnings, notes) as lists of Korean sentences."""
    fails, warns, notes = [], [], []
    step = float(config.get("layer_height", 0.2))
    loops = [front for layer in layers for front in layer["loops"]]
    front = [layer["z"] for layer in layers if any(layer["loops"])]
    share = sum(loops) / len(loops) if loops else 0
    text = "이음매가 앞쪽(-Y)에 있는 외벽: %d/%d (%.0f%%)" % (sum(loops), len(loops), share * 100)
    if share > FRONT_LIMIT:
        fails.append(text + ", 높이 " + spans(front, step) + "mm. 앞면에 세로줄이 생긴다.")
    else:
        notes.append(text)

    # A jump counts only between plain layers: the first and last few are solid on purpose.
    jumps = []
    bottom = int(float(config.get("bottom_solid_layers", 3))) + 1
    top = int(float(config.get("top_solid_layers", 4))) + 1
    body = layers[bottom:len(layers) - top]
    for before, after in zip(body, body[1:]):
        if after["solid"] - before["solid"] > 0.5 * after["wall"] > 0:
            jumps.append(after["z"])
    if jumps:
        warns.append("속을 꽉 채우는 구간이 갑자기 느는 높이: %smm. 겉면에 가로줄이 생길 수 있다." % spans(jumps, step))
    still = [layer["z"] for layer in layers[2:] if not layer["fan"]]
    if still and config.get("filament_type", "PLA").split(";")[0] == "PLA":
        warns.append("팬이 꺼진 층: %smm. PLA는 처지는 곳이 거칠어질 수 있다." % spans(still, step))
    for key, good in (("seam_position", "rear"), ("wipe", "1")):
        if key in config and config[key].split(",")[0] != good:
            warns.append("%s = %s (기본은 %s)" % (key, config[key], good))
    return fails, warns, notes


def test():
    def tower(seam_y, solid_from=99):
        out = ["M82", "M106 S255"]
        e = 0.0
        for n in range(1, 31):
            corners = [(10, 10), (30, 10), (30, 30), (10, 30)]
            start = corners.index((10, seam_y))
            path = corners[start:] + corners[:start + 1]
            out += [";LAYER_CHANGE", ";Z:%g" % (n * 0.2), ";TYPE:External perimeter", "G1 X%g Y%g F6000" % path[0]]
            for p in path[1:]:
                e += 1
                out.append("G1 X%g Y%g E%g" % (*p, e))
            if n >= solid_from:
                e += 5
                out += [";TYPE:Solid infill", "G1 X12 Y12", "G1 X28 Y28 E%g" % (e - 1), "G1 X12 Y12 E%g" % e]
        return check(*read(out + ["; seam_position = rear", "; wipe = 1", "; layer_height = 0.2"]))

    assert tower(10)[0] and not tower(30)[0]
    assert tower(30)[1] == [], tower(30)[1]
    assert "3mm" in tower(30, solid_from=15)[1][0]
    assert spans([1, 1.2, 1.4, 5], 0.2) == "1-1.4, 5"
    print("ok")


def main(path):
    with open(path, encoding="utf-8", errors="replace") as file:
        config, layers = read(file)
    if not any(layer["loops"] for layer in layers):
        print("판정 못 함: PrusaSlicer 외벽 주석(;TYPE:External perimeter)을 찾지 못했다.")
        return 2
    fails, warns, notes = check(config, layers)
    for label, rows in (("FAIL", fails), ("WARN", warns), ("OK", notes)):
        for row in rows:
            print(label, row)
    return 1 if fails else 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.exit(test() if sys.argv[1] == "--test" else main(sys.argv[1]))
