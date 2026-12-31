//! A table drawn on a page: motor data, settings, a list of spare terminals.
//!
//! In the project it is a free text with a shape of kind
//! [`ShapeKind::Table`](crate::page_shape::ShapeKind::Table). The words hold the cells the way a
//! spreadsheet puts them on the clipboard: a line for each row, a tab between two cells. So a table
//! can be pasted in and copied out as it is, and the search finds what stands in it.

/// The most rows and columns that are read from a text: more does not fit on a sheet.
pub const MOST_ROWS: usize = 200;
pub const MOST_COLUMNS: usize = 30;

/// Room to the left and right of the words in a cell, in text heights.
const PAD: f64 = 0.6;
/// The height of a row, in text heights.
const ROW: f64 = 2.0;
/// The narrowest column, in text heights: an empty one can still be written in by hand.
const LEAST: f64 = 3.0;

/// The cells of a table, every row as long as the longest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cells {
    pub rows: Vec<Vec<String>>,
}

impl Cells {
    /// An empty table.
    pub fn blank(rows: usize, columns: usize) -> Self {
        Cells {
            rows: vec![vec![String::new(); columns.max(1)]; rows.max(1)],
        }
    }

    /// A table of these rows, the short ones filled up.
    pub fn from_rows(mut rows: Vec<Vec<String>>) -> Self {
        rows.truncate(MOST_ROWS);
        for row in &mut rows {
            row.truncate(MOST_COLUMNS);
        }
        let widest = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        if rows.is_empty() {
            rows.push(Vec::new());
        }
        for row in &mut rows {
            row.resize(widest, String::new());
        }
        Cells { rows }
    }

    /// Reads a text as a spreadsheet copies it. Never empty: a text without a tab is one column.
    pub fn parse(text: &str) -> Self {
        let text = text.strip_suffix('\n').unwrap_or(text);
        let rows = text
            .split('\n')
            .take(MOST_ROWS)
            .map(|line| {
                line.trim_end_matches('\r')
                    .split('\t')
                    .take(MOST_COLUMNS)
                    .map(|cell| cell.trim().to_owned())
                    .collect()
            })
            .collect();
        Self::from_rows(rows)
    }

    pub fn to_text(&self) -> String {
        let clean = |cell: &String| cell.replace(['\t', '\n', '\r'], " ").trim().to_owned();
        let line = |row: &Vec<String>| row.iter().map(clean).collect::<Vec<_>>().join("\t");
        self.rows.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    pub fn columns(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }

    pub fn is_blank(&self) -> bool {
        self.rows.iter().flatten().all(|c| c.trim().is_empty())
    }

    /// Writes `block` over the cells from (`row`, `column`) on, and grows the table where needed.
    pub fn paste(&mut self, row: usize, column: usize, block: &Cells) {
        let rows = (row + block.rows.len()).clamp(self.rows.len(), MOST_ROWS.max(self.rows.len()));
        let columns =
            (column + block.columns()).clamp(self.columns(), MOST_COLUMNS.max(self.columns()));
        self.rows.resize(rows, Vec::new());
        for r in &mut self.rows {
            r.resize(columns, String::new());
        }
        for (r, line) in block.rows.iter().enumerate() {
            for (c, cell) in line.iter().enumerate() {
                if let Some(at) = self
                    .rows
                    .get_mut(row + r)
                    .and_then(|l| l.get_mut(column + c))
                {
                    at.clone_from(cell);
                }
            }
        }
    }

    /// Whether every filled cell of a column, below the header, starts as a number: such a column
    /// is set to the right.
    pub fn is_number(&self, column: usize, header: bool) -> bool {
        let mut cells = self
            .rows
            .iter()
            .skip(usize::from(header))
            .filter_map(|r| r.get(column))
            .filter(|c| !c.is_empty())
            .peekable();
        cells.peek().is_some()
            && cells.all(|c| {
                let digits = c.trim_start_matches(['-', '+', '±', '~', '<', '>', ' ']);
                digits.starts_with(|c: char| c.is_ascii_digit())
            })
    }

    /// The widths of the columns and the height of a row for a text of `height` mm whose letters
    /// are `advance` text heights wide.
    pub fn layout(&self, height: f64, advance: f64) -> Layout {
        let width = |column: usize| {
            let longest = self
                .rows
                .iter()
                .filter_map(|r| r.get(column))
                .map(|c| c.chars().count())
                .max()
                .unwrap_or(0);
            (longest as f64 * advance + 2.0 * PAD).max(LEAST) * height
        };
        Layout {
            columns: (0..self.columns()).map(width).collect(),
            row: ROW * height,
            rows: self.rows.len(),
            pad: PAD * height,
        }
    }
}

/// Where the lines and words of a table go, in mm from its top left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub columns: Vec<f64>,
    /// The height of each row.
    pub row: f64,
    pub rows: usize,
    /// Between the side of a cell and its words.
    pub pad: f64,
}

impl Layout {
    pub fn size(&self) -> [f64; 2] {
        [self.columns.iter().sum(), self.row * self.rows as f64]
    }

    /// The left side of a column.
    pub fn left(&self, column: usize) -> f64 {
        self.columns.iter().take(column).sum()
    }

    /// The lines: the outline first, then between the rows, then between the columns.
    pub fn lines(&self) -> Vec<Vec<[f64; 2]>> {
        let [w, h] = self.size();
        let mut out = vec![vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h], [0.0, 0.0]]];
        for r in 1..self.rows {
            let y = self.row * r as f64;
            out.push(vec![[0.0, y], [w, y]]);
        }
        for c in 1..self.columns.len() {
            let x = self.left(c);
            out.push(vec![[x, 0.0], [x, h]]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_from_a_spreadsheet_is_read_and_written_back() {
        let cells = Cells::parse("Motor\tkW\r\n-M1\t5.5\r\n-M2\r\n");
        assert_eq!(cells.rows.len(), 3);
        assert_eq!(cells.rows[2], ["-M2", ""]);
        assert_eq!(cells.to_text(), "Motor\tkW\n-M1\t5.5\n-M2\t");
        assert_eq!(Cells::parse(&cells.to_text()), cells);
        assert_eq!(Cells::parse("").rows, [[""]]);
    }

    #[test]
    fn pasting_grows_the_table_only_where_needed() {
        let mut cells = Cells::blank(3, 2);
        cells.paste(0, 0, &Cells::parse("a\tb"));
        assert_eq!((cells.rows.len(), cells.columns()), (3, 2));
        cells.paste(2, 1, &Cells::parse("c\td\ne\tf"));
        assert_eq!((cells.rows.len(), cells.columns()), (4, 3));
        assert_eq!(cells.rows[3], ["", "e", "f"]);
        assert_eq!(cells.rows[0], ["a", "b", ""]);
        let long = vec!["x"; 500].join("\n");
        cells.paste(0, 0, &Cells::parse(&long));
        assert_eq!(cells.rows.len(), MOST_ROWS);
    }

    #[test]
    fn a_column_of_numbers_is_known_without_its_header() {
        let cells = Cells::parse("Tag\tkW\tNote\n-M1\t5.5\t\n-M2\t-3 kW\t");
        assert!(!cells.is_number(0, true));
        assert!(cells.is_number(1, true) && !cells.is_number(1, false));
        assert!(!cells.is_number(2, true), "an empty column says nothing");
    }

    #[test]
    fn every_word_fits_its_cell() {
        let cells = Cells::parse("Tag\tDescription\n-M1\tCirculation pump");
        let layout = cells.layout(2.5, 0.6);
        assert!(layout.columns[1] >= 16.0 * 2.5 * 0.6);
        assert_eq!(layout.size()[1], 10.0);
        // The outline, one line between two rows and one between two columns.
        assert_eq!(layout.lines().len(), 3);
    }
}
