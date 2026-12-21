import json
import struct
import unittest
from pathlib import Path

from interspace import digest, evaluate


BASE = Path(__file__).parent / "examples" / "wing"


class WingTests(unittest.TestCase):
    def setUp(self):
        self.contract = (BASE / "contract.json").read_bytes()
        self.raw = (BASE / "wing.scxf").read_bytes()
        self.e = json.loads((BASE / "wing-evidence.json").read_bytes())

    def check(self, rebind=False):
        if rebind:
            self.e["candidate"]["sha256"] = digest(self.raw)
            for m in self.e["measurements"]:
                m["source"] = self.e["candidate"]
            self.e["contract"]["sha256"] = digest(self.contract)
        return evaluate(self.contract, json.dumps(self.e).encode(), self.raw,
                        replay_wing=True)["verdict"]

    def test_lens(self):
        self.assertEqual(self.check(), "pass")

    def test_prism(self):
        self.e = json.loads((BASE / "prism-evidence.json").read_bytes())
        self.raw = (BASE / "prism.json").read_bytes()
        self.assertEqual(self.check(), "pass")
        self.raw = self.raw.replace(b'"65"',b'"50"')
        self.assertEqual(self.check(True), "indeterminate")

    def test_unknown_graph(self):
        initial = self.raw
        for variant in [initial[:-1], initial+b"!", initial[:-1]+b"!",
                        initial.replace(struct.pack("<d",.12),struct.pack("<d",.01)),
                        initial.replace(struct.pack("<d",65),struct.pack("<d",float("nan")))]:
            self.raw = variant
            self.assertEqual(self.check(True), "indeterminate")

    def test_stale(self):
        self.e["contract"]["revision"] = "r2"
        self.assertEqual(self.check(), "indeterminate")

    def test_sample(self):
        self.e["measurements"][-1]["level"] = "sample"
        self.assertEqual(self.check(), "indeterminate")

    def test_forged(self):
        self.e["measurements"][-1]["lower"] = "10"
        self.assertEqual(self.check(), "indeterminate")

    def test_clearance(self):
        for clearance, verdict in [(8,"indeterminate"),(12,"fail")]:
            self.contract = (BASE/"contract.json").read_bytes().replace(
                b'"5"',json.dumps(str(clearance)).encode())
            self.assertEqual(self.check(True), verdict)
