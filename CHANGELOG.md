# Changelog

## [Unreleased]


## [2.0.0 Beta 2] - 2026-12-09

First release of the `bemtvi-ropey` fork.  The library name is still `ropey`.

### Features

- Added `Extend` implementation to `RopeBuilder`.

### Bug fixes

- `Lines::prev()` after `lines_at()` returned an empty line when the line started on a chunk boundary.
- Cloning a rope and then editing it could leave parts of the tree permanently unbalanced.
- Converting a disconnected-slice `Rope` to a `RopeSlice` exposed the whole underlying text, which also broke `Rope`/`RopeSlice` equality for such ropes.
- Converting a `&RopeSlice` backed by a `&str` to `Option<&str>` or `Cow<str>` panicked.
- `chunk(len())` on a slice returned an empty chunk when the slice ended on a chunk boundary.
- Range bounds of `usize::MAX` overflowed in `try_slice()` and `try_remove()`.
- `*_at()` iterator constructors could overflow in debug builds instead of panicking with an out-of-bounds error.
- `Rope::from_reader()` now retries interrupted reads and fails immediately on invalid UTF-8.
- Fixed panics in `try_slice()` on `Rope` and `RopeSlice`, and missing bounds checks in several iterator and cursor constructors (from upstream).
- Fixed corner-case bugs related to split CRLF pairs, and an off-by-one in the compile-time max text size check (from upstream).

### Performance

- Faster `line()`/`get_line()`, `Lines` iteration, small removals, and iterator creation on single-chunk text.
- Equality checks short-circuit on shared tree data (e.g. comparing a rope with its clone).
- Empty insertions/removals no longer do any tree work.
- Converting `RopeSlice`s to `Rope`s is more efficient (from upstream).

## [2.0.0 Beta 1] - 2025-08-03

### Features

- Added `CharIndices` iterator.
- Added some additional non-panicking method variants.

### Other

- Renamed `LineType::All` to `LineType::Unicode`.
- Moved esoteric functionality to `extra::esoterica` submodule.


## [2.0.0 alpha 3] - 2025-06-01

### Features

- Added function to check if two ropes are instances of each other.
- `RopeSlice`s can now be directly constructed from `&str` slices.
- "Owning slices" can now be edited, which implicitly converts them to normal ropes.

### Other

- Move esoteric functionality to new `extra` module.
- Improved error reporting.
- Misc documentation improvements.
- Misc bug fixes.


## [2.0.0 alpha 2] - 2024-10-21

- Fixed `chunks_at()`.


## [2.0.0 alpha 1] - 2024-10-20

- Major rewrite of Ropey, with new APIs designed based on what we've learned from years of using Ropey 1.x.

### Main changes from Ropey 1.x

- **Indexing is now byte based** rather than char based.  For example, text insertion, text removal, and slicing are all done with byte indices now.  Even fetching chars is now done by byte index.  If you still want or need to work in terms of char indices, you can do so by using the index conversion functions to convert between byte and char indices as needed.
- **The index conversion functions are now byte-to-metric and metric-to-byte** rather than metricA-to-metricB.  The latter can still be accomplished by using byte indices as an intermediate.
- **The chunk fetching API's have been stripped down.**  For example, there are no longer `chunk_at_line()`, etc. functions for fetching chunks based on arbitrary indexing metrics, instead being replaced by just `chunk_at()` which fetches using only byte indices.  Fetching based on arbitrary metrics can still be accomplished by combining `chunk_at()` with the index conversion functions.
- **All indexing metrics other than byte index are now behind feature flags**, and can be enabled or disabled individually as desired.  Of those, only LF-CR lines are enabled by default.  Notably, this means that the char indexing metric is not enabled by default.
- **The line metric feature flags are now properly additive,** and multiple line indexing metrics can be tracked simultaneously.  Because of this, all line-based APIs now take a `LineType` parameter that specifies which of the available metrics to use.


[Unreleased]: https://github.com/bemtvi/ropey/compare/v2.0.0-beta.2...HEAD
[2.0.0 beta 2]: https://github.com/bemtvi/ropey/compare/v2.0.0-beta.1...v2.0.0-beta.2
[2.0.0 beta 1]: https://github.com/cessen/ropey/compare/v2.0.0-alpha.3...v2.0.0-beta.1
[2.0.0 alpha 3]: https://github.com/cessen/ropey/compare/v2.0.0-alpha.2...v2.0.0-alpha.3
[2.0.0 alpha 2]: https://github.com/cessen/ropey/compare/v2.0.0-alpha.1...v2.0.0-alpha.2
[2.0.0 alpha 1]: https://github.com/cessen/ropey/releases/tag/v2.0.0-alpha.1
