use crate::error::{Error, Result};
use crate::{available_matrices, builtin_matrix, MatrixOptions, SubstitutionMatrix};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const KEYBOARD_ASCII_WILDCARD: char = '\u{7f}';

pub fn keyboard_ascii_alphabet() -> String {
    (0u8..=127).map(char::from).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardOptions {
    pub name: String,
    pub alphabet: String,
    pub wildcard: char,
    pub scale: f64,
    pub match_margin: f64,
    pub floor: Option<f64>,
    pub gap_score: i64,
    pub gap_open_score: i64,
    pub gap_extend_score: i64,
    pub affine_gaps: bool,
}

impl Default for KeyboardOptions {
    fn default() -> Self {
        Self {
            name: "KEYBOARD".to_owned(),
            alphabet: keyboard_ascii_alphabet(),
            wildcard: KEYBOARD_ASCII_WILDCARD,
            scale: 2.0,
            match_margin: 4.0,
            floor: None,
            gap_score: -1,
            gap_open_score: 0,
            gap_extend_score: 0,
            affine_gaps: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfusionCount {
    pub typed: char,
    pub intended: char,
    pub count: f64,
}

pub fn keyboard_from_confusion_grid(
    counts: &[Vec<f64>],
    options: Option<&KeyboardOptions>,
) -> Result<SubstitutionMatrix> {
    let options = options.cloned().unwrap_or_default();
    let symbols = options.alphabet.chars().collect::<Vec<_>>();
    let size = symbols.len();
    if counts.len() != size || counts.iter().any(|row| row.len() != size) {
        return Err(Error::new("keyboard count grid does not match alphabet"));
    }
    if !options.scale.is_finite() || !options.match_margin.is_finite() {
        return Err(Error::new("keyboard scale and match margin must be finite"));
    }
    if options.floor.is_some_and(|value| !value.is_finite()) {
        return Err(Error::new("keyboard floor must be finite"));
    }

    let mut total = 0.0;
    let mut row_totals = vec![0.0; size];
    let mut column_totals = vec![0.0; size];
    for (row, values) in counts.iter().enumerate() {
        for (column, &value) in values.iter().enumerate() {
            if !value.is_finite() || value < 0.0 {
                return Err(Error::new(
                    "keyboard counts must be finite and non-negative",
                ));
            }
            total += value;
            row_totals[row] += value;
            column_totals[column] += value;
        }
    }

    let mut scores = vec![vec![0i32; size]; size];
    if total == 0.0 {
        for (row, values) in scores.iter_mut().enumerate() {
            values.fill(-1);
            values[row] = 1;
        }
    } else {
        let mut computed = vec![vec![f64::NEG_INFINITY; size]; size];
        let mut inferred_floor = f64::INFINITY;
        for row in 0..size {
            for column in 0..size {
                let denominator = row_totals[row] * column_totals[column];
                if counts[row][column] > 0.0 && denominator > 0.0 {
                    let value = options.scale * (counts[row][column] * total / denominator).log2();
                    inferred_floor = inferred_floor.min(value);
                    computed[row][column] = value;
                }
            }
        }
        let floor = options.floor.unwrap_or_else(|| {
            if inferred_floor.is_infinite() {
                -1.0
            } else {
                inferred_floor.floor()
            }
        });
        let mut best_substitution = -128i32;
        for row in 0..size {
            for column in 0..size {
                let value = if computed[row][column].is_finite() {
                    computed[row][column]
                } else {
                    floor
                };
                let score = value.round().clamp(-128.0, 127.0) as i32;
                scores[row][column] = score;
                if row != column {
                    best_substitution = best_substitution.max(score);
                }
            }
        }
        let diagonal = (f64::from(best_substitution.max(0)) + options.match_margin)
            .round()
            .clamp(-128.0, 127.0) as i32;
        for (index, row) in scores.iter_mut().enumerate() {
            row[index] = diagonal;
        }
    }

    let matrix_options = MatrixOptions {
        wildcard: options.wildcard,
        gap_score: options.gap_score,
        gap_open_score: options.gap_open_score,
        gap_extend_score: options.gap_extend_score,
        affine_gaps: options.affine_gaps,
    };
    SubstitutionMatrix::new(
        options.name,
        options.alphabet,
        &scores,
        Some(&matrix_options),
    )
}

pub fn keyboard_from_confusion_counts(
    counts: &[ConfusionCount],
    options: Option<&KeyboardOptions>,
) -> Result<SubstitutionMatrix> {
    let options = options.cloned().unwrap_or_default();
    let symbols = options.alphabet.chars().collect::<Vec<_>>();
    let indices = symbols
        .iter()
        .enumerate()
        .map(|(index, &symbol)| (symbol, index))
        .collect::<HashMap<_, _>>();
    let mut grid = vec![vec![0.0; symbols.len()]; symbols.len()];
    for count in counts {
        if !count.count.is_finite() || count.count < 0.0 {
            return Err(Error::new(
                "keyboard counts must be finite and non-negative",
            ));
        }
        if let (Some(&typed), Some(&intended)) =
            (indices.get(&count.typed), indices.get(&count.intended))
        {
            grid[typed][intended] += count.count;
        }
    }
    keyboard_from_confusion_grid(&grid, Some(&options))
}

pub fn keyboard_from_npy(
    path: impl AsRef<Path>,
    transpose: bool,
    options: Option<&KeyboardOptions>,
) -> Result<SubstitutionMatrix> {
    let path = path.as_ref();
    let mut grid = read_int8_npy(path)?;
    let mut options = options.cloned().unwrap_or_else(|| KeyboardOptions {
        name: path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("KEYBOARD")
            .to_owned(),
        ..KeyboardOptions::default()
    });
    let size = options.alphabet.chars().count();
    if grid.len() != size || grid.iter().any(|row| row.len() != size) {
        return Err(Error::new("keyboard matrix shape does not match alphabet"));
    }
    if transpose {
        for row in 0..size {
            let (through_row, following_rows) = grid.split_at_mut(row + 1);
            let current_row = &mut through_row[row];
            for (offset, following_row) in following_rows.iter_mut().enumerate() {
                let column = row + 1 + offset;
                std::mem::swap(&mut current_row[column], &mut following_row[row]);
            }
        }
    }
    let matrix_options = MatrixOptions {
        wildcard: options.wildcard,
        gap_score: options.gap_score,
        gap_open_score: options.gap_open_score,
        gap_extend_score: options.gap_extend_score,
        affine_gaps: options.affine_gaps,
    };
    let name = std::mem::take(&mut options.name);
    SubstitutionMatrix::new(name, options.alphabet, &grid, Some(&matrix_options))
}

fn read_int8_npy(path: &Path) -> Result<Vec<Vec<i32>>> {
    let data = fs::read(path)?;
    if data.len() < 10 || &data[..6] != b"\x93NUMPY" {
        return Err(Error::new("not a NumPy .npy file"));
    }
    let (header_start, header_size) = match data[6] {
        1 => (10usize, u16::from_le_bytes([data[8], data[9]]) as usize),
        2 | 3 if data.len() >= 12 => (
            12usize,
            u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize,
        ),
        version => return Err(Error::new(format!("unsupported NumPy version {version}"))),
    };
    let payload_start = header_start
        .checked_add(header_size)
        .ok_or_else(|| Error::new("NumPy header size overflow"))?;
    if payload_start > data.len() {
        return Err(Error::new("truncated NumPy header"));
    }
    let header = std::str::from_utf8(&data[header_start..payload_start])
        .map_err(|_| Error::new("NumPy header is not UTF-8"))?;
    let compact = header.replace(' ', "");
    if !compact.contains("'descr':'|i1'")
        && !compact.contains("\"descr\":'|i1'")
        && !compact.contains("\"descr\":\"|i1\"")
    {
        return Err(Error::new(
            "keyboard .npy matrix must use signed int8 values",
        ));
    }
    if compact.contains("fortran_order':True") || compact.contains("fortran_order\":True") {
        return Err(Error::new("Fortran-order NumPy matrices are unsupported"));
    }
    let shape_marker = compact
        .find("shape':(")
        .map(|index| index + "shape':(".len())
        .or_else(|| {
            compact
                .find("shape\":(")
                .map(|index| index + "shape\":(".len())
        })
        .ok_or_else(|| Error::new("cannot read NumPy shape"))?;
    let shape_end = compact[shape_marker..]
        .find(')')
        .map(|index| shape_marker + index)
        .ok_or_else(|| Error::new("cannot read NumPy shape"))?;
    let dimensions = compact[shape_marker..shape_end]
        .split(',')
        .filter(|value| !value.is_empty())
        .map(|value| {
            value
                .parse::<usize>()
                .map_err(|_| Error::new("invalid NumPy shape"))
        })
        .collect::<Result<Vec<_>>>()?;
    if dimensions.len() != 2 || dimensions[0] != dimensions[1] {
        return Err(Error::new(
            "keyboard .npy matrix must be square and two-dimensional",
        ));
    }
    let count = dimensions[0]
        .checked_mul(dimensions[1])
        .ok_or_else(|| Error::new("NumPy shape is too large"))?;
    let payload = &data[payload_start..];
    if payload.len() != count {
        return Err(Error::new("NumPy payload size does not match shape"));
    }
    Ok(payload
        .chunks(dimensions[1])
        .map(|row| {
            row.iter()
                .map(|&value| i8::from_ne_bytes([value]) as i32)
                .collect()
        })
        .collect())
}

pub fn keyboard_available() -> Result<Vec<String>> {
    let mut names = available_matrices()?
        .into_iter()
        .filter_map(|name| name.strip_prefix("keyboard:").map(str::to_owned))
        .collect::<Vec<_>>();
    names.sort();
    Ok(names)
}

pub fn keyboard(name: &str) -> Result<SubstitutionMatrix> {
    builtin_matrix(&format!(
        "keyboard:{}",
        name.strip_prefix("keyboard:").unwrap_or(name)
    ))
}
