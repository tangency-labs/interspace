"""Interspace 1 interchange and decision procedure. No geometry engine required."""

import argparse
import hashlib
import json
from fractions import Fraction
from pathlib import Path

from jsonschema import Draft202012Validator, ValidationError


SCHEMA = json.loads(Path(__file__).with_name("interspace.schema.json").read_bytes())
Draft202012Validator.check_schema(SCHEMA)
VALIDATOR = Draft202012Validator(SCHEMA)


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate JSON member")
    return result


def decode(raw, kind):
    data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    VALIDATOR.validate(data)
    if data["format"] != kind:
        raise ValueError("wrong document kind")
    return data


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def vector(xs):
    return tuple(map(Fraction, xs))


def check_frame(frame):
    x, y = vector(frame["x"]), vector(frame["y"])
    if sum(t*t for t in x) != 1 or sum(t*t for t in y) != 1 or sum(
        a*b for a, b in zip(x, y)
    ) != 0:
        raise ValueError("frame axes must be orthonormal")


def requirements(contract):
    check_frame(contract["frame"])
    limits = {}

    def add(feature, limit):
        key = feature["id"]
        if key in limits or limit < 0:
            raise ValueError("duplicate feature or negative requirement")
        limits[key] = limit

    for profile in contract["profiles"]:
        check_frame(profile["frame"])
        if Fraction(profile["radius"]) <= 0:
            raise ValueError("radius must be positive")
        add(profile, Fraction(profile["tolerance"]))
    for volume in contract["permitted"]:
        add(volume, Fraction(0))
    for exclusion in contract["excluded"]:
        add(exclusion["volume"], Fraction(exclusion["clearance"]))
    for box in contract["permitted"] + [e["volume"] for e in contract["excluded"]]:
        if any(a >= b for a, b in zip(vector(box["lo"]), vector(box["hi"]))):
            raise ValueError("empty volume")
    return limits


def index(measurements, limits):
    result = {}
    for m in measurements:
        key = m["id"]
        if key not in limits or key in result:
            raise ValueError("unexpected or duplicate measurement")
        if Fraction(m["lower"]) > Fraction(m["upper"]):
            raise ValueError("reversed enclosure")
        result[key] = m
    return result


def evaluate(contract_bytes, evidence_bytes, candidate_bytes, *, trusted=False, replay_plate=False, replay_wing=False):
    """trusted means the caller has independently verified the evidence bundle."""
    c = decode(contract_bytes, "interspace/1")
    e = decode(evidence_bytes, "interspace-evidence/1")
    limits = requirements(c)
    measures = index(e["measurements"], limits)
    expected = dict(id=c["id"], revision=c["revision"], sha256=digest(contract_bytes))
    current = e["contract"] == expected and e["candidate"]["sha256"] == digest(candidate_bytes)
    if sum((trusted, replay_plate, replay_wing)) > 1:
        raise ValueError("choose one verification policy")
    verified = set()
    if replay_plate and current:
        from plate import replay
        try:
            verified = replay(c, e, candidate_bytes, unique)
        except (ValueError, RecursionError):
            pass
    if replay_wing and current:
        from wing import replay
        try:
            verified = replay(c, e, candidate_bytes)
        except (ValueError, RecursionError):
            pass
    maxima = {p["id"] for p in c["profiles"]}
    results = []
    for key, limit in limits.items():
        m = measures.get(key)
        verdict = "indeterminate"
        if not current:
            reason = "reference mismatch"
        elif not m:
            reason = "missing measurement"
        elif key in maxima and Fraction(m["lower"]) < 0:
            raise ValueError("negative profile error")
        elif not trusted and key not in verified:
            reason = "unverified evidence"
        elif m["level"] == "preview":
            reason = "preview only"
        else:
            lo, hi = Fraction(m["lower"]), Fraction(m["upper"])
            maximum = key in maxima
            if (lo > limit if maximum else hi < limit):
                verdict, reason = "fail", "violation witnessed"
            elif m["level"] == "sample":
                reason = "incomplete coverage"
            elif (hi <= limit if maximum else lo >= limit):
                verdict, reason = "pass", "enclosure satisfies limit"
            else:
                reason = "limit inside enclosure"
        results.append(dict(id=key, verdict=verdict, reason=reason, measurement=m))
    states = {r["verdict"] for r in results}
    verdict = next(k for k in ("fail", "indeterminate", "pass") if k in states)
    return dict(verdict=verdict, contract=e["contract"], candidate=e["candidate"],
                evidence=digest(evidence_bytes), checks=results)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(allow_abbrev=False)
    for kind in ("contract", "evidence", "candidate"):
        parser.add_argument(kind, type=Path)
    parser.add_argument("--trusted", action="store_true", help="Evidence independently verified")
    parser.add_argument("--replay-plate", action="store_true", help="Verify analytic fixture evidence")
    parser.add_argument("--replay-wing", action="store_true", help="Verify wing fixture evidence")
    args = parser.parse_args()
    try:
        report = evaluate(args.contract.read_bytes(), args.evidence.read_bytes(),
                          args.candidate.read_bytes(), trusted=args.trusted, replay_plate=args.replay_plate,
                          replay_wing=args.replay_wing)
    except (ValueError, ValidationError, OSError, RecursionError) as exc:
        print(json.dumps(dict(verdict="indeterminate", reason=str(exc).splitlines()[0])))
        raise SystemExit(2)
    print(json.dumps(report, indent=2))
    raise SystemExit({"pass": 0, "fail": 1, "indeterminate": 2}[report["verdict"]])
