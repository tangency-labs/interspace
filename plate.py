"""Exact, closed-world plate-v1 verifier. No evaluation of supplied expressions."""

import json
import re
from fractions import Fraction as F


def require(ok):
    if not ok:
        raise ValueError("unsupported plate geometry or contract")


def numbers(items, count):
    require(type(items) is list and len(items) == count)
    for text in items:
        require(type(text) is str and re.fullmatch(
            r"-?(0|[1-9][0-9]{0,14})(\.[0-9]{1,15})?", text))
    return tuple(map(F, items))


def fields(obj, *names):
    require(type(obj) is dict and set(obj) == set(names))


def extract(raw, unique):
    obj = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    require(type(obj) is dict)
    holes = []
    if "maximum" in obj:
        fields(obj, "maximum")
        nodes = obj["maximum"]
        require(type(nodes) is list and len(nodes) in (3, 4))
        fields(nodes[0], "box")
        box = nodes[0]["box"]
        require(type(box) is list and len(box) == 2)
        xmin, ymin, zmin = numbers(box[0], 3)
        xmax, ymax, zmax = numbers(box[1], 3)
        for node in nodes[1:]:
            fields(node, "negativeCylinderZ")
            holes.append(numbers(node["negativeCylinderZ"], 3))
    else:
        fields(obj, "rectangle", "zPlanes", "innerLoopsOnBothPlanes", "join")
        require(obj["join"] == "vertical-ruled-faces")
        xmin, ymin, xmax, ymax = numbers(obj["rectangle"], 4)
        zmin, zmax = numbers(obj["zPlanes"], 2)
        loops = obj["innerLoopsOnBothPlanes"]
        require(type(loops) is list and len(loops) in (2, 3))
        for loop in loops:
            fields(loop, "cx", "cy", "radius")
            holes.append(numbers([loop["cx"], loop["cy"], loop["radius"]], 3))

    require(-16 <= xmin and xmax <= 16 and -6 <= ymin < -1 and 1 < ymax <= 6)
    require(zmin == 0 and 1 <= zmax <= 4)
    holes.sort()
    last = xmin
    for x, y, radius in holes:
        require(y == 0 and radius > 0 and ymin < -radius and ymax > radius)
        require(last < x - radius and x + radius < xmax)
        last = x + radius
    require(holes[0][0] + holes[0][2] < -1 and holes[-1][0] - holes[-1][2] > 1)
    motor = None
    if len(holes) == 3:
        x, _, motor = holes[1]
        require(x == 0 and motor**2 > 2)
    return holes, min(xmin+16, 16-xmax, ymin+6, 6-ymax, 1, 4-zmax), motor


def replay(c, e, candidate, unique):
    def frame(x):
        return dict(origin=[str(x),"0","0"], x=["1","0","0"], y=["0","1","0"])

    require(c["unit"] == "mm" and c["frame"] == frame(0))
    require(c["permitted"] == [dict(id="envelope", lo=["-16","-6","-1"], hi=["16","6","4"])])
    require(len(c["excluded"]) == 1 and c["excluded"][0]["volume"] ==
            dict(id="motor", lo=["-1","-1","-2"], hi=["1","1","6"]))
    require(len(c["profiles"]) == 2)
    holes, margin, motor = extract(candidate, unique)
    values = {"envelope": margin}
    for p, key, target, hole in zip(c["profiles"], ("left", "right"),
                                     (-10, 10), (holes[0], holes[-1])):
        require(p["id"] == key and p["frame"] == frame(target) and
                p["kind"] == "circular-opening" and p["continuity"] == "none")
        values[key] = abs(hole[0] - target) + abs(hole[2] - F(p["radius"]))

    verified = set()
    for m in e["measurements"]:
        if m["source"] != e["candidate"] or m["method"] != "plate-v1":
            continue
        key = m["id"]
        lo, hi = F(m["lower"]), F(m["upper"])
        if key in values:
            ok = lo <= values[key] <= hi
        elif motor is None:
            # Only claim the witness (0,0,1), never full coverage here.
            ok = m["level"] == "sample" and lo <= -1 <= hi
        else:
            # Compare lo <= radius - sqrt(2) <= hi without rounding.
            ok = motor >= lo and (motor-lo)**2 >= 2 and (
                hi >= motor or (motor-hi)**2 <= 2)
        if ok:
            verified.add(key)
    return verified
