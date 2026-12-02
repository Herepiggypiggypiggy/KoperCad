# PR 2199: a catalog file without a price keeps the existing price

Code source at git 7b6f97b19b203faab0143e443d7ecab42146dbf3 (HEAD.txt).

Scenario 187401-reimport-without-price-keeps-the-price.qa, binaries from exact checkouts:
The final expect is "List price" (the 42.00 text also appears in the import report dock, so it cannot be the guard).
- PR code 7b6f97b19b: passes at 1366x768 and 1920x1080. check_layout gives one S4 note at 1920x1080 (the import report dock peeks out behind the wide Parts window; not blocking).
- Clean main fe735a6a75e8: fails at both sizes (baseline-main-fe735a6a7/), the part has no "List price" after the second file.
Unit test: a_later_file_without_a_price_keeps_the_price_already_there
