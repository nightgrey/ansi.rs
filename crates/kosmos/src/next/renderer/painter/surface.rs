use geometry::{Point, Rect};

pub trait Surface {
    fn fill(&mut self, rect: Rect, grapheme: char, style: Option<ansi::Style>);

    fn put(&mut self, position: Point, grapheme: char, style: Option<ansi::Style>);

    fn text(&mut self, position: Point, text: &str, end: u16, style: Option<ansi::Style>);
}
