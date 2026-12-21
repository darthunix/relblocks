//! The text kernels against references of another derivation: LIKE by
//! dynamic programming over the pattern, pieces over the string's
//! characters.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test reports a failure by panicking"
)]

use anyhow::Result;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use std::mem::MaybeUninit;

use edgecases::{edge, property};
use relkernels::text::{
    self, Bounds, Chars, Length, Like, Piece, Strings, Text, char_count, lengths, like,
};
use relkernels::{RowMask, RowMaskView};

/// Rows of strings for the batch functions: a NULL in every seventh, a
/// value not in place in every eleventh, and strings of `a` and `b`.
struct Rows(Vec<Option<Option<String>>>);

impl Rows {
    fn new(nrows: usize) -> Self {
        Self(
            (0..nrows)
                .map(|row| match row {
                    _ if row % 7 == 3 => None,
                    _ if row % 11 == 5 => Some(None),
                    _ => Some(Some(
                        (0..row % 9)
                            .map(|at| if (row + at) % 3 == 0 { 'b' } else { 'a' })
                            .collect(),
                    )),
                })
                .collect(),
        )
    }
}

impl Strings for Rows {
    fn get(&self, row: usize) -> Text<'_> {
        match &self.0[row] {
            None => Text::Null,
            Some(None) => Text::Other,
            Some(Some(string)) => Text::Bytes(string.as_bytes()),
        }
    }
}

/// The selected rows: all but every fifth, over several words of a mask.
fn selected(nrows: usize) -> Vec<u64> {
    let mut words = vec![0_u64; nrows.div_ceil(64)];
    for row in (0..nrows).filter(|row| row % 5 != 2) {
        words[row / 64] |= 1 << (row % 64);
    }
    words
}

fn bits(words: &[u64], nrows: usize) -> Vec<bool> {
    (0..nrows)
        .map(|row| words[row / 64] >> (row % 64) & 1 == 1)
        .collect()
}

/// LIKE, a length and a piece of 200 rows, row by row as a model says: a
/// NULL leaves the rows, a value not in place goes to the rest, a string
/// is kept by its match, its length and its piece written at its row.
#[test]
fn the_batch_functions_answer_each_selected_row() -> Result<()> {
    let nrows = 200;
    let source = Rows::new(nrows);
    let selected = selected(nrows);
    let chosen = bits(&selected, nrows);
    let pattern = Like::parse(b"%ab%").unwrap();
    let mut kept = selected.clone();
    let mut rest = vec![0_u64; kept.len()];
    like(
        &source,
        &pattern,
        false,
        &mut RowMask::try_new(nrows, &mut kept)?,
        &mut RowMask::try_new(nrows, &mut rest)?,
    )?;
    let (kept, rest) = (bits(&kept, nrows), bits(&rest, nrows));
    for row in 0..nrows {
        let (keep, other) = match (&source.0[row], chosen[row]) {
            (_, false) | (None, true) => (false, false),
            (Some(None), true) => (false, true),
            (Some(Some(string)), true) => (string.contains("ab"), false),
        };
        assert_eq!((kept[row], rest[row]), (keep, other), "LIKE of row {row}");
    }
    let view = RowMaskView::try_new(nrows, &selected)?;
    let mut values = vec![MaybeUninit::new(-1); nrows];
    let mut non_nulls = vec![0_u64; selected.len()];
    let mut rest = vec![0_u64; selected.len()];
    lengths(
        Length::Octets,
        Chars::Utf8,
        &source,
        view,
        &mut values,
        &mut RowMask::try_new(nrows, &mut non_nulls)?,
        &mut RowMask::try_new(nrows, &mut rest)?,
    )?;
    let piece = Piece::Substring {
        start: 2,
        length: Some(3),
    };
    let mut starts = vec![MaybeUninit::new(-1); nrows];
    let mut taken = vec![MaybeUninit::new(-1); nrows];
    let mut piece_non_nulls = vec![0_u64; selected.len()];
    let mut piece_rest = vec![0_u64; selected.len()];
    text::pieces(
        piece,
        Chars::Utf8,
        &source,
        view,
        &mut Bounds {
            starts: &mut starts,
            lengths: &mut taken,
            non_nulls: RowMask::try_new(nrows, &mut piece_non_nulls)?,
            rest: RowMask::try_new(nrows, &mut piece_rest)?,
        },
    )?;
    let (non_nulls, rest) = (bits(&non_nulls, nrows), bits(&rest, nrows));
    let (piece_non_nulls, piece_rest) = (bits(&piece_non_nulls, nrows), bits(&piece_rest, nrows));
    for row in 0..nrows {
        let present = chosen[row] && source.0[row].is_some();
        let other = chosen[row] && matches!(source.0[row], Some(None));
        assert_eq!(
            (non_nulls[row], rest[row]),
            (present, other),
            "length of row {row}"
        );
        assert_eq!(
            (piece_non_nulls[row], piece_rest[row]),
            (present, other),
            "piece of row {row}"
        );
        if let (true, Some(Some(string))) = (chosen[row], &source.0[row]) {
            // SAFETY: written for every selected row with a string in place.
            let (length, start, take) = unsafe {
                (
                    values[row].assume_init(),
                    starts[row].assume_init(),
                    taken[row].assume_init(),
                )
            };
            assert_eq!(length as usize, string.len(), "length of row {row}");
            let from = string.len().min(1);
            let to = string.len().min(4);
            assert_eq!(
                (start as usize, take as usize),
                (from, to - from),
                "piece of row {row}"
            );
        }
    }
    Ok(())
}

/// LIKE of literals and `%` by dynamic programming: `matched[i][j]` when
/// the first `i` pattern bytes match the first `j` string bytes.
fn like_reference(pattern: &[u8], string: &[u8]) -> bool {
    let mut matched = vec![vec![false; string.len() + 1]; pattern.len() + 1];
    matched[0][0] = true;
    for i in 1..=pattern.len() {
        for j in 0..=string.len() {
            matched[i][j] = if pattern[i - 1] == b'%' {
                matched[i - 1][j] || (j > 0 && matched[i][j - 1])
            } else {
                j > 0 && matched[i - 1][j - 1] && pattern[i - 1] == string[j - 1]
            };
        }
    }
    matched[pattern.len()][string.len()]
}

/// Patterns of `a`, `b` and `%` against strings of `a` and `b`, short
/// enough that every way to split a match occurs.
#[test]
fn like_matches_as_dynamic_programming() {
    let pair = (
        vec(select(b"ab%".to_vec()), 0..8),
        vec(select(b"ab".to_vec()), 0..10),
    );
    property(vec(pair, 0..64), |pairs| -> Result<()> {
        for (pattern, string) in pairs {
            let like = Like::parse(&pattern).unwrap();
            assert_eq!(
                like.matches(&string),
                like_reference(&pattern, &string),
                "{} {}",
                String::from_utf8_lossy(&pattern),
                String::from_utf8_lossy(&string)
            );
        }
        Ok(())
    });
}

/// Patterns of one to six inner pieces of 0 to 40 bytes, with or without
/// a head and a tail, against strings of 0 to 300 bytes, so that a
/// search of a piece runs over strings long enough for its loops over
/// vectors, and the pieces past the searchers made once a pattern run the
/// search kept for them: most pieces are cut from the string itself,
/// found where they were cut or earlier, and the others drawn apart,
/// found late or not at all, or empty, a `%%` that takes no searcher.
/// Three common bytes and a rare one, so that a piece's first byte stops
/// a search often and its rarest seldom.
#[test]
fn like_long_strings_as_dynamic_programming() {
    let alphabet = || select(b"aabbcz".to_vec());
    let piece = (
        any::<bool>(),
        any::<usize>(),
        1..=40usize,
        vec(alphabet(), 0..=40),
    );
    let case = (
        vec(alphabet(), 0..=300),
        vec(piece, 1..=6),
        any::<bool>(),
        any::<bool>(),
    );
    property(vec(case, 1..=16), |cases| -> Result<()> {
        for (string, pieces, head, tail) in cases {
            let cut = |from: usize, len: usize| -> Vec<u8> {
                if string.is_empty() {
                    return b"a".to_vec();
                }
                let from = from % string.len();
                string[from..(from + len).min(string.len())].to_vec()
            };
            let mut pattern = Vec::new();
            if head {
                pattern.extend(cut(0, 3));
            }
            for (from_string, from, len, own) in &pieces {
                pattern.push(b'%');
                pattern.extend(if *from_string {
                    cut(*from, *len)
                } else {
                    own.clone()
                });
            }
            pattern.push(b'%');
            if tail {
                pattern.extend(cut(string.len().saturating_sub(2), 2));
            }
            let like = Like::parse(&pattern).unwrap();
            assert_eq!(
                like.matches(&string),
                like_reference(&pattern, &string),
                "{} {}",
                String::from_utf8_lossy(&pattern),
                String::from_utf8_lossy(&string)
            );
        }
        Ok(())
    });
}

/// A piece by the string's characters, as the core's functions describe it.
fn piece_reference(piece: Piece, string: &str) -> String {
    let chars: Vec<char> = string.chars().collect();
    let count = chars.len() as i64;
    let slice = |from: i64, to: i64| -> String {
        let from = from.clamp(0, count) as usize;
        let to = to.clamp(0, count) as usize;
        if from >= to {
            String::new()
        } else {
            chars[from..to].iter().collect()
        }
    };
    match piece {
        Piece::Substring { start, length } => {
            let from = i64::from(start.max(1)) - 1;
            match length {
                None => slice(from, count),
                Some(length) => slice(from, i64::from(start) + i64::from(length) - 1),
            }
        }
        Piece::Left(n) if n >= 0 => slice(0, i64::from(n)),
        Piece::Left(n) => slice(0, count + i64::from(n)),
        Piece::Right(n) if n >= 0 => slice(count - i64::from(n), count),
        Piece::Right(n) => slice(-i64::from(n), count),
        Piece::Rtrim => string.trim_end_matches(' ').to_owned(),
        Piece::Ltrim => string.trim_start_matches(' ').to_owned(),
        Piece::Btrim => string.trim_matches(' ').to_owned(),
    }
}

/// A count or position of a piece: small, around the string's length, or
/// an edge of int4.
fn count() -> BoxedStrategy<i32> {
    prop_oneof![3 => -15..=15, 1 => edge::<i32>()].boxed()
}

fn pieces() -> impl Strategy<Value = Piece> {
    prop_oneof![
        (count(), proptest::option::of(count())).prop_map(|(start, length)| Piece::Substring {
            start,
            length: length.map(i32::saturating_abs)
        }),
        count().prop_map(Piece::Left),
        count().prop_map(Piece::Right),
        Just(Piece::Rtrim),
        Just(Piece::Ltrim),
        Just(Piece::Btrim),
    ]
}

/// Strings of spaces and characters of one to four UTF-8 bytes.
fn strings() -> impl Strategy<Value = String> {
    vec(select(vec![" ", "a", "é", "€", "𝄞"]), 0..12).prop_map(|chars| chars.concat())
}

#[test]
fn pieces_match_the_characters() {
    property(vec((pieces(), strings()), 0..64), |cases| -> Result<()> {
        for (piece, string) in cases {
            let (from, to) = piece.bounds(string.as_bytes(), Chars::Utf8)?;
            assert_eq!(
                &string.as_bytes()[from..to],
                piece_reference(piece, &string).as_bytes(),
                "{piece:?} {string:?}"
            );
            assert_eq!(
                char_count(string.as_bytes(), Chars::Utf8),
                string.chars().count() as i64
            );
        }
        Ok(())
    });
}

/// A column of bpchar values: NULL, a value not in place, or bytes.
struct Bpchars(Vec<Option<Option<Vec<u8>>>>);

impl Strings for Bpchars {
    fn get(&self, row: usize) -> Text<'_> {
        match &self.0[row] {
            None => Text::Null,
            Some(None) => Text::Other,
            Some(Some(bytes)) => Text::Bytes(bytes),
        }
    }
}

/// A scalar, which `compare` prepares once.
struct Scalar(Vec<u8>);

impl Strings for Scalar {
    fn get(&self, _row: usize) -> Text<'_> {
        Text::Bytes(&self.0)
    }

    fn constant(&self) -> Option<&[u8]> {
        Some(&self.0)
    }
}

/// The same scalar read row by row, as a column of one value: the
/// reference.
struct Repeated(Vec<u8>);

impl Strings for Repeated {
    fn get(&self, _row: usize) -> Text<'_> {
        Text::Bytes(&self.0)
    }
}

/// Bytes of `a`, `b` and spaces, so that values differ in their trailing
/// spaces alone.
fn bpchar_bytes() -> impl Strategy<Value = Vec<u8>> {
    vec(select(vec![b'a', b'b', b' ']), 0..6)
}

/// A bpchar column's equality and inequality with a scalar on either side
/// keep and set aside the same rows whether the scalar is prepared once or
/// read row by row.
#[test]
fn a_bpchar_scalar_prepared_once_compares_as_one_read_per_row() {
    let row = prop_oneof![
        1 => Just(None),
        1 => Just(Some(None)),
        6 => bpchar_bytes().prop_map(|bytes| Some(Some(bytes))),
    ];
    property(
        (vec(row, 0..130), bpchar_bytes()),
        |(values, scalar)| -> Result<()> {
            let nrows = values.len();
            let column = Bpchars(values);
            let selected = selected(nrows);
            for equal in [true, false] {
                for scalar_left in [false, true] {
                    let run = |prepared: bool| -> Result<(Vec<u64>, Vec<u64>)> {
                        let mut kept = selected.clone();
                        let mut rest = vec![0_u64; kept.len()];
                        let mut rows = RowMask::try_new(nrows, &mut kept)?;
                        let mut other = RowMask::try_new(nrows, &mut rest)?;
                        match (prepared, scalar_left) {
                            (true, false) => text::compare(
                                equal,
                                true,
                                &column,
                                &Scalar(scalar.clone()),
                                &mut rows,
                                &mut other,
                            )?,
                            (true, true) => text::compare(
                                equal,
                                true,
                                &Scalar(scalar.clone()),
                                &column,
                                &mut rows,
                                &mut other,
                            )?,
                            (false, false) => text::compare(
                                equal,
                                true,
                                &column,
                                &Repeated(scalar.clone()),
                                &mut rows,
                                &mut other,
                            )?,
                            (false, true) => text::compare(
                                equal,
                                true,
                                &Repeated(scalar.clone()),
                                &column,
                                &mut rows,
                                &mut other,
                            )?,
                        }
                        Ok((kept, rest))
                    };
                    assert_eq!(
                        run(true)?,
                        run(false)?,
                        "equal {equal}, scalar on the left {scalar_left}, {scalar:?}"
                    );
                }
            }
            Ok(())
        },
    );
}

/// `starts_with` and the sort words of 200 rows, row by row as a model
/// says: a NULL leaves the rows, a value not in place goes to the rest,
/// a string is kept by its prefix and its sort word written at its row.
#[test]
fn starts_with_and_sort_words_answer_each_selected_row() -> Result<()> {
    let nrows = 200;
    let source = Rows::new(nrows);
    let selected = selected(nrows);
    let chosen = bits(&selected, nrows);
    let mut kept = selected.clone();
    let mut rest = vec![0_u64; kept.len()];
    text::starts_with(
        &source,
        b"ab",
        &mut RowMask::try_new(nrows, &mut kept)?,
        &mut RowMask::try_new(nrows, &mut rest)?,
    )?;
    let (kept, rest) = (bits(&kept, nrows), bits(&rest, nrows));
    let view = RowMaskView::try_new(nrows, &selected)?;
    // The sort word of an ASCII string is below 0, so an unwritten slot
    // shows. The crate's unit tests judge sort_word itself; this test
    // judges the rows, the NULLs and the rest of sort_words.
    const SENTINEL: i64 = 1;
    let mut words = vec![MaybeUninit::new(SENTINEL); nrows];
    let mut non_nulls = vec![0_u64; selected.len()];
    let mut word_rest = vec![0_u64; selected.len()];
    text::sort_words(
        &source,
        view,
        &mut words,
        &mut RowMask::try_new(nrows, &mut non_nulls)?,
        &mut RowMask::try_new(nrows, &mut word_rest)?,
    )?;
    let (non_nulls, word_rest) = (bits(&non_nulls, nrows), bits(&word_rest, nrows));
    for row in 0..nrows {
        let (keep, other) = match (&source.0[row], chosen[row]) {
            (_, false) | (None, true) => (false, false),
            (Some(None), true) => (false, true),
            (Some(Some(string)), true) => (string.starts_with("ab"), false),
        };
        assert_eq!((kept[row], rest[row]), (keep, other), "prefix of row {row}");
        let present = chosen[row] && source.0[row].is_some();
        assert_eq!(
            (non_nulls[row], word_rest[row]),
            (present, other),
            "sort word of row {row}"
        );
        // SAFETY: every word starts initialized.
        let word = unsafe { words[row].assume_init() };
        let expected = match (&source.0[row], chosen[row]) {
            (Some(Some(string)), true) => text::sort_word(string.as_bytes()),
            _ => SENTINEL,
        };
        assert_eq!(word, expected, "sort word of row {row}");
    }
    Ok(())
}

/// Equality and inequality of two columns of text and of bpchar, row by
/// row as a model says: a NULL leaves the rows, a value not in place goes
/// to the rest, two strings are kept by their bytes, a bpchar's without
/// its trailing spaces.
#[test]
fn two_columns_compare_by_their_bytes() -> Result<()> {
    let values: [&[u8]; 6] = [b"", b" ", b"a", b"a ", b"ab", b"b"];
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for a in values {
        for b in values {
            left.push(Some(Some(a.to_vec())));
            right.push(Some(Some(b.to_vec())));
        }
    }
    // NULL and values not in place on either side, and both at once.
    let a = || Some(Some(b"a".to_vec()));
    for (l, r) in [
        (None, a()),
        (a(), None),
        (Some(None), a()),
        (a(), Some(None)),
        (Some(None), None),
    ] {
        left.push(l);
        right.push(r);
    }
    let nrows = left.len();
    let (left, right) = (Bpchars(left), Bpchars(right));
    let mut selected = selected(nrows);
    // Every row of a NULL or a value not in place is selected.
    for row in nrows - 5..nrows {
        selected[row / 64] |= 1 << (row % 64);
    }
    let chosen = bits(&selected, nrows);
    for bpchar in [false, true] {
        for equal in [true, false] {
            let mut kept = selected.clone();
            let mut rest = vec![0_u64; kept.len()];
            text::compare(
                equal,
                bpchar,
                &left,
                &right,
                &mut RowMask::try_new(nrows, &mut kept)?,
                &mut RowMask::try_new(nrows, &mut rest)?,
            )?;
            let (kept, rest) = (bits(&kept, nrows), bits(&rest, nrows));
            let trim = |bytes: &[u8]| -> Vec<u8> {
                let mut bytes = bytes.to_vec();
                while bpchar && bytes.last() == Some(&b' ') {
                    bytes.pop();
                }
                bytes
            };
            for row in 0..nrows {
                let expected = match (&left.0[row], &right.0[row]) {
                    _ if !chosen[row] => (false, false),
                    (None, _) | (_, None) => (false, false),
                    (Some(Some(a)), Some(Some(b))) => ((trim(a) == trim(b)) == equal, false),
                    _ => (false, true),
                };
                assert_eq!(
                    (kept[row], rest[row]),
                    expected,
                    "bpchar {bpchar}, equal {equal}, row {row}"
                );
            }
        }
    }
    Ok(())
}

/// A substring of no characters is a piece like any other, also of a
/// value not in place, which goes to the rest; one of a negative length
/// fails the call at the first row without NULL, even one not in place,
/// with PostgreSQL's text.
#[test]
fn only_a_negative_substring_length_fails() -> Result<()> {
    let nrows = 200;
    let source = Rows::new(nrows);
    let selected = selected(nrows);
    // The rows left to the rest, or the error.
    let run = |piece: Piece, rows: &[u64]| -> Result<Vec<bool>> {
        let mut starts = vec![MaybeUninit::new(-1); nrows];
        let mut lengths = vec![MaybeUninit::new(-1); nrows];
        let mut non_nulls = vec![0_u64; rows.len()];
        let mut rest = vec![0_u64; rows.len()];
        text::pieces(
            piece,
            Chars::Utf8,
            &source,
            RowMaskView::try_new(nrows, rows)?,
            &mut Bounds {
                starts: &mut starts,
                lengths: &mut lengths,
                non_nulls: RowMask::try_new(nrows, &mut non_nulls)?,
                rest: RowMask::try_new(nrows, &mut rest)?,
            },
        )?;
        Ok(bits(&rest, nrows))
    };
    assert_eq!(
        run(
            Piece::Substring {
                start: 1,
                length: Some(0),
            },
            &selected,
        )?,
        (0..nrows)
            .map(|row| row % 5 != 2 && row % 7 != 3 && row % 11 == 5)
            .collect::<Vec<_>>()
    );
    // Row 5 holds a value not in place, and is the only row selected.
    let mut only_other = vec![0_u64; selected.len()];
    only_other[0] = 1 << 5;
    let error = run(
        Piece::Substring {
            start: 1,
            length: Some(-1),
        },
        &only_other,
    )
    .unwrap_err();
    assert_eq!(
        error.downcast_ref::<text::TextError>(),
        Some(&text::TextError::NegativeSubstringLength)
    );
    assert_eq!(error.to_string(), "negative substring length not allowed");
    Ok(())
}

/// A piece past the searchers made once a pattern is found where its
/// first byte is: a later byte that matches the rest of the piece is no
/// match.
#[test]
fn a_piece_past_the_searchers_is_found_where_it_begins() {
    let pattern = b"%a%a%a%a%ab%";
    let like = Like::parse(pattern).unwrap();
    for string in [&b"aaaaxbaz"[..], b"aaaaxbab", b"aaaab", b"aaaaab"] {
        assert_eq!(
            like.matches(string),
            like_reference(pattern, string),
            "{}",
            String::from_utf8_lossy(string)
        );
    }
}
