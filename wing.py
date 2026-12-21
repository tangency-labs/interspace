"""Independent analytic replay of two clipped-wing geometry encodings."""

import json
import struct
from fractions import Fraction as F
from pathlib import Path

from interspace import unique, digest


def require(test):
    if not test:
        raise ValueError("unsupported clipped wing")


def lens(raw):
    # Recognise exactly the algebraic template of the SCXF v2 wing example.
    # Binary64 constants become exact rational coefficients.
    require(len(raw) == 315)
    buf = bytearray(struct.pack("<4sBII", b"SCXF", 2, 38, 37))
    ops = [(8,), (9,), (10,), 80., (17,1), (13,4,3), (15,4,3), 1., (3,6,7),
           100., None, (14,10,8), (12,9,11), None, (14,13,8), (13,0,14),
           .5, (14,12,16), (13,15,17), 0., (14,19,8), (20,20), (19,20),
           (14,18,21), (14,2,22), (12,23,24), (14,18,22), (14,2,21),
           (13,27,26), (15,25,17), (14,29,29), (13,7,30), None,
           (14,32,17), (14,33,31), (17,28), (13,35,34), (4,36,5)]
    params = []
    for op in ops:
        if op is None:
            op = struct.unpack_from("<d", raw, len(buf)+1)[0]
            require(-100 <= op <= 100)
            params.append(F(op))
        if isinstance(op, tuple):
            buf.extend(struct.pack("<B"+"I"*(len(op)-1), *op))
        else:
            buf.extend(struct.pack("<Bd", 11, op))
    require(buf == raw)
    taper, sweep, ratio = params
    half = (100+taper)/2
    require(0 < ratio <= F(12,100) and 1 <= half <= 50)
    return sweep, half, ratio


def prism(raw):
    # Closed XY polygon, linearly extruded from -1 mm to +1 mm.
    data = json.loads(raw.decode("utf8"), object_pairs_hook=unique)
    require(type(data) is dict and set(data) == {"polygon", "z"})
    xy = data["polygon"]
    require(data["z"] == ["-1","1"] and type(xy) is list and len(xy) == 6)
    for point in xy:
        require(type(point) is list and len(point) == 2)
        for coord in point:
            require(type(coord) is str and len(coord) <= 4 and coord.isascii()
                    and coord.lstrip("-").isdigit())
    a, b, c, d, e, f = [[int(s) for s in p] for p in xy]
    require(a == [0,0] and d == [100,0] and b[1] == c[1] == -80
            and e == [c[0],80] and f == [b[0],80] and b[0] < c[0])
    return b[0], F(c[0]-b[0],2), None


def contract():
    def frame(y, sign):
        return dict(origin=["75",str(y),"0"], x=["1","0","0"], y=["0","0",str(sign)])

    return dict(format="interspace/1", id="wing", revision="r1", unit="mm",
                frame=dict(origin=["0"]*3,x=["1","0","0"],y=["0","1","0"]),
                profiles=[dict(id=k, kind="circular-contact", frame=frame(y,s),
                               radius="0.75", tolerance="0", continuity="none")
                          for k,y,s in [("port",-80,1),("starboard",80,-1)]],
                permitted=[dict(id="envelope",lo=["-1","-81","-7"],hi=["101","81","7"])],
                excluded=[dict(volume=dict(id="keepout",lo=["39","63","-1"],hi=["41","65","1"]),
                               clearance="5")])


def bounds(raw):
    sweep, half, ratio = lens(raw) if raw.startswith(b"SCXF") else prism(raw)
    require(0 <= sweep and sweep+2*half <= 100)
    r = F(3,4)
    extent = abs(sweep + half - 75) + r
    require(extent < half)
    if ratio is not None:
        require(ratio * half * (1-(extent/half)**2) >= r)
    # Separating plane 80*x - sweep*y = 0 and a point at y=63 on the leading edge.
    gap = 63*sweep - 80*41
    require(gap > 0 and gap**2 >= 49*(80**2+sweep**2) and gap <= 11*80)
    return dict(port=(0,0), starboard=(0,0), envelope=(1,1), keepout=(7,11))


def replay(c, e, candidate):
    template = contract()
    template["excluded"][0]["clearance"] = c["excluded"][0]["clearance"] if c["excluded"] else "5"
    require(c == template)
    ranges = bounds(candidate)
    verified = set()
    for m in e["measurements"]:
        if m["method"] != "wing-v1" or m["source"] != e["candidate"]:
            continue
        lo, hi = ranges[m["id"]]
        if F(m["lower"]) <= lo and F(m["upper"]) >= hi:
            verified.add(m["id"])
    return verified


def generate():
    base = Path(__file__).parent / "examples" / "wing"

    def save(name, data):
        raw = (json.dumps(data,indent=2)+"\n").encode()
        (base/name).write_bytes(raw)
        return raw

    save("prism.json", dict(polygon=[["0","0"],["65","-80"],["85","-80"],
                                     ["100","0"],["85","80"],["65","80"]], z=["-1","1"]))
    ref = dict(id="wing",revision="r1",sha256=digest(save("contract.json",contract())))
    for filename in ["wing.scxf","prism.json"]:
        raw = (base/filename).read_bytes()
        key = filename.split(".")[0]
        source = dict(id=key,revision="r1",sha256=digest(raw))
        measurements = [dict(id=k, lower=str(lo),upper=str(hi),level="enclosure",
                             method="wing-v1", source=source)
                        for k,(lo,hi) in bounds(raw).items()]
        save(key+"-evidence.json",dict(format="interspace-evidence/1",contract=ref,
                                        candidate=source,measurements=measurements))


if __name__ == "__main__":
    generate()
