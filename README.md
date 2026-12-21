![interspace — Open geometry contracts](assets/og-image.jpg)

Interspace is a working draft for exchanging geometry requirements between
independent designers, agents and CAD systems. Two parts can satisfy the same
contract even when one is a boundary representation and the other is an
implicit field.

**[Specification](SPEC.md) · [JSON Schema](interspace.schema.json) · [Worked examples](FIXTURES.md)**

A contract defines frames, units, mating profiles, tolerances, permitted
volumes and keepouts. An evidence document binds measurements to immutable
contract and candidate revisions. The candidate can use any file format.
The Rust reference implementation checks the documents and decides which
claims the evidence supports. It has no CAD kernel dependency.

| Result | Meaning |
| --- | --- |
| `pass` | Verified enclosures cover every requirement and satisfy its limit. |
| `fail` | At least one verified measurement establishes a violation. |
| `indeterminate` | No violation is established and some requirement lacks sufficient verified evidence. |

## Try the Rust implementation

Use stable Rust with edition 2024 support. Run from this checkout.

```sh
cargo test --locked
cargo run --locked -- examples/mount.json examples/implicit-evidence.json examples/implicit.json
```

The second command intentionally exits with code 2. Its measurements have
matching digests but have not been independently verified. The CLI emits
a JSON report. Codes 0, 1 and 2 indicate pass, fail and indeterminate.
Treat malformed data and program errors as indeterminate.

For an independent geometric check, run the Rust plate verifier. It checks
the two bundled representations against one mount contract. See the
[fixture derivation](FIXTURES.md) for the exact geometry and limits.

```sh
cargo run --locked --example replay_plate -- examples/mount.json examples/brep-evidence.json examples/brep.json
cargo run --locked --example replay_plate -- examples/mount.json examples/implicit-evidence.json examples/implicit.json
```

Both pass. The example deliberately restricts replay to the bundled plate templates.

**Use `--trusted` only to simulate
a completed independent verification.** Anyone can generate a digest.
Applications must authenticate references, confirm current revisions and
check each evidence method, source, orientation, uncertainty and coverage.
Use the Rust library's `evaluate_with` to supply a verification policy.
A favorable sample cannot prove compliance over an entire surface.
A preview cannot establish a verdict.

## Cross-language checks

The Python implementation and its analytic replay examples provide an
independent comparison for the Rust reader. Python is optional at runtime.

```sh
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
.venv/bin/python -m unittest -v
INTERSPACE_PYTHON=.venv/bin/python cargo test --locked --test conformance
```

The [wing fixtures](examples/wing) show how an implicit wing and an extruded
polygon can satisfy common tip and keepout constraints. The example readers
support specific templates. The exchange format does not require either.

Interspace is a draft with no standards-body endorsement. A result concerns
only the specified geometry and evidence assumptions. It does not establish
strength, manufacturing feasibility or safety.
