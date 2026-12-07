//! The rows below the toolbar, each there only while it is wanted: finding
//! in the page (a field, how many matches, the way to the next), and the
//! question a site asks (its words, and the two answers).

use page::dom::NodeId;
use render::{Fonts, Rect};

use super::{Error, Finding};
use crate::field_view::{self, FieldView};
use crate::prompts::{Permission, Prompt, Question};
use crate::view::View;

/// The rows' elements.
pub struct Rows {
    find: NodeId,
    find_field: NodeId,
    find_line: FieldView,
    count: NodeId,
    prompt: NodeId,
    prompt_icon: NodeId,
    prompt_text: NodeId,
    allow: NodeId,
    deny: NodeId,
}

impl Rows {
    pub fn find(view: &View) -> Result<Self, Error> {
        Ok(Self {
            find: view.find("find")?,
            find_field: view.find("find-field")?,
            find_line: FieldView::find(view, "find-line")?,
            count: view.find("find-count")?,
            prompt: view.find("prompt")?,
            prompt_icon: view.find("prompt-icon")?,
            prompt_text: view.find("prompt-text")?,
            allow: view.find("prompt-allow")?,
            deny: view.find("prompt-deny")?,
        })
    }

    /// The rows made to show what finding shows, and the question asked;
    /// each hidden for none.
    pub fn show(
        &mut self,
        view: &mut View,
        finding: Option<Finding<'_>>,
        prompt: Option<&Prompt>,
    ) -> Result<(), Error> {
        view.show(self.find, finding.is_some())?;
        if let Some(finding) = finding {
            let editing = matches!(finding.line, field_view::Shown::Editing(..));
            view.document.toggle_class(self.find_field, "focused", editing)?;
            self.find_line.show(view, finding.line)?;
            let count = matches_words(view, finding.matches)?;
            view.write(self.count, &count)?;
        }
        view.show(self.prompt, prompt.is_some())?;
        if let Some(prompt) = prompt {
            let (icon, words, allow, deny) = question_words(prompt.question);
            let text = view.words(words)?.replace("{host}", &prompt.host);
            view.write(self.prompt_icon, icon)?;
            view.write(self.prompt_text, &text)?;
            let (allow, deny) = (view.words(allow)?, view.words(deny)?);
            view.write(self.allow, &allow)?;
            view.write(self.deny, &deny)?;
        }
        Ok(())
    }

    /// How many rows are shown.
    #[must_use]
    pub fn shown(&self, view: &View) -> usize {
        [self.find, self.prompt].into_iter().filter(|row| view.is_shown(*row)).count()
    }

    pub fn follow_caret(&mut self, view: &mut View) -> bool {
        view.is_shown(self.find) && self.find_line.follow_caret(view)
    }

    pub fn find_caret_at(&self, view: &View, fonts: &mut Fonts, text: &str, x: f32) -> usize {
        self.find_line.caret_at(view, fonts, text, x)
    }

    #[must_use]
    pub fn caret_area(&self, view: &View) -> Option<Rect> {
        if view.is_shown(self.find) { self.find_line.caret_area(view) } else { None }
    }
}

/// How many matches there are, in the bar's words; nothing before looking.
fn matches_words(view: &View, matches: Option<u32>) -> Result<String, Error> {
    Ok(match matches {
        None => String::new(),
        Some(0) => view.words("word-no-matches")?,
        Some(1) => view.words("word-one-match")?,
        Some(count) => view.words("word-matches")?.replace("{count}", &count.to_string()),
    })
}

/// A question's icon, the words that ask it, and its two answers' words.
fn question_words(question: Question) -> (&'static str, &'static str, &'static str, &'static str) {
    let asks = match question {
        Question::Certificate => {
            return ("warning", "word-untrusted", "word-proceed", "word-go-back");
        }
        Question::Permission(permission) => permission,
    };
    let (icon, words) = match asks {
        Permission::Camera => ("videocam", "word-asks-camera"),
        Permission::Microphone => ("mic", "word-asks-microphone"),
        Permission::CameraAndMicrophone => ("videocam", "word-asks-camera-microphone"),
        Permission::Screen => ("screen_share", "word-asks-screen"),
        Permission::Location => ("location_on", "word-asks-location"),
        Permission::Notifications => ("notifications", "word-asks-notifications"),
        Permission::Other => ("info", "word-asks-other"),
    };
    (icon, words, "word-allow", "word-block")
}
