//! `kopercad-cli query`.
use std::io::Write;
use std::path::{Path, PathBuf};

use novo_reports::CsvOptions;

use crate::commands::{print, read, write_output};
use crate::{Failure, exit};

/// Writes an export through the shared guard: never over the input or any
/// other project or recovery file, atomically.
pub(crate) struct QueryArgs {
    pub(crate) sql: Option<String>,
    pub(crate) preset: Option<String>,
    pub(crate) presets: bool,
    pub(crate) tables: bool,
    pub(crate) output: Option<PathBuf>,
    pub(crate) json: bool,
    pub(crate) delimiter: char,
}

/// `kopercad-cli query`: the read-only query layer from the command line.
pub(crate) fn query_command(
    file: &Path,
    args: QueryArgs,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_reports::query;
    let project = read(file)?;
    if args.tables {
        for table in query::schema(&project) {
            let columns: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
            print(out, &format!("{}: {}", table.name, table.about))?;
            print(out, &format!("  {}", columns.join(", ")))?;
        }
        return Ok(exit::OK);
    }
    let saved = query::Presets::of(&project);
    if args.presets {
        if let Some(problem) = &saved.unreadable {
            return Err(Failure::new(exit::READ, problem.clone()));
        }
        for p in &saved.list {
            print(out, &format!("{}\n  {}", p.name, p.sql.replace('\n', " ")))?;
        }
        return Ok(exit::OK);
    }
    let (title, sql) = match (&args.sql, &args.preset) {
        (Some(sql), _) => ("Query".to_owned(), sql.clone()),
        (None, Some(name)) => {
            let preset = saved.get(name).ok_or_else(|| {
                Failure::new(
                    exit::USAGE,
                    format!(
                        "this project has no saved report named `{name}` (kopercad-cli query --presets lists them)"
                    ),
                )
            })?;
            (preset.name.clone(), preset.sql.clone())
        }
        (None, None) => {
            return Err(Failure::new(
                exit::USAGE,
                "give a query, --preset NAME, --presets or --tables",
            ));
        }
    };
    let result =
        query::run(&project, &sql).map_err(|e| Failure::new(exit::USAGE, e.describe(&sql)))?;
    let section = query::to_section("query", &title, &result);
    let report = novo_reports::ReportOutput {
        report: "query".into(),
        title,
        revision: project.edit_count(),
        sections: vec![section],
    };
    if let Some(path) = &args.output {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase);
        let bytes = match extension.as_deref() {
            Some("xlsx") => novo_reports::xlsx_bytes(&[&report])
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?,
            Some("csv") => novo_reports::to_csv(
                &report,
                &CsvOptions {
                    delimiter: args.delimiter,
                    ..CsvOptions::default()
                },
            )
            .into_bytes(),
            _ => {
                return Err(Failure::new(
                    exit::USAGE,
                    "the output file must end in .csv or .xlsx",
                ));
            }
        };
        write_output(file, path, &bytes, out)?;
        print(out, &format!("{} rows", result.rows.len()))?;
        return Ok(exit::OK);
    }
    if args.json {
        let rows: Vec<serde_json::Value> = result
            .rows
            .iter()
            .map(|row| {
                let mut map = serde_json::Map::new();
                for (column, value) in result.columns.iter().zip(row) {
                    map.insert(column.name.clone(), query_json(value));
                }
                serde_json::Value::Object(map)
            })
            .collect();
        print(out, &format!("{:#}", serde_json::Value::Array(rows)))?;
        return Ok(exit::OK);
    }
    let rows = report.sections[0].text_rows();
    let mut widths: Vec<usize> = result
        .columns
        .iter()
        .map(|c| c.name.chars().count())
        .collect();
    for row in &rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.chars().count());
        }
    }
    let line = |cells: Vec<&str>| {
        cells
            .iter()
            .zip(&widths)
            .map(|(c, w)| format!("{c:<w$}"))
            .collect::<Vec<_>>()
            .join("  ")
            .trim_end()
            .to_owned()
    };
    print(
        out,
        &line(result.columns.iter().map(|c| c.name.as_str()).collect()),
    )?;
    for row in &rows {
        print(out, &line(row.iter().map(String::as_str).collect()))?;
    }
    print(out, &format!("({} rows)", rows.len()))?;
    Ok(exit::OK)
}

pub(crate) fn query_json(value: &novo_reports::query::QValue) -> serde_json::Value {
    use novo_reports::query::QValue;
    match value {
        QValue::Null => serde_json::Value::Null,
        QValue::Bool(b) => (*b).into(),
        QValue::Int(i) => (*i).into(),
        QValue::Num(n) => {
            serde_json::Number::from_f64(*n).map_or(serde_json::Value::Null, Into::into)
        }
        QValue::Text(t) => t.clone().into(),
    }
}
