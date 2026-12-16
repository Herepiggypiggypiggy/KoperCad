# Crane sim realism: roadmap

Scope: make the crane in Hoist in 3D (and later the live view) look and move like a real crane. Plan and lanes in `PLAN.md`.

Done: a customer STEP file (private) inspected; S1 generated parts merged (#1933). The STEP reader is fine; lane R2 dropped.

Next in order: S2 look (floor line merged #1940; paint and materials next), S3 state lamps merged (#1952), S3b slack rope heap merged (#1962), S3 limit cams and skew warning, R3 user model slot (part 1 step-parts merged; part 2 picker and swap in the pull request of the crane-model-picker thread; part 3 role motion next), S4 crane kinds.

Open questions: whether the owner wants the customer model loaded at run time on his PC ; crane colours (Demag red/blue, generic yellow).
