//! The grapheme input seam, exercised from outside the crate.
//!
//! Everything here is about *call sites*: which shapes are accepted, and
//! whether the `Via` marker on [`IntoSources`] infers without ever being named.
//! Downstream code sees only `kosmos::*`, so a bound that happens to work
//! in-crate but needs a turbofish out here is a broken API.

use kosmos::*;

const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

/// One grapheme: the two front doors.
#[test]
fn a_single_source_mints_through_into_source_or_grapheme() {
    let mut arena = Arena::new();

    // Context-free, for anything that is one scalar.
    assert_eq!(Grapheme::inline('中'), Grapheme::from_char('中'));
    assert!(Grapheme::try_inline(FAMILY).is_err());

    // With a context, for anything at all.
    let family = Grapheme::try_extended(FAMILY, &mut arena).unwrap();
    assert!(family.is_extended());
    assert_eq!(arena.get(family).unwrap(), FAMILY);

    // Every input shape reaches the same handle.
    let owned = String::from("中");
    for source in [
        Grapheme::extended('中', &mut arena),
        Grapheme::extended("中", &mut arena),
        Grapheme::extended(&owned, &mut arena),
        Grapheme::extended(family, &mut arena),
    ] {
        assert!(source.is_inline() || source == family);
    }
}

/// Many graphemes: the trait, the constructor, and the late-bound context.
#[test]
fn many_sources_mint_through_into_sources_or_graphemes() {
    let mut arena = Arena::new();

    // The trait, with no arena.
    assert_eq!("abc".graphemes().count(), 3);

    // The constructor, with one.
    let handles: Vec<_> = Graphemes::extended(FAMILY, &mut arena).collect();
    assert!(handles[0].is_extended());

    // The context attached after the fact — what a consumer that owns an arena
    // does with sources it was handed.
    let late: Vec<_> = FAMILY.graphemes().with_context(&mut arena).collect();
    assert_eq!(late, handles);

    // ...and the fallible tier, for callers that want the error.
    assert!(Graphemes::try_inline(FAMILY).any(|g| g.is_err()));
    assert!(Graphemes::try_extended(FAMILY, &mut arena).all(|g| g.is_ok()));
}

/// One generic bound, every family — no turbofish, no named marker.
#[test]
fn one_bound_accepts_every_source_family() {
    fn count(sources: impl IntoSources) -> usize {
        sources.graphemes().count()
    }

    let owned = String::from("ab");
    let vec = vec!['a', 'b', 'c'];
    let mut arena = Arena::new();

    // Text.
    assert_eq!(count("héllo"), 5);
    assert_eq!(count(&owned), 2);
    // A single source.
    assert_eq!(count('中'), 1);
    assert_eq!(count(Grapheme::SPACE), 1);
    // Any iterable of sources, including arbitrary iterators...
    assert_eq!(count(vec.clone()), 3);
    assert_eq!(count(&vec), 3);
    assert_eq!(count(["ab", "cd"]), 2);
    assert_eq!(count(Sources("xy".chars().rev())), 2);
    assert_eq!(count(Sources(std::iter::repeat_n('-', 4))), 4);
    // ...and a `Graphemes`, which is just an iterator of handles.
    assert_eq!(count(Graphemes::extended(FAMILY, &mut arena)), 1);
}

/// The payoff: a consumer takes sources and needs no arena parameter, because
/// the context rides in with them.
#[test]
fn buffer_writes_take_sources_and_never_an_arena() {
    let mut arena = Arena::new();
    let mut buffer = Buffer::new(20, 4);

    // No arena in sight.
    assert_eq!(buffer.set_line(0, "abc", None), Some(3));
    assert_eq!(buffer[(0u16, 0u16)], Cell::new('a'));

    // The same call, now able to render an extended cluster.
    buffer.set_line(1, Graphemes::extended(FAMILY, &mut arena), None);
    assert_eq!(arena.get(buffer[(0u16, 1u16)].grapheme()).unwrap(), FAMILY);

    // Without one it degrades to the replacement rather than failing.
    buffer.set_line(2, FAMILY, None);
    assert_eq!(buffer[(0u16, 2u16)].grapheme(), Grapheme::REPLACEMENT);

    // Sources that are not text at all.
    assert_eq!(buffer.set_line(3, ['x', 'y'], None), Some(2));
    assert_eq!(buffer.set_text(0.., "hi", None), Some(2));

    // Out of bounds is `None`, not a panic — `set_line` used to slice the row
    // unchecked.
    assert_eq!(buffer.set_line(99, "off the end", None), None);
}
