use cabynotes::{
    document::{Document, Format, LineEnding},
    search::{Direction, Search},
    timestamp,
};
use glib::DateTime;

#[test]
fn utf8_unix_round_trips() {
    let source = "héllo\nこんにちは\n".as_bytes();
    let document = Document::decode(source).unwrap();
    assert_eq!(document.format, Format::default());
    assert_eq!(Document::encode(&document.text, document.format), source);
}

#[test]
fn windows_text_keeps_its_bom_and_line_endings() {
    let source = b"\xef\xbb\xbffirst\r\nsecond\r\n";
    let document = Document::decode(source).unwrap();
    assert_eq!(document.text, "first\nsecond\n");
    assert_eq!(document.format.line_ending, LineEnding::Crlf);
    assert!(document.format.bom);
    assert_eq!(Document::encode(&document.text, document.format), source);
}

#[test]
fn classic_mac_text_round_trips_without_adding_a_final_newline() {
    let source = b"first\rsecond";
    let document = Document::decode(source).unwrap();
    assert_eq!(document.format.line_ending, LineEnding::Cr);
    assert_eq!(Document::encode(&document.text, document.format), source);
}

#[test]
fn mixed_newlines_normalize_to_the_dominant_style_when_saved() {
    let document = Document::decode(b"a\r\nb\nc\r\n").unwrap();
    assert_eq!(document.text, "a\nb\nc\n");
    assert_eq!(
        Document::encode(&document.text, document.format),
        b"a\r\nb\r\nc\r\n"
    );
}

#[test]
fn paste_does_not_duplicate_carriage_returns() {
    let format = Format {
        line_ending: LineEnding::Crlf,
        bom: false,
    };
    assert_eq!(Document::encode("a\r\nb\nc", format), b"a\r\nb\r\nc");
}

#[test]
fn empty_and_bom_only_documents_are_valid() {
    for source in [b"".as_slice(), b"\xef\xbb\xbf"] {
        let document = Document::decode(source).unwrap();
        assert_eq!(document.text, "");
        assert_eq!(Document::encode(&document.text, document.format), source);
    }
}

#[test]
fn rejects_invalid_text_before_it_can_be_saved() {
    assert!(Document::decode(b"\xff\xfe").is_err());
    assert!(Document::decode(b"a\0b").is_err());
}

#[test]
fn find_is_literal_and_case_insensitive_by_default() {
    let search = Search::new("É.*", false).unwrap();
    assert_eq!(
        search.find("é.* Étext", 0..0, Direction::Forward, false),
        Some(0..4)
    );
    let search = Search::new("É.*", true).unwrap();
    assert_eq!(
        search.find("é.* Étext", 0..0, Direction::Forward, false),
        None
    );
}

#[test]
fn forward_find_starts_after_selection_and_can_wrap() {
    let search = Search::new("a", true).unwrap();
    assert_eq!(
        search.find("a a", 0..1, Direction::Forward, false),
        Some(2..3)
    );
    assert_eq!(search.find("a a", 2..3, Direction::Forward, false), None);
    assert_eq!(
        search.find("a a", 2..3, Direction::Forward, true),
        Some(0..1)
    );
}

#[test]
fn backward_find_starts_before_selection_and_can_wrap() {
    let search = Search::new("a", true).unwrap();
    assert_eq!(
        search.find("a a", 2..3, Direction::Backward, false),
        Some(0..1)
    );
    assert_eq!(search.find("a a", 0..1, Direction::Backward, false), None);
    assert_eq!(
        search.find("a a", 0..1, Direction::Backward, true),
        Some(2..3)
    );
}

#[test]
fn matches_selection_only_when_the_entire_selection_matches() {
    let search = Search::new("cat", false).unwrap();
    assert!(search.matches_selection("CAT"));
    assert!(!search.matches_selection("a cat"));
    assert!(!search.matches_selection("cats"));
}

#[test]
fn replace_all_treats_replacement_as_literal_and_does_not_rescan() {
    let search = Search::new("a", false).unwrap();
    assert_eq!(
        search.replace_all("A a.", "$0a"),
        ("$0a $0a.".to_owned(), 2)
    );
    assert_eq!(search.replace_all("b.", "$0a"), ("b.".to_owned(), 0));
    assert_eq!(search.replace_all("A a.", ""), (" .".to_owned(), 2));
}

#[test]
fn replace_all_checks_the_result_size_using_utf8_byte_lengths() {
    let search = Search::new("k", false).unwrap();
    assert_eq!(
        search.replace_all_with_limit("K K", "xy", 5),
        Some(("xy xy".to_owned(), 2))
    );
    assert_eq!(search.replace_all_with_limit("K K", "xy", 4), None);
}

#[test]
fn empty_search_cannot_match_or_replace() {
    assert!(Search::new("", false).is_none());
}

#[test]
fn timestamp_puts_the_short_local_date_after_minutes() {
    let date_time = DateTime::from_local(2026, 12, 28, 16, 5, 37.0).unwrap();
    let date = date_time.format("%x").unwrap();
    let meridiem = date_time.format("%p").unwrap();
    assert_eq!(
        timestamp::format(&date_time, false).unwrap(),
        format!("16:05 {date}")
    );
    assert_eq!(
        timestamp::format(&date_time, true).unwrap(),
        format!("4:05 {meridiem} {date}")
    );

    let midnight = DateTime::from_local(2026, 12, 28, 0, 7, 37.0).unwrap();
    let meridiem = midnight.format("%p").unwrap();
    assert_eq!(
        timestamp::format(&midnight, true).unwrap(),
        format!("12:07 {meridiem} {date}")
    );
}
