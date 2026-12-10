use super::{offset_to_position, position_to_offset, PositionIndex};
use tower_lsp::lsp_types::{Position, Range};

fn assert_legacy_positions(source: &str) {
    let index = PositionIndex::new(source);
    for offset in 0..=source.len() as u32 + 3 {
        assert_eq!(
            index.offset_to_position(offset),
            offset_to_position(source, offset),
            "offset {offset} in {source:?}"
        );
    }
    assert_eq!(
        index.offset_to_position(u32::MAX),
        offset_to_position(source, u32::MAX)
    );
    for line in 0..=source.lines().count() as u32 + 2 {
        assert_eq!(index.line(line), source.lines().nth(line as usize));
        for character in (0..=source.chars().count() as u32 + 2).chain([u32::MAX]) {
            let position = Position::new(line, character);
            assert_eq!(
                index.position_to_offset(position),
                position_to_offset(source, position),
                "position {position:?} in {source:?}"
            );
        }
    }
    assert_eq!(index.position_to_offset(Position::new(u32::MAX, 0)), None);
}

#[test]
fn indexed_positions_preserve_unicode_scalar_crlf_and_offset_clamping() {
    for source in [
        "",
        "\n",
        "\r",
        "\r\n",
        "\n\n",
        "a\r\nb\rc\n",
        "alpha\nbeta",
        "(* Насос 😀 *)\r\nvalue := '漢字';\r\n",
        "aé😀\r\nb🛠e\u{301}\n終\r",
    ] {
        assert_legacy_positions(source);
    }
}

#[test]
fn indexed_positions_preserve_ranges_and_line_text() {
    let source = "(* 😀 *)\r\nпеременная == '漢字';\nlast\r";
    let index = PositionIndex::new(source);
    let positions = (0..=source.len() as u32)
        .map(|offset| offset_to_position(source, offset))
        .collect::<Vec<_>>();
    for start in &positions {
        for end in &positions {
            let start_offset = position_to_offset(source, *start).unwrap() as usize;
            let end_offset = position_to_offset(source, *end).unwrap() as usize;
            let expected = (start_offset < end_offset).then(|| &source[start_offset..end_offset]);
            assert_eq!(index.range_text(Range::new(*start, *end)), expected);
        }
    }
}

#[test]
fn indexed_positions_remain_equivalent_across_many_diagnostic_lines() {
    let source = (0..128)
        .map(|line| format!("(* строка {line} 🛠 *) value_{line} := {line};\r\n"))
        .collect::<String>();
    let index = PositionIndex::new(&source);
    for (offset, _) in source.char_indices() {
        let expected = offset_to_position(&source, offset as u32);
        assert_eq!(index.offset_to_position(offset as u32), expected);
        assert_eq!(index.position_to_offset(expected), Some(offset as u32));
    }
}
