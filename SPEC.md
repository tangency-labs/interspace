# Interspace 1 exchange rules

Working draft. Use these requirements together with the [JSON Schema](interspace.schema.json). The text defines geometry and decision semantics that schema validation alone cannot enforce.

1. Conform to the accompanying Draft 2020-12 JSON Schema and the rules below. Encode UTF-8
   without BOM. Reject duplicate keys, unknown fields, unsupported versions, and invalid
   values. All decimal strings are exact rationals, including thresholds. Implementations
   with floating arithmetic must round enclosures outward. Coordinates, radii, errors and
   clearance use the contract's single length unit. Axes are dimensionless.
2. Scope each identifier to its publisher and artifact namespace. References combine id,
   opaque revision and lowercase SHA-256 of the **original bytes**. Preserve these bytes during
   transfer. A new artifact requires a new revision and fresh evidence. The caller supplies
   the intended current contract and candidate bytes, authenticates revisions and resolves
   measurement sources independently. The evidence file identifies these artifacts.
   Mismatches invalidate the whole report, including apparent violations.
3. A frame maps local coordinates to its parent by origin + x*u + y*v + (x cross y)*w.
   Axes x and y must be exactly orthonormal. The contract frame is relative to the assembly.
   Profile frames are relative to the contract. All boxes are in contract coordinates.
   Geometry providers must account for placement and unit conversion. Approximate rotations
   require a new encoding or a conservative provider-side placement error budget.
4. Each feature id occurs exactly once across profiles and boxes. Candidate material is a
   nonempty compact regular closed solid or union thereof. For each permitted box require
   all material inside the box, so multiple permitted boxes combine by intersection.
   Each closed box has strictly increasing endpoints on every axis. The measured minimum
   is over **all material** of signed Euclidean distance to the box boundary, positive inside
   a permitted box and positive outside an excluded box. Require minimum >= 0 for permitted
   boxes or >= the exclusion's nonnegative clearance. Equality permits contact.
5. Each circular profile has a strictly positive radius. A contact requests a closed planar
   disk of material boundary with outward normal +z. An opening requests a circular rim
   with empty interior on its plane and material immediately outside the rim, extending into
   +z. A provider must identify the corresponding oriented patch or rim and establish the
   requested topology. Measure symmetric Euclidean Hausdorff error against the nominal
   disk or circle. Require maximum error <= nonnegative tolerance. Optional G0 requires
   positional continuity across the designated boundary join, G1 additionally requires
   matching oriented tangent planes. These are exact preconditions for admissible profile
   evidence. Omit the measurement when topology, orientation or continuity cannot be
   established. Version 1 has no dedicated negative witness for those preconditions.
   An opening alone supplies no minimum bore depth. Add excluded volumes as needed.
6. Measurements may occur at most once per known feature. Lower <= upper. Profile error
   intervals must be nonnegative. Each method identifies a documented procedure resolved
   by the verifier. Source identifies an immutable evidence artifact (possibly the analytic
   candidate itself). Include model, discretization, conversion and arithmetic uncertainty.
   An enclosure covers the true metric over its entire domain. A sample covers a local
   witness, e.g. the distance at one material point or a directed profile error.
   A trusted sample can establish a violation only when its entire interval violates the
   limit. A preview supplies no decision. Missing or unverifiable coverage is indeterminate.
7. A trusted enclosure entirely satisfying the inclusive inequality passes. One entirely
   violating it fails. A straddling interval is indeterminate. Aggregate any definite
   failure first, then any indeterminate, otherwise pass. Retain the exact evidence,
   report and referenced bytes for audit. A pass means only the specified geometry is
   compatible under the evidence assumptions. Engineering fit under load, fatigue,
   assembly sequence, electrical behavior, manufacturing and safety require separate checks.
