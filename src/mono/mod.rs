pub mod elements;
pub mod layout;
pub mod mono;

pub use elements::*;
pub use layout::*;
pub use mono::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Align, Arena, Buffer, BufferSurface, Cell, Painter};
    use ansi::{Color, PartialStyled, St, Styled as _};
    use geometry::{Bounded, Size};

    // Renders `$element` into a fresh `width × height` buffer and hands it
    // back (with its arena) for cell-level assertions.
    macro_rules! render_buffer {
        ($element:expr, $width:expr, $height:expr) => {{
            let mut buffer = Buffer::new($width, $height);
            let mut arena = Arena::new();
            {
                let mut surface = BufferSurface::new(&mut buffer, &mut arena);
                let mut painter = Painter::new(&mut surface);
                $element.render(&mut painter);
            }

            (buffer, arena)
        }};
    }
    macro_rules! assert_string {
        ($element:expr, $width:expr, $height:expr, $expected:expr) => {{
            let mut buffer = Buffer::new($width, $height);
            let mut arena = Arena::new();
            {
                let mut surface = BufferSurface::new(&mut buffer, &mut arena);
                let mut painter = Painter::new(&mut surface);
                $element.render(&mut painter);
            }

            assert_eq!(buffer.to_string(&arena), $expected);
        }};
    }

    macro_rules! assert_string_clipped {
        ($element:expr, $width:expr, $height:expr, $expected:expr) => {{
            let mut buffer = Buffer::new($width, $height);
            let mut arena = Arena::new();
            {
                let mut surface = BufferSurface::new(&mut buffer, &mut arena);
                let mut painter = Painter::new(&mut surface);
                let size = $element.measure(painter.size());
                painter.clip(size);
                $element.render(&mut painter).expect("rendering failed");
            }

            assert_eq!(buffer.to_string(&arena), $expected);
        }};
    }

    macro_rules! assert_distribution {
        (($natural:expr, $weights: expr, $total: expr, $spacing: expr), $expected: expr, $error:tt) => {
            let mut sizes = $natural[..].to_owned();
            distribute(&mut sizes, &$weights, $total, $spacing);
            assert_eq!(&sizes, &$expected[..], $error);
        };
        (($natural:expr, $weights: expr, $total: expr, $spacing: expr), $expected: expr) => {
            assert_distribution!(
                ($natural, $weights, $total, $spacing),
                $expected,
                "distribution failed"
            )
        };
    }

    #[test]
    fn from_builds_text() {
        {
            let mut buffer = Buffer::new(2, 1);
            let mut arena = Arena::new();
            {
                let mut surface = BufferSurface::new(&mut buffer, &mut arena);
                let mut painter = Painter::new(&mut surface);
                let size = "ab".measure(painter.size());
                painter.clip(size);
                "ab".render(&mut painter).expect("rendering failed");
            }

            assert_eq!(buffer.to_string(&arena), "ab");
        }
        assert_string_clipped!(String::from("ab"), 2, 1, "ab");
    }

    #[test]
    fn empty_text_measures_zero() {
        assert_eq!(Text::new("").measure(Size::new(80, 24)), Size::new(0, 0));
    }

    #[test]
    fn text_measures_its_bounding_box() {
        let text = Text::new("hello\nhi");
        assert_eq!(text.measure(Size::new(80, 24)), Size::new(5, 2));
    }

    #[test]
    fn text_measures_by_display_width() {
        // Wide (CJK) characters occupy two columns each.
        assert_eq!(
            Text::new("日本").measure(Size::new(80, 24)),
            Size::new(4, 1)
        );
    }

    #[test]
    fn stack_measure_includes_spacing() {
        assert_eq!(
            HStack::new([Text::new("ab"), Text::new("cd")])
                .spacing(3)
                .measure(Size::new(80, 24)),
            Size::new(7, 1)
        );

        assert_eq!(
            VStack::new([Text::new("ab"), Text::new("cd")])
                .spacing(1)
                .measure(Size::new(80, 24)),
            Size::new(2, 3)
        );
    }

    #[test]
    fn padding_and_border_measure_add_their_edges() {
        let p = Padding::new(Text::new("ab")).with((1, 2));
        assert_eq!(p.measure(Size::new(80, 24)), Size::new(4, 5));

        // A border adds one cell on every side.
        let b = Border::new(Text::new("ab"));
        assert_eq!(b.measure(Size::new(80, 24)), Size::new(4, 3));
    }

    #[test]
    fn text_renders_line_by_line() {
        assert_string!(Text::new("ab\ncd"), 4, 2, "ab  \ncd  ");
    }

    #[test]
    fn hstack_lays_children_left_to_right() {
        let stack = HStack::new([Text::new("ab"), Text::new("cd")]);
        assert_string!(stack, 4, 1, "abcd");
    }

    #[test]
    fn hstack_spacing_inserts_gaps() {
        let stack = HStack::new([Text::new("a"), Text::new("b")]).spacing(2);
        assert_string!(stack, 4, 1, "a  b");
    }

    #[test]
    fn hstack_center_aligns_the_cross_axis() {
        let stack = HStack::new([Text::new("ab"), Text::new("cd")]).align(Align::Center);
        assert_string!(stack, 6, 3, "      \nabcd  \n      ");
    }

    #[test]
    fn vstack_lays_children_top_to_bottom() {
        let stack = VStack::new([Text::new("a"), Text::new("b")]);
        assert_string!(stack, 2, 2, "a \nb ");
    }

    #[test]
    fn flex_grows_to_fill_slack() {
        // Without flex, the second child has nothing to grow into.
        assert_distribution!(([3, 1], [0, 0], 5, 0), [3, 1]);
        // With flex, the slack goes to the weighted child.
        assert_distribution!(([3, 1], [0, 1], 5, 0), [3, 2]);
        assert_string!(
            HStack::new([Text::new("aaa")]).with([Flex::new(Text::new("b"), 1)]),
            6,
            1,
            "aaab  "
        );
    }

    #[test]
    fn distribute_remainder_goes_to_first_flex_child() {
        // 7 across weights [1, 1] on naturals [1, 1]: base 2, extra 5 ->
        // proportional 2 each, remainder 1 to the first flex child.
        assert_distribution!(([1, 1], [1, 1], 7, 0), [4, 3]);
    }

    #[test]
    fn border_draws_a_frame_around_content() {
        assert_string!(Border::new(Text::new("ab")), 4, 3, "┌──┐\n│ab│\n└──┘");
    }

    #[test]
    fn styling_carries_over() {
        let (buffer, arena) = render_buffer!(
            Styled::new(
                Padding::new(Styled::new(Text::new("ab")).foreground(Color::White)).with(1)
            )
            .background(Color::Red),
            4,
            3
        );

        let bg = Cell::EMPTY.background(Color::Red);
        assert_eq!(
            buffer.as_slice(),
            [
                bg,
                bg,
                bg,
                bg,
                // Row
                bg,
                bg.with('a').foreground(Color::White),
                bg.with('b').foreground(Color::White),
                bg,
                // Row
                bg,
                bg,
                bg,
                bg,
            ]
        );
    }

    #[test]
    fn styling_overrides() {
        let (buffer, arena) = render_buffer!(
            Styled::new(
                Padding::new(
                    Styled::new(Styled::new(Text::new("ab")).foreground(Color::Yellow)).reset()
                )
                .with(1)
            )
            .background(Color::Red),
            4,
            3
        );

        let bg = Cell::EMPTY.background(Color::Red);
        assert_eq!(
            buffer.as_slice(),
            [
                bg,
                bg,
                bg,
                bg,
                // Row
                Cell::EMPTY.background(Color::Red),
                Cell::new('a').foreground(Color::Yellow),
                Cell::new('b').foreground(Color::Yellow),
                Cell::EMPTY.background(Color::Red),
                // // Row
                bg,
                bg,
                bg,
                bg,
            ]
        );
    }

    #[test]
    fn padding_offsets_content() {
        assert_string!(
            Padding::new(Text::new("ab")).with(1),
            4,
            3,
            "    \n ab \n    "
        );
    }

    #[test]
    fn zstack_paints_last_child_on_top() {
        assert_string!(
            ZStack::new([Text::new("aaaa"), Text::new("bb")]),
            4,
            1,
            "bbaa"
        );
    }

    #[test]
    fn paint_honors_a_declared_frame_size() {
        // `render` alone would spread the text across the whole clip; `paint`
        // measures first, so the frame's declared width wins.
        assert_string_clipped!(Frame::new(Text::new("abcdef")).width(3), 6, 1, "abc   ");
        assert_string!(Frame::new(Text::new("abcdef")).with(3, 3), 6, 1, "abcdef");
    }

    #[test]
    fn paint_shrinks_a_border_to_its_content() {
        let border = Border::new(Text::new("ab"));
        assert_string_clipped!(&border, 8, 3, "┌──┐    \n│ab│    \n└──┘    ");
    }

    #[test]
    fn nested_stacks_compose() {
        assert_string!(
            VStack::new([HStack::new([Text::new("a"), Text::new("b")])]).with([Text::new("cd")]),
            2,
            2,
            "ab\ncd"
        );
    }
}
