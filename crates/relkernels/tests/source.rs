//! The loop that the batch functions of a family share, against a
//! row-by-row model, and the texts of the errors it passes on.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test reports a failure by panicking"
)]

use std::mem::MaybeUninit;

use anyhow::Result;
use relkernels::ops::ArithmeticError;
use relkernels::source::{Source, Unary, map_rows};
use relkernels::{RowMask, RowMaskView};

/// A column by row, `None` for NULL.
struct Column(Vec<Option<i32>>);

impl Source<i32> for Column {
    fn get(&self, row: usize) -> Option<i32> {
        self.0[row]
    }
}

/// A value no row computes: the rows left unwritten keep it.
const UNWRITTEN: i32 = i32::MIN;

/// A sum of two columns and a negation of one, over 200 rows, row by row
/// as a model says: a selected row with no NULL argument gets its result
/// at its own row and its bit in `non_nulls`; no other row does.
#[test]
fn each_selected_row_without_null_gets_its_result() -> Result<()> {
    let nrows: usize = 200;
    let left = Column(
        (0..nrows)
            .map(|row| (row % 7 != 3).then_some(row as i32))
            .collect(),
    );
    let right = Column(
        (0..nrows)
            .map(|row| (row % 5 != 1).then_some(1000 * row as i32))
            .collect(),
    );
    let mut selected = vec![0_u64; nrows.div_ceil(64)];
    for row in (0..nrows).filter(|row| row % 3 != 2) {
        selected[row / 64] |= 1 << (row % 64);
    }
    let rows = RowMaskView::try_new(nrows, &selected)?;
    let chosen = |row: usize| selected[row / 64] >> (row % 64) & 1 == 1;
    let mut sums = vec![MaybeUninit::new(UNWRITTEN); nrows];
    let mut sum_rows = vec![0_u64; selected.len()];
    map_rows(
        &left,
        &right,
        rows,
        &mut sums,
        &mut RowMask::try_new(nrows, &mut sum_rows)?,
        |a, b| Ok::<_, ArithmeticError>(a + b),
    )?;
    let mut negations = vec![MaybeUninit::new(UNWRITTEN); nrows];
    let mut negation_rows = vec![0_u64; selected.len()];
    map_rows(
        &left,
        &Unary,
        rows,
        &mut negations,
        &mut RowMask::try_new(nrows, &mut negation_rows)?,
        |a, ()| Ok::<_, ArithmeticError>(-a),
    )?;
    let bit = |words: &[u64], row: usize| words[row / 64] >> (row % 64) & 1 == 1;
    for row in 0..nrows {
        let sum = left.0[row]
            .zip(right.0[row])
            .filter(|_| chosen(row))
            .map(|(a, b)| a + b);
        let negation = left.0[row].filter(|_| chosen(row)).map(|a| -a);
        // SAFETY: every value starts initialized.
        let got = unsafe { (sums[row].assume_init(), negations[row].assume_init()) };
        assert_eq!(
            (bit(&sum_rows, row), got.0),
            (sum.is_some(), sum.unwrap_or(UNWRITTEN)),
            "sum of row {row}"
        );
        assert_eq!(
            (bit(&negation_rows, row), got.1),
            (negation.is_some(), negation.unwrap_or(UNWRITTEN)),
            "negation of row {row}"
        );
    }
    Ok(())
}

/// The first error of a function fails the call as itself, with the text
/// PostgreSQL gives it; each error of arithmetic has its own.
#[test]
fn an_error_of_arithmetic_fails_the_call_with_its_text() -> Result<()> {
    let column = Column(vec![Some(1), Some(i32::MAX)]);
    let selected = [0b11];
    let mut values = [MaybeUninit::new(0); 2];
    let mut present = [0_u64];
    let error = map_rows(
        &column,
        &column,
        RowMaskView::try_new(2, &selected)?,
        &mut values,
        &mut RowMask::try_new(2, &mut present)?,
        |a: i32, b: i32| a.checked_add(b).ok_or(ArithmeticError::IntegerOutOfRange),
    )
    .unwrap_err();
    assert_eq!(
        error.downcast_ref::<ArithmeticError>(),
        Some(&ArithmeticError::IntegerOutOfRange)
    );
    assert_eq!(error.to_string(), "integer out of range");
    for (kind, text) in [
        (ArithmeticError::IntegerOutOfRange, "integer out of range"),
        (ArithmeticError::BigintOutOfRange, "bigint out of range"),
        (ArithmeticError::DivisionByZero, "division by zero"),
        (ArithmeticError::SmallintOutOfRange, "smallint out of range"),
    ] {
        assert_eq!(kind.to_string(), text);
    }
    Ok(())
}
