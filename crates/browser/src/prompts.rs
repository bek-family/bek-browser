//! What a site asks of the person, one question at a time, in a row below
//! the toolbar: to use the camera, to know where they are, to be trusted
//! though its certificate is not. Questions wait in the order they came.

use std::collections::VecDeque;

use crate::tabs::TabId;

/// What a site may ask to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Camera,
    Microphone,
    CameraAndMicrophone,
    Screen,
    Location,
    Notifications,
    /// Something the browser has no words for.
    Other,
}

/// What is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Permission(Permission),
    /// To open the site though its certificate is not trusted.
    Certificate,
}

/// A question, by the number the platform's window knows it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub id: u64,
    pub tab: TabId,
    /// The site that asks, as its address names it.
    pub host: String,
    pub question: Question,
}

/// The questions waiting, the first shown.
#[derive(Debug, Default)]
pub struct Prompts {
    waiting: VecDeque<Prompt>,
}

impl Prompts {
    pub fn ask(&mut self, prompt: Prompt) {
        self.waiting.push_back(prompt);
    }

    /// The question shown: the first of the tab in front.
    #[must_use]
    pub fn shown(&self, tab: TabId) -> Option<&Prompt> {
        self.waiting.iter().find(|prompt| prompt.tab == tab)
    }

    /// The question `id` answered, out of the queue: whether it was there.
    pub fn answer(&mut self, id: u64) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|prompt| prompt.id != id);
        self.waiting.len() != before
    }

    /// The questions of a tab that closed or left its page, out of the
    /// queue: their numbers, each to be refused.
    pub fn forget(&mut self, tab: TabId) -> Vec<u64> {
        let (gone, kept): (VecDeque<Prompt>, VecDeque<Prompt>) =
            self.waiting.drain(..).partition(|prompt| prompt.tab == tab);
        self.waiting = kept;
        gone.into_iter().map(|prompt| prompt.id).collect()
    }
}

/// The host of `uri`, as a question names the site: what is between its
/// scheme and its path; a file's name for a page of this computer, which
/// has no host.
#[must_use]
pub fn host_of(uri: &str) -> &str {
    let rest = uri.split_once("://").map_or(uri, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if !host.is_empty() {
        return host;
    }
    let path = rest.split(['?', '#']).next().unwrap_or(rest);
    path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompt(id: u64, tab: u64) -> Prompt {
        let question = Question::Permission(Permission::Camera);
        Prompt { id, tab: TabId(tab), host: "meet.bek.uz".into(), question }
    }

    #[test]
    fn questions_are_shown_one_at_a_time_for_the_tab_in_front() {
        let mut prompts = Prompts::default();
        prompts.ask(prompt(1, 1));
        prompts.ask(prompt(2, 2));
        prompts.ask(prompt(3, 1));
        assert_eq!(prompts.shown(TabId(1)).map(|prompt| prompt.id), Some(1));
        assert!(prompts.answer(1));
        assert_eq!(prompts.shown(TabId(1)).map(|prompt| prompt.id), Some(3));
        assert_eq!(prompts.forget(TabId(1)), [3]);
        assert_eq!(prompts.shown(TabId(2)).map(|prompt| prompt.id), Some(2));
        assert!(!prompts.answer(9));
    }

    #[test]
    fn a_site_is_named_by_its_host() {
        assert_eq!(host_of("https://meet.bek.uz/room?a=1"), "meet.bek.uz");
        assert_eq!(host_of("http://localhost:8000"), "localhost:8000");
        assert_eq!(host_of("file:///home/u/page.html?x"), "page.html", "a file by its name");
    }
}
