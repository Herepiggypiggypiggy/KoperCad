//! Parts database and properties (WS-07).
//!
//! - [`Catalog`]: manufacturer parts with dimensions and technical data,
//!   searchable by order number, type, mnemonic (`mpcb`, `ol`, `pb`) or
//!   description. A starter catalog ships with the program; the user's own
//!   catalog lives in their profile ([`user_catalog_path`]).
//! - [`assign_part`] and friends: device-to-part assignment as commands, so
//!   assigning a part to 50 devices is one undo step.
//! - [`PropertySheet`]: the searchable properties panel model (WORKFLOW.md
//!   J12): common fields first, a filter over names and values, shared
//!   values across a selection, one command per edit.
//! - [`BulkTable`]: spreadsheet-style bulk edit with Excel copy and paste.
//! - [`import_catalog`]: CSV import with English, German and Dutch headers.
//! - [`import_inbox`]: the bulk import of every catalog file in one folder
//!   (`kopercad-cli parts import`), with a per-maker report.
//! - [`TableFile`], [`Mapping`], [`build_preview`]: the table import with a
//!   mapping step (CSV and Excel files with any column layout), a row by
//!   row preview with checks, and honest labelling of what the file does
//!   not say.
//! - [`ImportJob`], [`LocalLibrary`], [`import_bmecat`], [`step_box`]: the
//!   one-click part import and the per-user library of downloaded maker
//!   files (design: `docs/PARTS-LIBRARY-DESIGN.md`). No network code there.
//! - [`traceparts`]: the optional TraceParts API client, per-user key store
//!   and download cache (the only network code in this crate).
//!
//! There is deliberately no panel layout here yet: the screen design comes
//! from `docs/DESIGN.md`, and any UI built on top reads rows and returns
//! commands from these types.
//!
//! Nothing here edits the model directly: every change is a
//! [`novo_core::Command`] the caller runs with `Document::execute`.

mod addon_rows;
mod alternatives;
mod assign;
mod bmecat;
pub mod body;
mod browser;
mod bulk;
mod bundle;
mod cadmatch;
mod catalog;
mod compare;
mod csv;
pub mod custom_device;
mod dataportal;
pub mod describe;
mod etim;
mod fit;
mod import;
mod library;
mod macros;
mod makers;
mod panel;
mod pins;
pub mod place_list;
mod plain;
mod quality;
pub mod rating;
mod recipes;
mod schema;
mod search;
mod sheet;
mod stated;
mod step;
pub mod supplier_site;
mod table;
mod tablefile;
mod tablemap;
mod tablepreview;
pub mod terminal_pick;
pub mod tp_handoff;
pub mod traceparts;
mod used;
pub mod wiresize;
pub mod xlsx_guard;

pub use addon_rows::{
    MAX_ROWS as ADDON_PARTS_MAX_ROWS, PARTS_FILE_FORMAT, PartsFileError, addon_parts,
    parse_parts_file, set_addon_parts,
};
pub use alternatives::{StandIn, Why, stand_ins};
pub use assign::{
    AssignMode, Confidence, PartCandidate, PartProposal, Suggestion, Users, assign_cable_part,
    assign_choices, assign_part, assign_terminal_part, auto_assign_parts, catalog_entry,
    clear_parts, find_project_part, is_terminal_block, missing_parts, missing_parts_summary,
    propose_parts, propose_parts_for, remove_unused_parts, suggest_for_device,
    suggest_for_device_loaded, suggest_for_terminal, suggestions_for_device,
    suggestions_for_device_loaded, swap_part, terminal_kind_of, terminal_part, unused_parts,
    users_of,
};
pub use bmecat::{
    BmecatError, BmecatRead, ECLASS_CLASS_KEY, ETIM_CLASS_KEY, ListedCadFile, import_bmecat,
    read_bmecat,
};
pub use browser::{BrowserRow, RowAction, browser_rows};
pub use bulk::{
    InboxError, InboxOptions, InboxReport, MakerSummary, default_inbox, import_inbox, maker_guide,
    makers_with_files, prepare_inbox,
};
pub use bundle::{
    Applied, BUNDLE_FORMAT, Bundle, BundleError, BundleMode, Choices, ExportOptions, ExportReport,
    FileEntry, Manifest, Needed, Preview, export_bundle,
};
pub use cadmatch::{
    CadIdentity, CadLinks, CadName, Candidate, DropDecision, FileMatch, NameFrom, SizeMeasure,
    Verdict, assess_part, decide_drop, doc_id_of, match_batch, rank,
};
pub use catalog::{
    CATALOG_FORMAT_VERSION, Catalog, CatalogError, CatalogPart, Dimensions, MergePreview, PartKey,
    catalog_saves, keys, user_catalog_path,
};
pub use compare::{CompareRow, compare_parts};
pub use csv::{
    Column, DelimitedRow, ImportError, ImportReport, ParseError, column_for, import_catalog,
    parse_delimited,
};
pub use dataportal::{
    PORTAL_SOURCE, PortalCounts, PortalError, PortalFile, PortalRead, looks_like_portal,
    read_portal,
};
pub use describe::{
    ContactMarks, Description, Facts, RECIPES_FORMAT, Recipe, RecipeSet, TemplateError,
    check_template, describe_devices, describe_parts, device_description, recipe_id, recipes_path,
};
pub use etim::{EtimError, EtimModel};
pub use fit::{
    DeviceNeed, Fit, KindCheck, PartFacts, Role, Supply, check_kind, check_kind_with, coil_supply,
    conflict, conflict_with, dc_only, device_poles, device_role, fit, parse_supply, part_role,
};
pub use import::{
    Arrival, DownloadsWatcher, FallbackReason, FetchError, Fetcher, ImportJob, ImportOutcome,
    ImportState, MTIME_SLACK, MakerSource, RemoteFile, ScriptedAnswer, ScriptedFetcher,
    SourceTable, default_downloads_dir,
};
pub use library::{
    FileKind, ImportFlow, LIBRARY_FORMAT_VERSION, LibraryError, LocalLibrary, NewSource,
    SourceRecord, StoreBatch, default_library_root,
};
pub use macros::{
    CHAPTERS, CIRCUIT_ROOT, CONNECT_NOTE_WORDS, Chapter, CircuitError, CircuitSource, CircuitSpec,
    EXAMPLE_CAVEAT, Imported, MACRO_BASE_VERSION, MACRO_EXTENSION, MACRO_FORMAT,
    MACRO_FORMAT_VERSION, MACRO_PACK_EXTENSION, MACRO_PACK_FORMAT, MacroEntry, MacroError,
    MacroFile, MacroLibrary, MacroPack, MacroPart, MacroUpdate, MountItem, MountKind, MountPlate,
    MountRail, MountingView, OnConflict, PackEntry, ParamDraft, ParamKind, STARTER_FOLDER,
    SYMBOL_PAD, ThumbSymbol, Thumbnail, build_circuit, circuit_library, circuit_sources,
    connect_note, estop_relay_lesson_drawing, heater_thermostat_closing_when_hot, macro_missing,
    macro_updates, param_drafts, starter_macros, thumbnail, user_macros_dir, validate_parameters,
};
pub use makers::{ALIAS_FILE_NAME, MakerAliases};
pub use panel::{
    Clearances, ESTIMATED, Mounting, PanelData, TEMPERATURE_RANGE_C, is_panel_number_key,
    is_temperature_key, loss_unconfirmed, migrate_properties,
};
pub use pins::{
    CONNECTION_SOURCE_KEY, CONNECTION_SOURCE_PROPERTY, ConnectionData, POSITIONS_SOURCE_KEY,
    POSITIONS_SOURCE_PROPERTY, connection_data, connection_source, placed_terminals,
    positions_estimated, terminal_position, wire_range_problem,
    write_properties as write_terminal_positions,
};
pub use plain::plain_io_error;
pub use quality::{
    Completeness, Conflict, Criterion, Decision, DuplicateGroup, DuplicateReason, Fill, Finding,
    Grade, PartQuality, QualityReport, QueueItem, REVIEW_FILE_NAME, REVIEW_FORMAT_VERSION,
    ReviewEntry, ReviewError, ReviewLedger, Trust, assess, conflicts_between, duplicate_groups,
    fingerprint, incoming_conflicts, report as quality_report, review_path_for,
};
pub use recipes::{
    ApplyContext, Dim, GENERIC, Login, MakerRecipe, Mapped, Quantity, RECIPES, RecipeReport, Route,
    Skipped, Verified, local_keys, parse_quantity, recipe_for,
};
pub use schema::eng;
pub use schema::{
    Accessory, Asset, AssetKind, Classification, ConnectionKind, DataSource, DrillHole,
    DrillRepeat, FerruleRule, LetThroughPoint, Lifecycle, PartRef, PartTerminal, Price, Provenance,
    Side,
};
pub use search::{Matcher, normalize_code};
pub use sheet::{
    EditError, Group, INTERNAL_KEY_PREFIXES, LABEL_SYMBOL_KEY, PropertySheet, Row, RowKey,
    RowValue, STATION_KEY, display_value, is_internal_key, operator_roles, parse_number,
    parse_value, property_key, property_label, resolve_selection,
};
pub use stated::stated_data;
pub use step::{StepBox, StepError, StepMeasurer, step_box};
pub use table::{
    BulkError, BulkOutcome, BulkRow, BulkTable, TableColumn, apply_table, fill, find_device,
    set_cell,
};
pub use tablefile::{
    MAX_FILE_BYTES, MAX_ROWS, Sheet, TABLE_EXTENSIONS, TableError, TableFile, too_large_file,
};
pub use tablemap::{
    ColumnMap, DuplicateRule, MEASURES, Mapping, Measure, SavedMappings, Target, guess_header_row,
    measure, saved_mappings_path, split_header, stored_unit,
};
pub use tablepreview::{
    Counts, Coverage, ImportPreview, Issue, PreviewRow, RepeatedPart, RowStatus, Severity,
    build_preview, build_preview_with, rows_text,
};
pub use terminal_pick::{
    PE_STUD, TERMINAL_SIZES, TerminalSize, ladder_block, ladder_width_mm, pick_terminal,
};
pub use used::{PartUse, where_used};

/// Wall-clock budget helper shared with the integration tests (`tests/common`).
#[cfg(test)]
#[path = "../tests/common/speed.rs"]
mod speed;
