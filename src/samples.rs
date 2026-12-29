//! Texts to start from.

use crate::edit;
use crate::model::*;
use std::sync::Arc;

pub const ALL: [(&str, fn() -> Document); 4] = [("Letter", letter), ("Report", report), ("CV", cv), ("Meeting notes", meeting)];

struct Make(Document);
impl Make {
    fn new() -> Make {
        Make(Document { paras: vec![], ..Default::default() })
    }
    fn p(&mut self, t: &str) -> &mut Para {
        self.0.paras.push(Arc::new(Para::new(t)));
        Arc::make_mut(self.0.paras.last_mut().unwrap())
    }
    fn k(&mut self, kind: Kind, t: &str) {
        self.p(t).kind = kind;
    }
    fn list(&mut self, l: List, all: &[&str]) {
        all.iter().for_each(|t| self.p(t).list = l);
    }
    fn table(&mut self, cols: &[f32], cells: &[&str]) {
        self.p("");
        let at = edit::Pos::new(self.0.paras.len() - 1, 0);
        let first = edit::add_table(&mut self.0, at, cells.len() / cols.len(), cols.len()).para;
        for (i, t) in cells.iter().enumerate() {
            edit::insert(&mut self.0, edit::Pos::new(first + i, 0), t, &Style::default());
        }
        let t = self.0.paras[first].cell.unwrap().table;
        self.0.tables.get_mut(&t).unwrap().cols = cols.to_vec();
    }
    fn done(mut self) -> Document {
        self.0.fix();
        self.0
    }
}

fn letter() -> Document {
    let mut m = Make::new();
    for t in ["Your name", "Street and number", "Postcode and town"] {
        let p = m.p(t);
        (p.align, p.after) = (Align::Right, Some(0.0));
    }
    m.p("").after = Some(12.0);
    for t in ["Name of the reader", "Street and number", "Postcode and town"] {
        m.p(t).after = Some(0.0);
    }
    m.p("").after = Some(12.0);
    m.p("Town, date").align = Align::Right;
    let p = m.p("What this letter is about");
    (p.runs[0].style.bold, p.before, p.after) = (Some(true), Some(16.0), Some(16.0));
    m.p("Dear reader,");
    m.p("Write here why you are writing. The first sentence should already say what you want.");
    m.p("Then add what else has to be known, one thing in each paragraph.");
    m.p("Kind regards,").after = Some(40.0);
    m.p("Your name");
    m.done()
}
fn report() -> Document {
    let mut m = Make::new();
    m.k(Kind::Title, "Title of the report");
    m.k(Kind::Subtitle, "Your name, date");
    m.k(Kind::Head1, "Summary");
    m.p("Say in three sentences what you found and what should happen next.");
    m.k(Kind::Head1, "What was done");
    m.p("Describe how you worked, so that others could do it again:");
    m.list(List::Number, &["First step", "Second step", "Third step"]);
    m.k(Kind::Head1, "Results");
    m.table(&[2.0, 1.0, 1.0], &["Measured", "Before", "After", "First thing", "12", "18", "Second thing", "40", "35"]);
    m.k(Kind::Head2, "What this means");
    m.p("Explain the numbers.");
    m.k(Kind::Head1, "Next steps");
    m.list(List::Bullet, &["Who does what", "Until when"]);
    m.0.page.numbers = true;
    m.done()
}
fn cv() -> Document {
    let mut m = Make::new();
    m.k(Kind::Title, "Your name");
    m.k(Kind::Subtitle, "What you do  ·  Town  ·  Telephone  ·  E-mail");
    m.k(Kind::Head2, "Work");
    for t in ["2023 – today\tJob, company", "2019 – 2023\tJob, company"] {
        let p = m.p(t);
        (p.runs[0].style.bold, p.after) = (Some(true), Some(2.0));
        m.list(List::Bullet, &["What you did and what came of it", "Another thing you are proud of"]);
    }
    m.k(Kind::Head2, "Education");
    m.p("2015 – 2019\tDegree, school");
    m.k(Kind::Head2, "Skills");
    m.list(List::Bullet, &["Languages", "Programs", "Licences"]);
    m.done()
}
fn meeting() -> Document {
    let mut m = Make::new();
    m.k(Kind::Head1, "Meeting about …");
    m.p("Date:").after = Some(0.0);
    m.p("Place:").after = Some(0.0);
    m.p("People:");
    m.k(Kind::Head2, "What was said");
    m.list(List::Bullet, &["", ""]);
    m.k(Kind::Head2, "What was decided");
    m.list(List::Number, &["", ""]);
    m.k(Kind::Head2, "To do");
    m.table(&[2.0, 1.0, 1.0], &["What", "Who", "Until", "", "", "", "", "", ""]);
    m.done()
}
