const SAME_LINE: f32 = 0.4;
const COLUMN_GAP: f32 = 1.0;
const VALUE_BELOW_LABEL: f32 = 3.0;

pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) left: f32,
    pub(crate) right: f32,
    pub(crate) baseline: f32,
    pub(crate) size: f32,
}

pub(crate) struct Segment {
    pub(crate) text: String,
    left: f32,
    right: f32,
}

pub(crate) struct Line {
    pub(crate) number: usize,
    pub(crate) segments: Vec<Segment>,
    baseline: f32,
    size: f32,
}

pub(crate) struct Page {
    pub(crate) number: usize,
    pub(crate) lines: Vec<Line>,
}

impl Page {
    pub(crate) fn new(number: usize, mut words: Vec<Word>) -> Self {
        words.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
        let lines = words
            .chunk_by(on_the_same_line)
            .zip(1..)
            .map(|(words, number)| Line::new(number, words))
            .collect();
        Self { number, lines }
    }

    pub(crate) fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.lines.iter().flat_map(|line| &line.segments)
    }

    pub(crate) fn segment_below(&self, line: &Line, label: &Segment) -> Option<&Segment> {
        self.lines
            .iter()
            .skip(line.number)
            .take_while(|lower| is_just_below(lower, line))
            .flat_map(|lower| &lower.segments)
            .find(|segment| segment.overlaps(label))
    }
}

impl Line {
    fn new(number: usize, words: &[Word]) -> Self {
        let mut words: Vec<&Word> = words.iter().collect();
        words.sort_by(|a, b| a.left.total_cmp(&b.left));
        let segments = words
            .chunk_by(|left, right| !has_column_gap(left, right))
            .map(Segment::new)
            .collect();
        Self {
            number,
            segments,
            baseline: words.first().map_or(0.0, |word| word.baseline),
            size: words.iter().map(|word| word.size).fold(0.0, f32::max),
        }
    }

    pub(crate) fn words(&self) -> Vec<&str> {
        self.segments
            .iter()
            .flat_map(|segment| segment.text.split_whitespace())
            .collect()
    }
}

impl Segment {
    fn new(words: &[&Word]) -> Self {
        let texts: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
        Self {
            text: texts.join(" "),
            left: words.first().map_or(0.0, |word| word.left),
            right: words.last().map_or(0.0, |word| word.right),
        }
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        let starts_before_the_end =
            |one: &Self, other: &Self| one.left.total_cmp(&other.right).is_lt();
        starts_before_the_end(self, other) && starts_before_the_end(other, self)
    }
}

#[expect(
    clippy::float_arithmetic,
    reason = "distances on a page, never money or dates"
)]
fn on_the_same_line(upper: &Word, lower: &Word) -> bool {
    upper.baseline - lower.baseline < SAME_LINE * upper.size.min(lower.size)
}

#[expect(
    clippy::float_arithmetic,
    reason = "distances on a page, never money or dates"
)]
fn has_column_gap(left: &Word, right: &Word) -> bool {
    right.left - left.right > COLUMN_GAP * left.size.min(right.size)
}

#[expect(
    clippy::float_arithmetic,
    reason = "distances on a page, never money or dates"
)]
fn is_just_below(lower: &Line, upper: &Line) -> bool {
    upper.baseline - lower.baseline < VALUE_BELOW_LABEL * upper.size.max(lower.size)
}
