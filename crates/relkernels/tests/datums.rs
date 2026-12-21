#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test reports a failure by panicking"
)]
#![deny(unsafe_code)]

//! The kernels over a column of PostgreSQL Datums: a word of 64 bits
//! and a NULL flag for each row, which the column hands over whole as
//! [`WordBlock::Datum`]. Each kernel's answer from the whole words is
//! compared with its answer from the same column read row by row, or
//! with the answer worked out here. An int4 lives in the low 32 bits of
//! its Datum, and the high bits hold garbage; a NULL row holds a value
//! that would change the answer. So a kernel that reads the wrong bits,
//! the wrong lanes or a NULL row's value fails. The whole words are
//! taken only where the target has a vector set: without one both sides
//! read the rows, and these tests check little. CI requires the set
//! (`TESSERA_REQUIRE_SIMD`).

use std::marker::PhantomData;
use std::mem::MaybeUninit;

use anyhow::{Result, ensure};
use relkernels::cast::int4_to_int8;
use relkernels::count::count;
use relkernels::ops::{ArithOp, CompareOp};
use relkernels::set::{KeySet, in_set};
use relkernels::{ColumnReader, ColumnView, RowMask, RowMaskView, WordBlock, WordValues};
use relkernels::{int32, int64};

/// Two full words: the first decides that a kernel takes whole words.
const NROWS: usize = 128;

/// Garbage above the 32 bits of an int4.
const HIGH: u64 = 0xdead_beef << 32;

/// The NULL rows, different in each quarter of a word.
const NULLS: [u64; 2] = [0x8421_1248_0f00_a005, 0x0000_ff00_3c18_8001];

/// Selections of every kind a whole word takes: all rows, some rows in
/// every quarter, and a full word before a partial one.
const SELECTIONS: [[u64; 2]; 3] = [
    [u64::MAX, u64::MAX],
    [0xf0f0_3c3c_a5a5_0ff1, 0x7f00_00ff_1234_8765],
    [u64::MAX, 0x0003_8000_0f0f_00f0],
];

/// A value that a Datum holds in its low bits.
trait FromWord: Copy {
    fn from_word(word: u64) -> Self;
}

impl FromWord for i32 {
    fn from_word(word: u64) -> Self {
        word as i32
    }
}

impl FromWord for i64 {
    fn from_word(word: u64) -> Self {
        word as i64
    }
}

/// A column of Datums that hands its full words over whole, or, with
/// `whole` false, only row by row.
struct Datums<T> {
    words: Vec<u64>,
    isnull: Vec<bool>,
    whole: bool,
    value: PhantomData<T>,
}

impl<T: FromWord> Datums<T> {
    fn new(words: Vec<u64>, isnull: Vec<bool>, whole: bool) -> Self {
        Self {
            words,
            isnull,
            whole,
            value: PhantomData,
        }
    }

    fn value(&self, row: usize) -> Option<T> {
        (!self.isnull[row]).then(|| T::from_word(self.words[row]))
    }
}

impl<T: FromWord> ColumnReader for Datums<T> {
    type Value = T;

    fn nrows(&self) -> usize {
        self.words.len()
    }

    fn get(&self, row: usize) -> Result<Option<T>> {
        ensure!(row < self.words.len(), "row {row} is out of bounds");
        Ok(self.value(row))
    }

    fn word_values(
        &self,
        word_index: usize,
        selected: u64,
    ) -> Result<impl Iterator<Item = (usize, Option<T>)> + '_> {
        WordValues::try_new(self.nrows(), word_index, selected, u64::MAX, |row| {
            self.value(row)
        })
    }

    fn word_block(&self, word_index: usize) -> Option<WordBlock<'_, T>> {
        let rows = word_index * 64..word_index * 64 + 64;
        if !self.whole || rows.end > self.words.len() {
            return None;
        }
        Some(WordBlock::Datum {
            values: self.words[rows.clone()].try_into().ok()?,
            isnull: self.isnull[rows].try_into().ok()?,
        })
    }
}

fn is_null(row: usize) -> bool {
    NULLS[row / 64] >> (row % 64) & 1 == 1
}

/// The int4 of a row, between -1001 and 1001; a NULL row holds an edge
/// of the type instead.
fn int4(row: usize) -> i32 {
    match (is_null(row), row % 2) {
        (true, 0) => i32::MIN,
        (true, _) => i32::MAX,
        (false, _) => (row as i32 * 7919) % 2003 - 1001,
    }
}

/// A divisor of a row, never zero.
fn divisor(row: usize) -> i32 {
    (row % 13) as i32 + 2
}

/// The int4 Datums of `value`, whole or by rows.
fn int4s(value: fn(usize) -> i32, whole: bool) -> Datums<i32> {
    let words = (0..NROWS)
        .map(|row| u64::from(value(row) as u32) | HIGH)
        .collect();
    Datums::new(words, (0..NROWS).map(is_null).collect(), whole)
}

/// The int8 Datums: values beyond the range of an int4, and the edges
/// of int8 in the NULL rows.
fn int8s(whole: bool) -> Datums<i64> {
    let words = (0..NROWS)
        .map(|row| match (is_null(row), row % 2) {
            (true, 0) => i64::MIN as u64,
            (true, _) => i64::MAX as u64,
            (false, _) => (i64::from(int4(row)) * 3_000_000_007) as u64,
        })
        .collect();
    Datums::new(words, (0..NROWS).map(is_null).collect(), whole)
}

fn selected(selection: &[u64], row: usize) -> bool {
    selection[row / 64] >> (row % 64) & 1 == 1
}

#[allow(unsafe_code)]
fn written<T: Copy>(slot: &MaybeUninit<T>) -> T {
    // SAFETY: every slot was created initialized and the kernels only
    // write initialized values.
    unsafe { slot.assume_init() }
}

/// The count of a Datum block reads its NULL flags and the selection of
/// every quarter of a word.
#[test]
fn a_count_of_datums_counts_the_selected_rows_that_are_not_null() -> Result<()> {
    let whole = int4s(int4, true);
    for selection in SELECTIONS {
        let rows = RowMaskView::try_new(NROWS, &selection)?;
        let expected = (0..NROWS)
            .filter(|&row| selected(&selection, row) && !is_null(row))
            .count();
        assert_eq!(count(&whole, &rows)?, expected, "{selection:x?}");
    }
    Ok(())
}

/// Sums and extremes of whole words of Datums add up the selected rows
/// that are not NULL, each read from its low bits for an int4.
#[test]
fn sums_and_extremes_of_datums_are_those_of_their_rows() -> Result<()> {
    let (whole, by_rows) = (int4s(int4, true), int4s(int4, false));
    let (whole8, by_rows8) = (int8s(true), int8s(false));
    for selection in SELECTIONS {
        let rows = RowMaskView::try_new(NROWS, &selection)?;
        let what = format!("{selection:x?}");
        assert_eq!(
            int32::sum(&whole, &rows)?,
            int32::sum(&by_rows, &rows)?,
            "{what}"
        );
        assert_eq!(
            int32::min(&whole, &rows)?,
            int32::min(&by_rows, &rows)?,
            "{what}"
        );
        assert_eq!(
            int32::max(&whole, &rows)?,
            int32::max(&by_rows, &rows)?,
            "{what}"
        );
        assert_eq!(
            int64::min(&whole8, &rows)?,
            int64::min(&by_rows8, &rows)?,
            "{what}"
        );
        assert_eq!(
            int64::max(&whole8, &rows)?,
            int64::max(&by_rows8, &rows)?,
            "{what}"
        );
    }
    Ok(())
}

/// A full word with no NULL is reduced without a mask: its extreme is
/// found in whichever row it lies, dense and Datum alike.
#[test]
fn an_extreme_of_a_full_word_is_found_in_any_row() -> Result<()> {
    let selection = [u64::MAX];
    let rows = RowMaskView::try_new(64, &selection)?;
    for at in 0..64 {
        for extreme in [-5_000, 5_000] {
            let values: Vec<i32> = (0..64)
                .map(|row| if row == at { extreme } else { row })
                .collect();
            let dense = ColumnView::try_new(&values, None)?;
            let words = values.iter().map(|&v| u64::from(v as u32) | HIGH);
            let datums = Datums::<i32>::new(words.collect(), vec![false; 64], true);
            let least = values.iter().min().copied();
            let greatest = values.iter().max().copied();
            assert_eq!(int32::min(&dense, &rows)?, least, "row {at}");
            assert_eq!(int32::min(&datums, &rows)?, least, "row {at}");
            assert_eq!(int32::max(&dense, &rows)?, greatest, "row {at}");
            assert_eq!(int32::max(&datums, &rows)?, greatest, "row {at}");
        }
    }
    Ok(())
}

/// A filter of whole words of Datums passes the rows whose value passes
/// and never a NULL row, whose value would.
#[test]
fn a_filter_of_datums_passes_the_rows_whose_value_passes() -> Result<()> {
    let (whole, by_rows) = (int4s(int4, true), int4s(int4, false));
    let (whole8, by_rows8) = (int8s(true), int8s(false));
    for selection in SELECTIONS {
        for op in [CompareOp::Lt, CompareOp::Ge] {
            let filtered = |column: &dyn Fn(&mut RowMask<'_>) -> Result<()>| {
                let mut words = selection;
                column(&mut RowMask::try_new(NROWS, &mut words)?)?;
                Ok::<_, anyhow::Error>(words)
            };
            let what = format!("{op:?} {selection:x?}");
            assert_eq!(
                filtered(&|rows| int32::filter(&whole, rows, op, 0))?,
                filtered(&|rows| int32::filter(&by_rows, rows, op, 0))?,
                "{what}"
            );
            assert_eq!(
                filtered(&|rows| int64::filter(&whole8, rows, op, 0))?,
                filtered(&|rows| int64::filter(&by_rows8, rows, op, 0))?,
                "{what}"
            );
        }
    }
    Ok(())
}

/// Widening whole words of Datums writes each selected non-NULL row's
/// int4, read from the low bits, and marks those rows alone.
#[test]
fn widened_datums_are_the_int4s_of_their_rows() -> Result<()> {
    let widened = |column: &Datums<i32>, rows: &RowMaskView<'_>| -> Result<_> {
        let mut values = vec![MaybeUninit::new(i64::MIN); NROWS];
        let mut words = [0; 2];
        int4_to_int8(
            column,
            rows,
            &mut values,
            &mut RowMask::try_new(NROWS, &mut words)?,
        )?;
        let values: Vec<i64> = (0..NROWS)
            .filter(|&row| words[row / 64] >> (row % 64) & 1 == 1)
            .map(|row| written(&values[row]))
            .collect();
        Ok((words, values))
    };
    let (whole, by_rows) = (int4s(int4, true), int4s(int4, false));
    for selection in SELECTIONS {
        let rows = RowMaskView::try_new(NROWS, &selection)?;
        assert_eq!(
            widened(&whole, &rows)?,
            widened(&by_rows, &rows)?,
            "{selection:x?}"
        );
    }
    Ok(())
}

/// The lanes that whole words of Datums compute one by one, an int4
/// division by a column and an int8 product, read each Datum as its
/// width does.
#[test]
fn arithmetic_lane_by_lane_reads_each_datum_as_its_width() -> Result<()> {
    fn computed<T: Copy>(
        run: impl Fn(&mut [MaybeUninit<T>], &mut RowMask<'_>) -> Result<()>,
        sentinel: T,
    ) -> Result<Vec<(usize, T)>> {
        let mut values = vec![MaybeUninit::new(sentinel); NROWS];
        let mut words = [0; 2];
        run(&mut values, &mut RowMask::try_new(NROWS, &mut words)?)?;
        // The rows with a result alone: the other slots are unspecified.
        Ok((0..NROWS)
            .filter(|&row| words[row / 64] >> (row % 64) & 1 == 1)
            .map(|row| (row, written(&values[row])))
            .collect())
    }
    let (left, left_rows) = (int4s(int4, true), int4s(int4, false));
    let (right, right_rows) = (int4s(divisor, true), int4s(divisor, false));
    let (whole8, by_rows8) = (int8s(true), int8s(false));
    for selection in SELECTIONS {
        let rows = RowMaskView::try_new(NROWS, &selection)?;
        let what = format!("{selection:x?}");
        let quotients = |l: &Datums<i32>, r: &Datums<i32>| {
            computed(
                |out, non_nulls| int32::arith_columns(ArithOp::Div, l, r, &rows, out, non_nulls),
                0,
            )
        };
        assert_eq!(
            quotients(&left, &right)?,
            quotients(&left_rows, &right_rows)?,
            "{what}"
        );
        let products = |column: &Datums<i64>| {
            computed(
                |out, non_nulls| {
                    int64::arith_scalar(ArithOp::Mul, column, 3, &rows, out, non_nulls)
                },
                0,
            )
        };
        assert_eq!(products(&whole8)?, products(&by_rows8)?, "{what}");
    }
    Ok(())
}

/// A set of int8 keys finds them in whole words of either storage, in
/// every quarter, at other rows in each, and at both lanes of a vector
/// of two.
#[test]
fn an_int8_set_finds_its_keys_anywhere_in_a_word() -> Result<()> {
    let values: Vec<i64> = (0..64).map(|row| row * 1_000_003).collect();
    let hits = |row: usize| matches!(row % 16, 7 | 10 | 14) || row % 16 == row / 16;
    let keys: Vec<i64> = (0..64)
        .filter(|&row| hits(row))
        .map(|row| values[row])
        .collect();
    let set = KeySet::new(&keys);
    let expected = (0..64)
        .filter(|&row| hits(row))
        .fold(0, |bits, row| bits | 1 << row);
    let selection = [u64::MAX];
    let found = |column: &dyn Fn(&mut RowMask<'_>, &mut RowMask<'_>) -> Result<()>| {
        let (mut found, mut present) = ([0], [0]);
        column(
            &mut RowMask::try_new(64, &mut found)?,
            &mut RowMask::try_new(64, &mut present)?,
        )?;
        Ok::<_, anyhow::Error>((found[0], present[0]))
    };
    let rows = RowMaskView::try_new(64, &selection)?;
    let dense = ColumnView::try_new(&values, None)?;
    let datums = Datums::<i64>::new(
        values.iter().map(|&v| v as u64).collect(),
        vec![false; 64],
        true,
    );
    assert_eq!(
        found(&|f, p| in_set(&set, &dense, rows, f, p))?,
        (expected, u64::MAX)
    );
    assert_eq!(
        found(&|f, p| in_set(&set, &datums, rows, f, p))?,
        (expected, u64::MAX)
    );
    Ok(())
}
