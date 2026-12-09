//! Randomized tests of line-based APIs (the `Lines` iterator and `line()`)
//! for every enabled `LineType`, checked against a naive reference
//! implementation operating on plain strings.
//!
//! Ropes are built in several ways, including with forced leaf boundaries,
//! so that line breaks land at and around chunk boundaries, and slices are
//! taken at arbitrary char boundaries, including ones that split CRLF pairs.

#![cfg(not(miri))]
#![cfg(any(
    feature = "metric_lines_lf",
    feature = "metric_lines_lf_cr",
    feature = "metric_lines_unicode"
))]

use ropey::{LineType, Rope, RopeBuilder, RopeSlice};

/// Max bytes in a forced leaf.  This needs to fit within the smallest leaf
/// size Ropey is ever configured with (see `__dev__small_chunks`).
const MAX_FORCED_LEAF: usize = 15;

/// Pieces that random text is built from.  Heavy on line breaks of every
/// kind, plus multi-byte chars so that char boundaries matter.
const ATOMS: &[&str] = &[
    "a", "b", "xyz", "\n", "\n", "\r", "\r", "\r\n", "\r\n", "\u{0B}", "\u{0C}", "\u{85}",
    "\u{2028}", "\u{2029}", "é", "こ", "🐸",
];

#[allow(clippy::vec_init_then_push)]
fn line_types() -> Vec<LineType> {
    #[allow(unused_mut)]
    let mut v = Vec::new();
    #[cfg(feature = "metric_lines_lf")]
    v.push(LineType::LF);
    #[cfg(feature = "metric_lines_lf_cr")]
    v.push(LineType::LF_CR);
    #[cfg(feature = "metric_lines_unicode")]
    v.push(LineType::Unicode);
    v
}

//-------------------------------------------------------------
// Reference implementation.

/// Naive line splitting.  Each returned line includes its line break, and
/// text ending in a line break (or empty text) has a final empty line.
fn ref_lines(text: &str, line_type: LineType) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut line_start = 0;
    let mut iter = text.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        let is_break = match c {
            '\n' => true,
            '\r' => {
                // CR is a break for all line types except LF.  CRLF is a
                // single break.
                #[allow(unreachable_patterns)]
                let cr_is_break = match line_type {
                    #[cfg(feature = "metric_lines_lf")]
                    LineType::LF => false,
                    _ => true,
                };
                if cr_is_break && iter.peek().map(|&(_, c)| c) == Some('\n') {
                    iter.next();
                    lines.push(&text[line_start..(i + 2)]);
                    line_start = i + 2;
                    continue;
                }
                cr_is_break
            }
            '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}' =>
            {
                #[allow(unreachable_patterns)]
                match line_type {
                    #[cfg(feature = "metric_lines_unicode")]
                    LineType::Unicode => true,
                    _ => false,
                }
            }
            _ => false,
        };
        if is_break {
            let end = i + c.len_utf8();
            lines.push(&text[line_start..end]);
            line_start = end;
        }
    }
    lines.push(&text[line_start..]);
    lines
}

//-------------------------------------------------------------
// Test data generation.

fn rand_text(rng: &mut fastrand::Rng, max_atoms: usize) -> String {
    let n = rng.usize(0..=max_atoms);
    (0..n).map(|_| ATOMS[rng.usize(0..ATOMS.len())]).collect()
}

/// Splits `text` into leaf-sized chunks at random char boundaries, never
/// splitting a CRLF pair and never producing empty chunks (both of which
/// would violate the rope's invariants).
fn rand_leaf_chunks<'a>(rng: &mut fastrand::Rng, text: &'a str) -> Vec<&'a str> {
    let bytes = text.as_bytes();
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let max_end = (start + MAX_FORCED_LEAF).min(text.len());
        let mut end = start + rng.usize(1..=(max_end - start));
        while end > start
            && (!text.is_char_boundary(end)
                || (end < text.len() && bytes[end - 1] == b'\r' && bytes[end] == b'\n'))
        {
            end -= 1;
        }
        if end == start {
            // Couldn't find a valid split point going backwards, so go
            // forwards instead.
            end = start + 1;
            while !text.is_char_boundary(end)
                || (bytes[end - 1] == b'\r' && bytes.get(end) == Some(&b'\n'))
            {
                end += 1;
            }
        }
        chunks.push(&text[start..end]);
        start = end;
    }
    chunks
}

/// Builds a rope with `text` in a random way.
fn rand_rope(rng: &mut fastrand::Rng, text: &str) -> Rope {
    match rng.usize(0..3) {
        0 => Rope::from_str(text),
        1 => {
            let mut builder = RopeBuilder::new();
            for chunk in rand_leaf_chunks(rng, text) {
                builder._append_chunk_as_leaf(chunk);
            }
            builder.finish()
        }
        _ => {
            // Build via edits: insert random-sized pieces back-to-front at
            // the start of the rope.  This can split CRLF pairs between
            // insertions, which the rope has to handle.
            let boundaries = char_boundaries(text);
            let mut splits: Vec<usize> = (0..rng.usize(0..8))
                .map(|_| boundaries[rng.usize(0..boundaries.len())])
                .collect();
            splits.push(0);
            splits.push(text.len());
            splits.sort_unstable();
            splits.dedup();
            let mut rope = Rope::new();
            for w in splits.windows(2).rev() {
                rope.insert(0, &text[w[0]..w[1]]);
            }
            assert_eq!(rope, text);
            rope
        }
    }
}

fn char_boundaries(text: &str) -> Vec<usize> {
    let mut v: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    v.push(text.len());
    v
}

//-------------------------------------------------------------
// Checks.

/// Checks all of the line-based APIs of `slice` against the reference
/// implementation, where `text` is the expected contents of `slice`.
fn check_lines(slice: RopeSlice, text: &str, rng: &mut fastrand::Rng, ctx: &str) {
    for line_type in line_types() {
        let expected = ref_lines(text, line_type);
        let n = expected.len();
        let ctx = format!("{} {:?}", ctx, line_type);

        assert_eq!(slice.len_lines(line_type), n, "len_lines: {}", ctx);

        // `line()` and `get_line()`.
        for (i, line) in expected.iter().enumerate() {
            assert_eq!(slice.line(i, line_type), *line, "line({}): {}", i, ctx);
        }
        assert!(
            slice.get_line(n, line_type).is_none(),
            "get_line(len): {}",
            ctx
        );

        // Forward iteration.
        let lines: Vec<_> = slice.lines(line_type).collect();
        assert_eq!(lines, expected, "lines(): {}", ctx);

        for k in 0..=n {
            // Forward from `k`.
            let mut iter = slice.lines_at(k, line_type);
            assert_eq!(iter.size_hint(), (n - k, Some(n - k)), "size_hint: {}", ctx);
            let fwd: Vec<_> = iter.by_ref().collect();
            assert_eq!(fwd, expected[k..], "lines_at({}) forward: {}", k, ctx);

            // Backward from `k`, via both `prev()` and `reversed()`.
            let mut iter = slice.lines_at(k, line_type);
            let mut bwd = Vec::new();
            while let Some(line) = iter.prev() {
                bwd.push(line);
            }
            bwd.reverse();
            assert_eq!(bwd, expected[..k], "lines_at({}) prev: {}", k, ctx);

            let iter = slice.lines_at(k, line_type).reversed();
            assert_eq!(
                iter.size_hint(),
                (k, Some(k)),
                "reversed size_hint: {}",
                ctx
            );
            let mut bwd: Vec<_> = iter.collect();
            bwd.reverse();
            assert_eq!(bwd, expected[..k], "lines_at({}) reversed: {}", k, ctx);
        }

        // Random walk mixing `next()` and `prev()`.
        let mut pos = rng.usize(0..=n);
        let mut iter = slice.lines_at(pos, line_type);
        for _ in 0..(n * 3 + 4) {
            if rng.bool() {
                let line = iter.next();
                if pos < n {
                    assert_eq!(
                        line.unwrap(),
                        expected[pos],
                        "walk next at {}: {}",
                        pos,
                        ctx
                    );
                    pos += 1;
                } else {
                    assert!(line.is_none(), "walk next at end: {}", ctx);
                }
            } else {
                let line = iter.prev();
                if pos > 0 {
                    pos -= 1;
                    assert_eq!(
                        line.unwrap(),
                        expected[pos],
                        "walk prev at {}: {}",
                        pos,
                        ctx
                    );
                } else {
                    assert!(line.is_none(), "walk prev at start: {}", ctx);
                }
            }
            assert_eq!(
                iter.size_hint(),
                (n - pos, Some(n - pos)),
                "walk size_hint: {}",
                ctx
            );
        }

        // Lines yielded by the iterator should behave like the equivalent
        // `&str`-backed slices.
        for line in slice.lines(line_type) {
            let s = line.to_string();
            assert_eq!(
                line.len_lines(line_type),
                ref_lines(&s, line_type).len(),
                "{}",
                ctx
            );
        }
    }
}

/// Runs `check_lines()` on the full rope and on slices of it (and slices of
/// those slices), plus on the equivalent `&str`-backed slices.
fn check_rope(rope: &Rope, text: &str, rng: &mut fastrand::Rng, exhaustive: bool, ctx: &str) {
    rope.assert_invariants();
    assert_eq!(*rope, text);
    check_lines(rope.slice(..), text, rng, ctx);
    check_lines(RopeSlice::from(text), text, rng, ctx);

    let boundaries = char_boundaries(text);
    let ranges: Vec<(usize, usize)> = if exhaustive {
        let mut v = Vec::new();
        for (i, &start) in boundaries.iter().enumerate() {
            for &end in &boundaries[i..] {
                v.push((start, end));
            }
        }
        v
    } else {
        (0..20)
            .map(|_| {
                let a = boundaries[rng.usize(0..boundaries.len())];
                let b = boundaries[rng.usize(0..boundaries.len())];
                (a.min(b), a.max(b))
            })
            .collect()
    };

    for (start, end) in ranges {
        let ctx = format!("{} slice {}..{} of {:?}", ctx, start, end, text);
        let slice = rope.slice(start..end);
        let sub_text = &text[start..end];
        check_lines(slice, sub_text, rng, &ctx);
        check_lines(RopeSlice::from(sub_text), sub_text, rng, &ctx);

        // Slice of the slice.
        let sub_boundaries = char_boundaries(sub_text);
        let a = sub_boundaries[rng.usize(0..sub_boundaries.len())];
        let b = sub_boundaries[rng.usize(0..sub_boundaries.len())];
        let (a, b) = (a.min(b), a.max(b));
        check_lines(slice.slice(a..b), &sub_text[a..b], rng, &ctx);
    }
}

//-------------------------------------------------------------
// Tests.

#[test]
fn lines_ref_impl_sanity() {
    for line_type in line_types() {
        assert_eq!(ref_lines("", line_type), [""]);
        assert_eq!(ref_lines("a\nb", line_type), ["a\n", "b"]);
        assert_eq!(ref_lines("a\n", line_type), ["a\n", ""]);
    }
    #[cfg(feature = "metric_lines_lf")]
    assert_eq!(ref_lines("a\r\nb\rc", LineType::LF), ["a\r\n", "b\rc"]);
    #[cfg(feature = "metric_lines_lf_cr")]
    assert_eq!(
        ref_lines("a\r\nb\rc\u{2028}", LineType::LF_CR),
        ["a\r\n", "b\r", "c\u{2028}"]
    );
    #[cfg(feature = "metric_lines_unicode")]
    assert_eq!(
        ref_lines("a\r\nb\rc\u{2028}", LineType::Unicode),
        ["a\r\n", "b\r", "c\u{2028}", ""]
    );
}

#[test]
fn lines_hand_picked_leaf_boundaries() {
    // Line breaks right at, before, and after leaf boundaries.
    let chunkings: &[&[&str]] = &[
        &["ab\n", "cd\n", "ef"],
        &["ab\n", "cd\n", "ef\n"],
        &["\n", "\n", "\n", "a"],
        &["ab", "\ncd", "\r\n", "e\r", "f\n", "g"],
        &["a\r\n", "\r\n", "b", "c\n", "d\r\n", "\n"],
        &["\r", "a\r", "\u{2028}", "\u{85}b", "\u{0B}\u{0C}"],
    ];
    let mut rng = fastrand::Rng::with_seed(1);
    for chunks in chunkings {
        let mut builder = RopeBuilder::new();
        for chunk in chunks.iter() {
            builder._append_chunk_as_leaf(chunk);
        }
        let rope = builder.finish();
        let text = chunks.concat();
        check_rope(&rope, &text, &mut rng, true, &format!("{:?}", chunks));
    }
}

#[test]
fn lines_random_small_exhaustive_slices() {
    let mut rng = fastrand::Rng::with_seed(2);
    for i in 0..150 {
        let text = rand_text(&mut rng, 12);
        let rope = rand_rope(&mut rng, &text);
        check_rope(&rope, &text, &mut rng, true, &format!("iter {}", i));
    }
}

#[test]
fn lines_random_large() {
    let mut rng = fastrand::Rng::with_seed(3);
    for i in 0..30 {
        let text = rand_text(&mut rng, 400);
        let rope = rand_rope(&mut rng, &text);
        check_rope(&rope, &text, &mut rng, false, &format!("iter {}", i));
    }
}

#[test]
fn lines_after_edits() {
    let mut rng = fastrand::Rng::with_seed(4);
    for i in 0..20 {
        let mut text = rand_text(&mut rng, 100);
        let mut rope = rand_rope(&mut rng, &text);
        let mut snapshots = Vec::new();
        for j in 0..15 {
            // Random insertion or removal, favoring line break heavy text to
            // stress CRLF seams.
            if rng.bool() || text.is_empty() {
                let boundaries = char_boundaries(&text);
                let idx = boundaries[rng.usize(0..boundaries.len())];
                let ins = rand_text(&mut rng, 6);
                rope.insert(idx, &ins);
                text.insert_str(idx, &ins);
            } else {
                let boundaries = char_boundaries(&text);
                let a = boundaries[rng.usize(0..boundaries.len())];
                let b = boundaries[rng.usize(0..boundaries.len())];
                let (a, b) = (a.min(b), a.max(b));
                rope.remove(a..b);
                text.replace_range(a..b, "");
            }
            if rng.usize(0..4) == 0 {
                snapshots.push((rope.clone(), text.clone()));
            }
            check_rope(
                &rope,
                &text,
                &mut rng,
                false,
                &format!("iter {} edit {}", i, j),
            );
        }

        // Snapshots should be unaffected by later edits.
        for (snapshot, snapshot_text) in &snapshots {
            check_rope(snapshot, snapshot_text, &mut rng, false, "snapshot");
        }
    }
}
