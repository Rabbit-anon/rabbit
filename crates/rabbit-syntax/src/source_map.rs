//! Source byte-offset and LSP position mapping.
//!
//! Parser and compiler spans use UTF-8 byte offsets. This module converts those
//! ranges to and from zero-based LSP lines and UTF-16 code-unit columns.

use crate::SourceSpan;

/// A zero-based LSP position (line and UTF-16 code units).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourcePosition {
    pub line: u32,
    pub character: u32,
}

/// Maps source byte offsets to and from LSP positions.
#[derive(Debug, Clone)]
pub struct SourceMap<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
}

impl<'a> SourceMap<'a> {
    pub fn new(source: &'a str) -> Self {
        let mut line_starts = vec![0];
        let bytes = source.as_bytes();
        let mut index = 0;
        while index < bytes.len() {
            match bytes[index] {
                b'\r' if bytes.get(index + 1) == Some(&b'\n') => {
                    index += 2;
                    line_starts.push(index);
                }
                b'\r' | b'\n' => {
                    index += 1;
                    line_starts.push(index);
                }
                _ => index += 1,
            }
        }
        Self {
            source,
            line_starts,
        }
    }

    pub fn source_len(&self) -> usize {
        self.source.len()
    }

    /// Convert a UTF-8 byte offset to a zero-based LSP position.
    /// Offsets inside a multi-byte UTF-8 character are rounded down to its start.
    pub fn position_at(&self, offset: usize) -> SourcePosition {
        let offset = self.floor_char_boundary(offset.min(self.source.len()));
        let line_index = self.line_starts.partition_point(|start| *start <= offset) - 1;
        let line_start = self.line_starts[line_index];
        // CRLF is one line break. Offsets on either byte of the newline map
        // to the content end of the preceding line, never a phantom CR column.
        let offset = offset.min(self.line_end(line_start));
        let character = u32::try_from(self.source[line_start..offset].encode_utf16().count())
            .unwrap_or(u32::MAX);
        SourcePosition {
            line: u32::try_from(line_index).unwrap_or(u32::MAX),
            character,
        }
    }

    /// Convert a zero-based LSP position to a UTF-8 byte offset.
    /// Positions beyond the line are clamped to the line's content end.
    /// A position inside a surrogate pair is rounded down to that character's start.
    pub fn offset_at(&self, position: SourcePosition) -> usize {
        let Some(&line_start) = self.line_starts.get(position.line as usize) else {
            return self.source.len();
        };
        let line_end = self.line_end(line_start);
        let line = &self.source[line_start..line_end];
        let mut units = 0u32;
        for (byte_index, ch) in line.char_indices() {
            if units >= position.character {
                return line_start + byte_index;
            }
            let width = ch.len_utf16() as u32;
            if position.character - units < width {
                return line_start + byte_index;
            }
            units = units.saturating_add(width);
        }
        line_end
    }

    /// Convert a half-open byte span to an LSP start/end position pair.
    pub fn range(&self, span: SourceSpan) -> (SourcePosition, SourcePosition) {
        (
            self.position_at(span.start_byte),
            self.position_at(span.end_byte),
        )
    }

    fn line_end(&self, line_start: usize) -> usize {
        self.source.as_bytes()[line_start..]
            .iter()
            .position(|byte| matches!(byte, b'\r' | b'\n'))
            .map_or(self.source.len(), |relative| line_start + relative)
    }

    fn floor_char_boundary(&self, mut offset: usize) -> usize {
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, Expr, Statement};

    #[test]
    fn maps_ascii_offsets_and_positions() {
        let map = SourceMap::new("alpha\nbeta");
        assert_eq!(
            map.position_at(0),
            SourcePosition {
                line: 0,
                character: 0
            }
        );
        assert_eq!(
            map.position_at(5),
            SourcePosition {
                line: 0,
                character: 5
            }
        );
        assert_eq!(
            map.position_at(6),
            SourcePosition {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 1,
                character: 2
            }),
            8
        );
    }

    #[test]
    fn uses_utf16_code_units_for_non_bmp_characters() {
        let source = "a😀b";
        let map = SourceMap::new(source);
        assert_eq!(
            map.position_at(5),
            SourcePosition {
                line: 0,
                character: 3
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 0,
                character: 3
            }),
            5
        );
        // A UTF-16 column inside the emoji's surrogate pair maps to its start.
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 0,
                character: 2
            }),
            1
        );
    }

    #[test]
    fn handles_crlf_and_trailing_empty_lines() {
        let map = SourceMap::new("one\r\ntwo\n");
        assert_eq!(
            map.position_at(5),
            SourcePosition {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 0,
                character: 99
            }),
            3
        );
        assert_eq!(
            map.position_at(9),
            SourcePosition {
                line: 2,
                character: 0
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 2,
                character: 0
            }),
            9
        );
    }

    #[test]
    fn clamps_out_of_range_offsets_and_lines() {
        let map = SourceMap::new("abc");
        assert_eq!(
            map.position_at(usize::MAX),
            SourcePosition {
                line: 0,
                character: 3
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 50,
                character: 0
            }),
            3
        );
    }

    #[test]
    fn handles_standalone_carriage_return_line_endings() {
        let map = SourceMap::new("one\rtwo\r");
        assert_eq!(
            map.position_at(3),
            SourcePosition {
                line: 0,
                character: 3
            }
        );
        assert_eq!(
            map.position_at(4),
            SourcePosition {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 0,
                character: 99
            }),
            3
        );
        assert_eq!(
            map.position_at(8),
            SourcePosition {
                line: 2,
                character: 0
            }
        );
        assert_eq!(
            map.offset_at(SourcePosition {
                line: 2,
                character: 0
            }),
            8
        );
    }

    #[test]
    fn maps_both_bytes_of_crlf_to_the_previous_line_content_end() {
        let map = SourceMap::new("one\r\ntwo");
        let end_of_first_line = SourcePosition {
            line: 0,
            character: 3,
        };
        assert_eq!(map.position_at(3), end_of_first_line);
        assert_eq!(map.position_at(4), end_of_first_line);
        assert_eq!(
            map.position_at(5),
            SourcePosition {
                line: 1,
                character: 0
            }
        );
        assert_eq!(map.offset_at(end_of_first_line), 3);
    }

    #[test]
    fn maps_spanned_ast_ranges_to_lsp_positions_after_crlf() {
        let source = "genesis 1;\r\nsprout main() { echo(42); }";
        let program = parse(source).unwrap();
        let Statement::Output(expression) = program.statements[0].unspanned() else {
            panic!("expected output statement");
        };
        let Expr::Located { span, .. } = expression else {
            panic!("expected a source-located expression");
        };
        let map = SourceMap::new(source);
        let (start, end) = map.range(*span);
        assert_eq!(&source[span.start_byte..span.end_byte], "42");
        assert_eq!(start.line, 1);
        assert_eq!(end.line, 1);
        assert_eq!(end.character - start.character, 2);
    }

    #[test]
    fn converts_unicode_parser_diagnostic_span_to_utf16_lsp_range() {
        let source = "sprout main() { echo(1); }\r\n😀";
        let error = parse(source).unwrap_err();
        let map = SourceMap::new(source);
        let (start, end) = map.range(error.span);
        assert_eq!(error.span.end_byte - error.span.start_byte, 4);
        assert_eq!(
            start,
            SourcePosition {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            end,
            SourcePosition {
                line: 1,
                character: 2
            }
        );
    }

    #[test]
    fn maps_astral_unicode_prefix_to_two_utf16_columns() {
        let source = "😀problem";
        let map = SourceMap::new(source);
        let span = SourceSpan::new(4, 11);
        assert_eq!(
            map.range(span),
            (
                SourcePosition {
                    line: 0,
                    character: 2
                },
                SourcePosition {
                    line: 0,
                    character: 9
                },
            )
        );
    }

    #[test]
    fn maps_half_open_spans() {
        let map = SourceMap::new("abc");
        let span = SourceSpan::new(1, 3);
        assert_eq!(
            map.range(span),
            (
                SourcePosition {
                    line: 0,
                    character: 1
                },
                SourcePosition {
                    line: 0,
                    character: 3
                },
            )
        );
    }
}
