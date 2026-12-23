use super::*;

fn count(facts: Facts, rule: Rule) -> Counts {
    let mut counts = Counts::default();
    counts.add(facts, 2, rule);
    counts.add(facts, 1, rule);
    assert_eq!(counts.lines(), 3);
    counts
}

#[test]
fn rules_fold_the_same_facts() {
    let docstring = Facts::STRING | Facts::DOC;
    let kinds = |facts, rule: Rule| rule.kind(facts);
    use Kind::{Blank, Code, Comment};
    for (facts, default, region) in [
        (Facts::CODE, Code, Code),
        (Facts::CODE | Facts::COMMENT, Code, Code),
        (Facts::STRING, Code, Code),
        (Facts::COMMENT, Comment, Comment),
        (Facts::COMMENT | Facts::DOC, Comment, Comment),
        (Facts::COMMENT | Facts::BARE, Comment, Comment),
        (docstring, Comment, Code),
        (Facts::BLANK, Blank, Blank),
        (Facts::BLANK | Facts::COMMENT, Blank, Comment),
        (Facts::BLANK | Facts::STRING, Blank, Code),
        (Facts::BLANK | docstring, Blank, Code),
    ] {
        assert_eq!(kinds(facts, Rule::DEFAULT), default, "{facts:?}");
        assert_eq!(kinds(facts, Rule::REGION), region, "{facts:?}");
    }
    assert_eq!(kinds(docstring, Rule::DEFAULT.docstrings(Code)), Code);
    let bare = Rule::DEFAULT.bare_markers_blank(true);
    assert_eq!(kinds(Facts::COMMENT | Facts::BARE, bare), Blank);
    assert_eq!(kinds(Facts::COMMENT, bare), Comment);
}

#[test]
fn subsets_say_where_docs_and_blanks_sit() {
    let of = |facts| count(facts, Rule::DEFAULT);
    let blank = Counts { blanks: 3, ..Counts::default() };
    let docs = Counts { comments: 3, docs: 3, ..Counts::default() };
    assert_eq!(of(Facts::CODE), Counts { code: 3, ..Counts::default() });
    assert_eq!(of(Facts::COMMENT), Counts { comments: 3, ..Counts::default() });
    assert_eq!(of(Facts::COMMENT | Facts::DOC), docs);
    assert_eq!(of(Facts::STRING | Facts::DOC), Counts { docstrings: 3, ..docs });
    assert_eq!(of(Facts::BLANK), blank);
    let in_comment = Counts { blanks_in_comments: 3, ..blank };
    assert_eq!(of(Facts::BLANK | Facts::COMMENT), in_comment);
    assert_eq!(of(Facts::BLANK | Facts::STRING | Facts::DOC), in_comment);
    let in_string = Counts { blanks_in_strings: 3, ..blank };
    assert_eq!(of(Facts::BLANK | Facts::STRING), in_string);
}

#[test]
fn counts_sum_field_by_field() {
    let one = Counts {
        code: 1,
        comments: 2,
        blanks: 3,
        docs: 4,
        docstrings: 7,
        blanks_in_comments: 5,
        blanks_in_strings: 6,
    };
    let two = Counts {
        code: 2,
        comments: 4,
        blanks: 6,
        docs: 8,
        docstrings: 14,
        blanks_in_comments: 10,
        blanks_in_strings: 12,
    };
    assert_eq!([one, one].into_iter().sum::<Counts>(), two);
}
