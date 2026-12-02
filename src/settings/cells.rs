//! The columns and rows the main window opens at.

use std::ops::RangeInclusive;

use super::within;

pub const COLUMNS: RangeInclusive<u16> = 20..=500;
pub const ROWS: RangeInclusive<u16> = 5..=200;

/// Both 0 for none, else both in range.
pub(super) fn check(cells: (u16, u16)) -> anyhow::Result<()> {
    match cells {
        (0, 0) => Ok(()),
        (0, _) | (_, 0) => anyhow::bail!("window_columns and window_rows are set together"),
        (columns, rows) => {
            within("window_columns", columns, &COLUMNS)?;
            within("window_rows", rows, &ROWS)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Settings;

    fn check(columns: u16, rows: u16) -> Result<(), String> {
        let settings = Settings {
            window_columns: columns,
            window_rows: rows,
            ..Settings::default()
        };
        settings.validate().map_err(|error| error.to_string())
    }

    #[test]
    fn cells_are_none_or_both_in_range() {
        let older: Settings = serde_json::from_str(r#"{"font_family":"Menlo"}"#).expect("parses");
        assert_eq!((older.window_columns, older.window_rows), (0, 0));
        assert_eq!(check(0, 0), Ok(()));
        assert_eq!(check(80, 24), Ok(()));
        assert_eq!(check(500, 200), Ok(()));
        let together = Err("window_columns and window_rows are set together".into());
        assert_eq!(check(80, 0), together);
        assert_eq!(check(0, 24), together);
        assert_eq!(
            check(19, 24),
            Err("window_columns is 19, outside 20 to 500".into())
        );
        assert_eq!(
            check(80, 201),
            Err("window_rows is 201, outside 5 to 200".into())
        );
    }
}
