import json
import unittest

from jsonschema import ValidationError

from interspace import evaluate, digest
from demo import HERE


def read(name):
    return (HERE / (name + ".json")).read_bytes()


class ContractTests(unittest.TestCase):
    def setUp(self):
        self.raw = read("mount")
        self.e = json.loads(read("brep-evidence"))
        self.m = self.e["measurements"][-1]

    def check(self, trusted=True):
        return evaluate(self.raw, json.dumps(self.e).encode(), read("brep"),
                        trusted=trusted)["verdict"]

    def test_examples(self):
        for name, expected in (("brep", "pass"), ("implicit", "pass"),
                               ("shifted", "fail"), ("intrusion", "fail"),
                               ("uncertain", "indeterminate")):
            with self.subTest(name=name):
                result = evaluate(self.raw, read(name+"-evidence"), read(name), trusted=True)
                self.assertEqual(result["verdict"], expected)

    def test_untrusted(self):
        self.assertEqual(self.check(False), "indeterminate")

    def test_stale(self):
        self.e["contract"]["revision"] = "r0"
        self.assertEqual(self.check(), "indeterminate")

    def test_changed_geometry(self):
        self.e["candidate"]["sha256"] = digest(read("implicit"))
        self.assertEqual(self.check(), "indeterminate")

    def test_new_tolerance(self):
        self.raw = self.raw.replace(b"0.05", b"0.01")
        self.assertEqual(self.check(), "indeterminate")

    def test_missing(self):
        self.e["measurements"].pop()
        self.assertEqual(self.check(), "indeterminate")

    def test_preview_violates(self):
        self.m.update(level="preview", lower="-1", upper="-1")
        self.assertEqual(self.check(), "indeterminate")

    def test_sample_good(self):
        self.m["level"] = "sample"
        self.assertEqual(self.check(), "indeterminate")

    def test_straddles(self):
        self.m["lower"] = "0.249999999999999"
        self.assertEqual(self.check(), "indeterminate")

    def test_equality(self):
        self.m.update(lower="0.25", upper="0.25")
        self.assertEqual(self.check(), "pass")

    def test_invalid_range(self):
        self.m["upper"] = "0"
        self.assertRaises(ValueError, self.check)

    def test_duplicate(self):
        self.e["measurements"].append(self.m)
        self.assertRaises(ValueError, self.check)

    def test_json_duplicate(self):
        self.raw = b'{"id":"fake",' + self.raw[1:]
        self.assertRaises(ValueError, self.check)

    def test_bad_fields(self):
        for value in ("NaN", "1e1", "1\n", "0.2499999999999999", 1):
            self.m["lower"] = value
            self.assertRaises(ValidationError, self.check)

    def test_additional_constraint(self):
        c = json.loads(self.raw)
        c["hidden"] = True
        self.raw = json.dumps(c).encode()
        self.assertRaises(ValidationError, self.check)

    def test_skew(self):
        c = json.loads(self.raw)
        c["frame"]["y"] = ["1","1","0"]
        self.raw = json.dumps(c).encode()
        self.assertRaises(ValueError, self.check)

    def test_violation_dominates_unknown(self):
        self.e["measurements"].pop()
        self.e["measurements"][0].update(lower="1", upper="2")
        self.assertEqual(self.check(), "fail")


class ReplayTests(unittest.TestCase):
    def replay(self, name, modify=lambda m: None, alter=lambda e: None):
        model = json.loads(read(name))
        modify(model)
        raw = json.dumps(model).encode()
        e = json.loads(read(name+"-evidence"))
        e["candidate"]["sha256"] = digest(raw)
        for m in e["measurements"]:
            m["source"] = e["candidate"]
        alter(e)
        return evaluate(read("mount"), json.dumps(e).encode(), raw, replay_plate=True)["verdict"]

    def test_candidates(self):
        for name, expected in [("brep","pass"), ("implicit","pass"), ("uncertain","indeterminate"),
                               ("shifted","fail"), ("intrusion","fail")]:
            self.assertEqual(self.replay(name), expected)

    def test_forged_origin(self):
        for name in ["brep","implicit"]:
            def shift(obj):
                if "maximum" in obj:
                    obj["maximum"][1]["negativeCylinderZ"][0] = "-9"
                else:
                    obj["innerLoopsOnBothPlanes"][0]["cx"] = "-9"
            self.assertEqual(self.replay(name, shift), "indeterminate")

    def test_unsupported(self):
        for key, value in [("join","open"), ("zPlanes",["1","0"]), ("unknown",[]) ]:
            self.assertEqual(self.replay("brep", lambda o: o.update({key:value})), "indeterminate")

    def test_extra_node(self):
        self.assertEqual(self.replay("implicit", lambda o: o["maximum"].append({})), "indeterminate")

    def test_overlap(self):
        def overlap(o):
            o["innerLoopsOnBothPlanes"][0]["cx"] = "-3"
        self.assertEqual(self.replay("brep", overlap), "indeterminate")

    def test_forged_motor(self):
        def forge(e):
            e["measurements"][-1].update(lower="0.59", upper="0.6", level="enclosure")
        for name in ("intrusion","implicit"):
            self.assertEqual(self.replay(name, alter=forge), "indeterminate")

    def test_bad_source(self):
        def alter(e):
            e["measurements"][0]["source"] = e["contract"]
        self.assertEqual(self.replay("brep", alter=alter), "indeterminate")


class CommandTests(unittest.TestCase):
    def test_no_abbreviated_trust(self):
        import subprocess
        import sys
        from pathlib import Path
        command = [sys.executable, Path(__file__).with_name("interspace.py"),
                   HERE / "mount.json", HERE / "brep-evidence.json", HERE / "brep.json"]
        for option, expected in [("--t", 2), ("--truste", 2), ("--trusted", 0)]:
            with self.subTest(option=option):
                run = subprocess.run([*command, option], capture_output=True)
                self.assertEqual(run.returncode, expected, run.stdout)
