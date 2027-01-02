//! The pages of a document in a worker, read for a list beside the page on a thread of the window's.

use std::sync::Weak;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use pdf_model::progress::Speculation;
use viewer_confined::{Answered, Method};
use viewer_core::{
    CommentsOfPage, Matching, PageWords, PictureOf, Place, ReadPlace, ReadsElsewhere,
};

use super::courier::Ask;

/// How long a list waits before it asks again for a page that is being read: an ordinary one is read
/// within this.
const ASKS_AGAIN_AFTER: Duration = Duration::from_millis(8);

/// The way to the courier of one document. It holds nothing open: where the window has let go of the
/// document there is no page to read.
#[derive(Debug)]
pub(super) struct ReadsThere(pub(super) Weak<Sender<Ask>>);

impl ReadsThere {
    /// What the worker answers to `method` once the page is read.
    fn read(&self, method: &Method, stop: &Speculation) -> Option<Answered> {
        while !stop.is_cancelled() {
            let (tells, told) = mpsc::channel();
            self.0
                .upgrade()?
                .send(Ask::Beside(method.clone(), tells))
                .ok()?;
            match told.recv().ok()?? {
                Answered::Later => std::thread::sleep(ASKS_AGAIN_AFTER),
                answer => return Some(answer),
            }
        }
        None
    }
}

impl ReadsElsewhere for ReadsThere {
    fn words(&self, page: usize, stop: &Speculation) -> Option<PageWords> {
        match self.read(&Method::Words(page), stop)? {
            Answered::Words(words) => words,
            _ => None,
        }
    }

    fn places(
        &self,
        page: usize,
        needle: &str,
        matching: Matching,
        stop: &Speculation,
    ) -> Option<Vec<Place>> {
        let method = Method::Places {
            page,
            needle: needle.into(),
            matching,
        };
        match self.read(&method, stop)? {
            Answered::Places(places) => places,
            _ => None,
        }
    }

    fn comments(&self, page: usize, stop: &Speculation) -> Option<CommentsOfPage> {
        match self.read(&Method::Comments(page), stop)? {
            Answered::Comments(comments) => comments,
            _ => None,
        }
    }

    fn picture(&self, what: PictureOf, stop: &Speculation) -> Option<ReadPlace> {
        match self.read(&Method::Picture(what), stop)? {
            // Nothing keeps a picture's page beside the one who asked.
            Answered::Picture(picture) => picture.and_then(std::sync::Arc::into_inner),
            _ => None,
        }
    }
}
