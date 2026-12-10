use trust_syntax::parser::{parse, Parse};
use trust_syntax::syntax::{SyntaxKind, SyntaxNode};

fn parse_lossless(source: &str) -> Parse {
    let parsed = parse(source);
    let syntax = parsed.syntax();
    assert_eq!(syntax.text().to_string(), source);
    for token in syntax
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
    {
        let range = token.text_range();
        let start = u32::from(range.start()) as usize;
        let end = u32::from(range.end()) as usize;
        assert_eq!(&source[start..end], token.text());
    }
    parsed
}

fn child(parent: &SyntaxNode, kind: SyntaxKind) -> SyntaxNode {
    parent
        .children()
        .find(|node| node.kind() == kind)
        .unwrap_or_else(|| panic!("missing {kind:?} in {parent:?}"))
}

fn name(node: &SyntaxNode) -> String {
    child(node, SyntaxKind::Name)
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.kind() == SyntaxKind::Ident)
        .expect("declaration name")
        .text()
        .to_string()
}

fn actions(parent: &SyntaxNode) -> Vec<SyntaxNode> {
    parent
        .children()
        .filter(|node| node.kind() == SyntaxKind::Action)
        .collect()
}

#[test]
fn program_actions_without_end_action_remain_siblings() {
    let source = "PROGRAM Controller\n\
                  ACTION StartMotor\n    enabled := TRUE;\n\
                  ACTION StopMotor\n    enabled := FALSE;\n";
    let parsed = parse_lossless(source);
    let program = child(&parsed.syntax(), SyntaxKind::Program);
    let statements = child(&program, SyntaxKind::StmtList);
    let actions = actions(&statements);

    assert_eq!(
        actions.iter().map(name).collect::<Vec<_>>(),
        ["StartMotor", "StopMotor"]
    );
    assert!(actions[0].text_range().end() <= actions[1].text_range().start());
    assert_eq!(
        parsed
            .errors()
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>(),
        [
            "expected END_ACTION",
            "expected END_ACTION",
            "expected END_PROGRAM"
        ]
    );
}

#[test]
fn function_block_actions_without_end_action_remain_siblings() {
    let source = "FUNCTION_BLOCK Motor\n\
                  ACTION StartMotor\n    enabled := TRUE;\n\
                  ACTION StopMotor\n    enabled := FALSE;\n";
    let parsed = parse_lossless(source);
    let function_block = child(&parsed.syntax(), SyntaxKind::FunctionBlock);
    let actions = actions(&function_block);

    assert_eq!(
        actions.iter().map(name).collect::<Vec<_>>(),
        ["StartMotor", "StopMotor"]
    );
    assert!(actions[0].text_range().end() <= actions[1].text_range().start());
    assert_eq!(
        parsed
            .errors()
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>(),
        [
            "expected END_ACTION",
            "expected END_ACTION",
            "expected END_FUNCTION_BLOCK"
        ]
    );
}

#[test]
fn method_without_end_method_leaves_following_action_in_function_block() {
    let source = "FUNCTION_BLOCK Motor\n\
                  METHOD StartMotor\n    enabled := TRUE;\n\
                  ACTION StopMotor\n    enabled := FALSE;\n";
    let parsed = parse_lossless(source);
    let function_block = child(&parsed.syntax(), SyntaxKind::FunctionBlock);
    let members = function_block
        .children()
        .filter(|node| matches!(node.kind(), SyntaxKind::Method | SyntaxKind::Action))
        .collect::<Vec<_>>();

    assert_eq!(
        members.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        [SyntaxKind::Method, SyntaxKind::Action]
    );
    assert_eq!(
        members.iter().map(name).collect::<Vec<_>>(),
        ["StartMotor", "StopMotor"]
    );
    assert!(members[0].text_range().end() <= members[1].text_range().start());
    assert_eq!(
        parsed
            .errors()
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>(),
        ["expected END_ACTION", "expected END_FUNCTION_BLOCK"]
    );
}

#[test]
fn unfinished_control_flow_reports_its_end_and_preserves_following_action() {
    for (body, diagnostic) in [
        ("IF enabled THEN\n    speed := 1;\n", "expected END_IF"),
        ("CASE mode OF\n    0: speed := 0;\n", "expected END_CASE"),
    ] {
        let source = format!(
            "PROGRAM Controller\nACTION RunMotor\n{body}\
             ACTION StopMotor\n    speed := 0;\nEND_ACTION\nEND_PROGRAM\n"
        );
        let parsed = parse_lossless(&source);
        let program = child(&parsed.syntax(), SyntaxKind::Program);
        let statements = child(&program, SyntaxKind::StmtList);
        let actions = actions(&statements);

        assert_eq!(
            actions.iter().map(name).collect::<Vec<_>>(),
            ["RunMotor", "StopMotor"]
        );
        assert!(actions[0].text_range().end() <= actions[1].text_range().start());
        assert_eq!(
            parsed
                .errors()
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>(),
            [diagnostic, "expected END_ACTION"]
        );
    }
}

#[test]
fn missing_pou_ends_preserve_next_root_declarations_and_header_offsets() {
    let source = "PROGRAM First\n    count := 1;\n\
                  PROGRAM Second\n    count := 2;\n\
                  FUNCTION_BLOCK Motor\n    enabled := TRUE;\n";
    let parsed = parse_lossless(source);
    let declarations = parsed.syntax().children().collect::<Vec<_>>();

    assert_eq!(
        declarations
            .iter()
            .map(SyntaxNode::kind)
            .collect::<Vec<_>>(),
        [
            SyntaxKind::Program,
            SyntaxKind::Program,
            SyntaxKind::FunctionBlock
        ]
    );
    assert_eq!(
        declarations.iter().map(name).collect::<Vec<_>>(),
        ["First", "Second", "Motor"]
    );
    for (declaration, header) in
        declarations
            .iter()
            .zip(["PROGRAM First", "PROGRAM Second", "FUNCTION_BLOCK Motor"])
    {
        let keyword = declaration.first_token().expect("POU header");
        assert_eq!(
            u32::from(keyword.text_range().start()) as usize,
            source.find(header).expect("source header")
        );
    }
    for pair in declarations.windows(2) {
        assert!(pair[0].text_range().end() <= pair[1].text_range().start());
    }
    assert_eq!(
        parsed
            .errors()
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>(),
        [
            "expected END_PROGRAM",
            "expected END_PROGRAM",
            "expected END_FUNCTION_BLOCK"
        ]
    );
}

#[test]
fn pou_at_eof_keeps_original_text_and_missing_end_diagnostic() {
    for (source, kind, expected_name, diagnostic) in [
        (
            "PROGRAM Main\nVAR\n    count : INT;\nEND_VAR\ncount := 1;\n",
            SyntaxKind::Program,
            "Main",
            "expected END_PROGRAM",
        ),
        (
            "FUNCTION NextCount : INT\nNextCount := 1;\n",
            SyntaxKind::Function,
            "NextCount",
            "expected END_FUNCTION",
        ),
        (
            "FUNCTION_BLOCK Motor\nVAR\n    enabled : BOOL;\nEND_VAR\nenabled := TRUE;\n",
            SyntaxKind::FunctionBlock,
            "Motor",
            "expected END_FUNCTION_BLOCK",
        ),
    ] {
        let parsed = parse_lossless(source);
        let declarations = parsed.syntax().children().collect::<Vec<_>>();
        assert_eq!(declarations.len(), 1);
        assert_eq!(declarations[0].kind(), kind);
        assert_eq!(name(&declarations[0]), expected_name);
        assert_eq!(parsed.errors().len(), 1);
        assert_eq!(parsed.errors()[0].message, diagnostic);
    }
}

#[test]
fn terminated_program_actions_still_parse_without_errors() {
    let source = "PROGRAM Controller\r\n\
                  (* Команды привода 🛠 *)\r\n\
                  ACTION StartMotor\r\n    enabled := TRUE;\r\nEND_ACTION\r\n\
                  ACTION StopMotor\r\n    enabled := FALSE;\r\nEND_ACTION\r\n\
                  END_PROGRAM\r\n";
    let parsed = parse_lossless(source);
    let program = child(&parsed.syntax(), SyntaxKind::Program);
    let statements = child(&program, SyntaxKind::StmtList);

    assert!(parsed.ok(), "{:?}", parsed.errors());
    assert_eq!(
        actions(&statements).iter().map(name).collect::<Vec<_>>(),
        ["StartMotor", "StopMotor"]
    );
}
