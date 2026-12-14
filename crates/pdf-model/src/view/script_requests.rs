//! The links a document's scripts ask to have opened and the forms they ask to have submitted, held
//! for a host (ADR 7253).
//!
//! Adobe's *JavaScript for Acrobat API Reference*, "app methods" (`launchURL`) and "Doc methods"
//! (`getURL`, `submitForm`), cited and never quoted, is what a script asks. The owner's answer is
//! what a script is given: "`app.launchURL` and `this.submitForm` through the existing link and
//! submission policies, a script raising the question a link raises and never more"
//! (`doc/questions/A193`, answer 4).
//!
//! **A view state performs neither.** It holds each request as data, and a host takes them and
//! raises the same request a link annotation's §12.6.4.8 URI action or a widget's §12.7.6.2
//! submit-form action raises, which the host's own levels for links and for submissions then
//! decide. The script's worker has no network and makes no transmission; what crosses its boundary
//! is the URL or the action, never a connection.

use super::ViewState;

/// Most requests a view state holds for a host: a person's click raises one link or one submission,
/// and a script that asks for more than four before the window could carry one out has asked for
/// more than a person could follow; the rest are refused with a sentence (ADR 7253).
pub const MAX_SCRIPT_REQUESTS: usize = 4;

/// One thing a script asked a host to do that a link or a submit-form action also asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptRequest {
    /// `app.launchURL` or `this.getURL`: the URL, as the script spelled it, asked about as
    /// §12.6.4.8's URI action's is.
    Launch(String),
    /// `this.submitForm`: the submit-form action the script's arguments state, composed and asked
    /// about as §12.7.6.2's is.
    Submit(crate::action::SubmitForm),
}

impl ScriptRequest {
    /// The request a script's edit makes: a launch's URL, or the submit-form action a submit's
    /// arguments state, its fields named by Table 239's text-string form; `None` for every other
    /// edit.
    #[must_use]
    pub fn of(edit: &super::ScriptEdit) -> Option<Self> {
        match edit {
            super::ScriptEdit::Launch { url } => Some(Self::Launch(url.clone())),
            super::ScriptEdit::Submit {
                url,
                fields,
                flags,
                charset,
            } => Some(Self::Submit(crate::action::SubmitForm {
                url: url.clone(),
                fields: fields.as_ref().map(|names| {
                    names
                        .iter()
                        .cloned()
                        .map(crate::action::ResetTarget::Name)
                        .collect()
                }),
                flags: *flags,
                charset: charset.clone(),
            })),
            _ => None,
        }
    }

    /// What the request is, for a sentence: the call that makes it, `app.launchURL` standing for
    /// `this.getURL` as well, whose request is the same.
    #[must_use]
    pub fn call(&self) -> &'static str {
        match self {
            Self::Launch(_) => "app.launchURL",
            Self::Submit(_) => "this.submitForm",
        }
    }
}

impl ViewState {
    /// Holds the request a script's launch or submit makes for a host, or reports it where
    /// [`MAX_SCRIPT_REQUESTS`] are already held.
    pub(super) fn ask_for(&mut self, edit: &super::ScriptEdit) {
        let Some(request) = ScriptRequest::of(edit) else {
            return;
        };
        let requests = &mut self.scripting.requests;
        if requests.len() < MAX_SCRIPT_REQUESTS {
            requests.push(request);
        } else {
            self.report(format!(
                "the document's scripts asked for more than {MAX_SCRIPT_REQUESTS} links or \
                 submissions before the window could carry one out, and this {} is not carried \
                 out (ADR 7253)",
                request.call()
            ));
        }
    }

    /// Every link a script asked to have opened and every form it asked to have submitted since a
    /// host last took them, in the order asked (ADR 7253).
    ///
    /// A host raises each as the action it stands for raises it — a URL as §12.6.4.8's URI action's
    /// request, a submission composed as §12.7.6.2's — so that the reader's level for links or for
    /// submissions decides it, as it decides a click's.
    pub fn take_script_requests(&mut self) -> Vec<ScriptRequest> {
        std::mem::take(&mut self.scripting.requests)
    }
}
