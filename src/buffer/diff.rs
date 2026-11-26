use crate::Buffer;
use ansi::Style;
use itertools::Diff;

#[test]
fn qwe() {
    let mut a = Buffer::new(10, 10);
    let mut b = Buffer::new(10, 10);
    a.text(22usize.., "qwe", Style::None);
    b.text(55usize.., "hello worldxxxx", Style::None);
    let diff = itertools::diff_with(a, b, |a, b| a == b).unwrap();
    match diff {
        Diff::FirstMismatch(position, mut before, mut after) => {
            dbg!("first match", position, after.collect::<Vec<_>>());
        }
        Diff::Shorter(total_after, before) => {
            dbg!("Shorter", before.collect::<Vec<_>>());
        }
        Diff::Longer(total_before, after) => {
            dbg!("Longer", after.collect::<Vec<_>>());
        }
    }
}
