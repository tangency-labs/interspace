"""Generate two restricted analytic fixtures. The validator never executes this code."""

import json
from pathlib import Path

from interspace import digest


HERE = Path(__file__).parent / "examples"


def save(name, doc):
    raw = (json.dumps(doc, indent=2) + "\n").encode()
    (HERE / (name + ".json")).write_bytes(raw)
    return dict(id=name, revision="r1", sha256=digest(raw))


def frame(x="0"):
    return dict(origin=[x,"0","0"], x=["1","0","0"], y=["0","1","0"])


def box(key, lo, hi):
    return dict(id=key, lo=lo, hi=hi)


def profile(key, x):
    return dict(id=key, kind="circular-opening", frame=frame(x), radius="2",
                tolerance="0.05", continuity="none")


def generate():
    contract = save("mount", dict(
        format="interspace/1", id="mount", revision="r1", unit="mm", frame=frame(),
        profiles=[profile("left", "-10"), profile("right", "10")],
        permitted=[box("envelope", ["-16","-6","-1"], ["16","6","4"])],
        excluded=[dict(volume=box("motor", ["-1","-1","-2"], ["1","1","6"]),
                       clearance="0.25")]))
    for name in ("brep", "implicit", "shifted", "intrusion", "uncertain"):
        shifted = name == "shifted"
        intrusion = name == "intrusion"
        centers = ["-9.9" if shifted else "-10", "10"]
        if not intrusion:
            centers.append("0")
        if name == "brep":
            # Trimmed z planes and full cylindrical side walls share circular edges.
            loops = [dict(cx=x, cy="0", radius="2") for x in centers]
            model = dict(rectangle=["-15","-5","15","5"], zPlanes=["0","3"],
                         innerLoopsOnBothPlanes=loops, join="vertical-ruled-faces")
        else:
            model = dict(maximum=[dict(box=[["-14","-4","0"],["14","4","3"]])] +
                         [dict(negativeCylinderZ=[x,"0","2"]) for x in centers])
        candidate = save(name, model)

        def measure(key, lower, upper, level="enclosure"):
            return dict(id=key, lower=lower, upper=upper, level=level,
                        method="plate-v1", source=candidate)

        offset = "0.1" if shifted else "0"
        if intrusion:
            motor = measure("motor", "-1", "-1", "sample")
        elif name == "uncertain":
            motor = measure("motor", "0.2", "0.6", "sample")
            motor["method"] = "simulated-mesh"
        else:
            motor = measure("motor", "0.58", "0.59")
        save(name+"-evidence", dict(
            format="interspace-evidence/1", contract=contract, candidate=candidate,
            measurements=[measure("left", offset, offset), measure("right", "0", "0"),
                          measure("envelope", "1", "1"), motor]))


if __name__ == "__main__":
    generate()
