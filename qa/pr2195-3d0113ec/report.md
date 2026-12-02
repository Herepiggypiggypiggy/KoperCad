# PR 2195: wire size check says when a part's wire range cannot be used

Code source at git 3d0113ec22c4811071e7eca734e798c734654059 (HEAD.txt).

Scenario 187302-wire-size-check-names-unusable-part-data.qa, binaries from exact checkouts:
- PR code 3d0113ec22: passes at 1366x768 and 1920x1080, check_layout clean.
- Clean main 6f2bfb18fb29ab92b65edca257ffc177239b944f: fails at both sizes (baseline-main-6f2bfb18f/).
Tests: novo-checks conn_points (3 new), novo-tests connection_points_fixture.
