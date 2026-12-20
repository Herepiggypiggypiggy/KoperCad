#!/usr/bin/env bash
# Copies the crane generator's data into the crane kit add-on: the module sets of
# $CRANE_TEMPLATES_DIR/core and /options, and the rule set of $CRANE_RULES_DIR (default: the
# folder next to the templates, `rules`). The test `bundled_kit_data_matches_the_templates`
# (crates/novo-tests) fails while the add-on's copies differ from the sources.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
tpl="${CRANE_TEMPLATES_DIR:?set CRANE_TEMPLATES_DIR to the folder with core/ and options/}"
rules="${CRANE_RULES_DIR:-$tpl/../rules}"
data="$root/addons/crane-kit/pack/data"
mkdir -p "$data/modules" "$data/rules"
cp "$tpl"/core/*.module-set.toml "$tpl"/options/*.module-set.toml "$data/modules/"
sed '2s/conventions profile/standard profile/' "$rules/crane-drive.rules.toml" > "$data/rules/crane-drive.rules.toml"
mkdir -p "$root/addons/crane-kit/docs"
cp "$tpl/options/FORMAT.md" "$root/addons/crane-kit/docs/FORMAT.md"
echo "synced $(ls "$data/modules" | wc -l) module sets and the rule set"
