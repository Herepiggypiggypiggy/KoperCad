# 3D scene on a worker (T15 follow-up)
Scope: rebuild of the 3D scene never stalls the window. Done: pure build split (view3d/scene_job.rs), worker for slow builds, old scene stays, "updating" dot after 150 ms. Next: GUI soak and real-GPU frame budget on Windows (perf thread). Open: maker-model plan/apply and the refresh still run on the window thread when the bundle lands.
