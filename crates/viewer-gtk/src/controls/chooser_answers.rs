//! A file chooser's dismissal says nothing; its failure, and a choice with no local path, each
//! say a sentence (review 2393, H12). Run under a display: `xvfb-run -a cargo test -p viewer-gtk
//! --lib chooser_answers`.

use gtk4::{gio, glib};

use super::chooser_answered;

#[gtk4::test]
fn a_dismissal_says_nothing_and_a_failure_or_a_remote_choice_says_why() {
    let dismissed = glib::Error::new(gtk4::DialogError::Dismissed, "dismissed");
    assert_eq!(chooser_answered(Err(dismissed)), Ok(None));
    let cancelled = glib::Error::new(gtk4::DialogError::Cancelled, "cancelled");
    assert_eq!(chooser_answered(Err(cancelled)), Ok(None));

    let failed = glib::Error::new(gtk4::DialogError::Failed, "no portal answered");
    let said = chooser_answered(Err(failed)).expect_err("a failure is said");
    assert!(said.contains("no portal answered"), "{said}");

    let remote = gio::File::for_uri("sftp://host/x.pdf");
    let said = chooser_answered(Ok(remote)).expect_err("a remote choice is said");
    assert!(said.contains("sftp://host/x.pdf"), "{said}");

    let local = gio::File::for_path("/tmp/x.pdf");
    assert_eq!(
        chooser_answered(Ok(local)),
        Ok(Some(std::path::PathBuf::from("/tmp/x.pdf")))
    );
}
