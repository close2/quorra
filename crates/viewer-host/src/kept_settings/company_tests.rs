//! What an organisation's file says of a machine's settings, and what nobody can make it say.

#![cfg(unix)]

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use pdf_model::restriction::Operation;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::RestrictionLevel;

use super::company::{Company, Place};
use super::file::{Trouble, Unread};
use super::{AtLaunch, Delivered, Keeper, Name, NotKept, Value};
use crate::Links;
use crate::restriction::{Act, ActLevel};
use crate::tools::Form;

const DELIVERED: Delivered = Delivered {
    window_size: (1000, 1100),
    tools: Some(Form::Small),
};

/// A machine of this test's own: an organisation's folder, and a person's.
struct Machine(PathBuf);

impl Machine {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("quorra-company-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        for folder in ["etc", "home"] {
            let folder = path.join(folder);
            std::fs::create_dir_all(&folder).expect("a folder");
            open_to(&folder, 0o755);
        }
        Self(path)
    }

    /// The organisation's file, whose administrator is whoever runs the test.
    fn place(&self) -> Place {
        Place {
            path: self.0.join("etc/settings.txt"),
            owner: std::fs::metadata(&self.0).expect("the room").uid(),
        }
    }

    fn person(&self) -> PathBuf {
        self.0.join("home/settings.txt")
    }

    fn says(&self, text: &str) {
        std::fs::write(self.place().path, text).expect("written");
        open_to(&self.place().path, 0o644);
    }

    fn start(&self) -> AtLaunch {
        AtLaunch::of_a_company(self.person(), &self.place(), DELIVERED)
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open_to(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("set");
}

fn links(level: Links) -> Value {
    Value::Act(ActLevel::Links(level))
}

const LINKS: Name = Name::Act(Act::OpeningLinks);

/// Whether everything that can be fixed is, at its strictest.
fn at_its_strictest(keeper: &Keeper) -> bool {
    Name::all().all(|name| match name.strictest() {
        Some(strictest) => keeper.fixed(name).is_some() && keeper.value(name) == strictest,
        None => keeper.fixed(name).is_none(),
    })
}

/// A default is what a person begins with and may change; what is fixed they may not, in their file, in
/// the dialogue or by a typed word, and each says who set it and why.
#[test]
fn a_default_is_changed_and_a_fixed_setting_is_not() {
    let machine = Machine::new("fixed");
    machine.says(concat!(
        "# for everybody\npage-layout = continuous\nannotation-author = \"The office\"\n",
        "fixed links = refuse\nreason links = \"Ask the desk.\"\n",
    ));
    std::fs::write(machine.person(), "links = open\ntools = ribbon\n").expect("written");
    let mut start = machine.start();
    start.hear(&["--links=open".into()]);
    let mut words = start.words();
    words
        .take(
            "--links=open".as_ref(),
            &mut std::iter::empty::<std::ffi::OsString>(),
        )
        .expect("a word");
    assert_eq!(words.settings().links, Links::Refuse, "typed or not");
    let look = words.reader().look;
    assert_eq!(
        (look.layout, look.tools),
        (Some(PageLayout::OneColumn), Some(Form::Large))
    );

    let mut keeper = start.keeper();
    let owed = keeper.owed().join(" ");
    assert!(
        owed.contains("Set by your organisation: Ask the desk."),
        "{owed}"
    );
    assert_eq!(keeper.value(LINKS), links(Links::Refuse));
    let kept = keeper.keep(links(Links::Open));
    assert!(matches!(kept, Err(NotKept::Fixed(_))), "{kept:?}");
    let office = Value::Author(Some("The office".to_owned()));
    let (news, _) = keeper.the_rest();
    assert_eq!(news, std::slice::from_ref(&office));
    let own = Value::Author(Some("Ada".to_owned()));
    keeper.keep(own.clone()).expect("theirs to change");
    assert_eq!(keeper.value(Name::Author), own);
    keeper.keep(keeper.given(Name::Author)).expect("given back");
    assert_eq!(keeper.value(Name::Author), office);
    // A person who wants the program's own where the organisation says another has said something.
    keeper
        .keep(Value::PageLayout(PageLayout::SinglePage))
        .expect("kept");
    assert_eq!(
        machine.start().words().reader().look.layout,
        Some(PageLayout::SinglePage)
    );
}

/// A document's own restrictions are the reader's to switch off, whatever an organisation writes: its
/// line is a default, and it is told so. Taste is not fixed either.
#[test]
fn a_document_s_restrictions_are_not_the_organisation_s_to_hold() {
    let machine = Machine::new("restrictions");
    machine.says("fixed restrictions.print = on\nfixed tools = ribbon\n");
    let mut keeper = machine.start().keeper();
    let printing = Name::Restriction(Operation::Print);
    assert_eq!(keeper.fixed(printing), None);
    assert_eq!(
        keeper.value(printing),
        Value::Restriction(Operation::Print, RestrictionLevel::On)
    );
    assert_eq!(keeper.value(Name::Tools), Value::Tools(Form::Large));
    let owed = keeper.owed().join(" ");
    assert!(owed.contains("line 1") && owed.contains("line 2"), "{owed}");
    let off = Value::Restriction(Operation::Print, RestrictionLevel::Off);
    keeper.keep(off.clone()).expect("the reader's");
    assert_eq!(machine.start().keeper().value(printing), off);
}

/// No line of any file names the locked process, so none switches it off.
#[test]
fn no_file_names_the_locked_process() {
    for word in [
        "sandbox",
        "confined",
        "unconfined",
        "cpu",
        "seccomp",
        "landlock",
    ] {
        assert_eq!(Name::read_any(word), None, "{word}");
        let line = format!("fixed {word} = off\n");
        let (said, troubles) = Company::of(line.as_bytes(), PathBuf::from("it"));
        assert!(said.fixed.is_empty() && said.defaults.is_empty());
        assert!(matches!(
            troubles[..],
            [Trouble::NoSuchName { line: 1, .. }]
        ));
    }
}

/// A line that is fixed at nothing is fixed at the strictest, one line's trouble costs no other line,
/// and a reason for what is not fixed is told.
#[test]
fn a_fixed_line_that_cannot_be_read_holds_at_the_strictest() {
    let (said, troubles) = Company::of(
        b"fixed links = perhaps\nreason scripts = \"no\"\nfixed submissions = ask\n",
        PathBuf::from("it"),
    );
    assert_eq!(
        said.fixed(LINKS).map(|it| Some(it.value.clone())),
        Some(LINKS.strictest())
    );
    let sending = said.fixed(Name::Act(Act::Submitting)).expect("fixed");
    assert_eq!(sending.value.to_string(), "ask");
    assert!(
        matches!(
            troubles[..],
            [
                Trouble::FixedAtStrictest { line: 1, .. },
                Trouble::NoReason { line: 2 }
            ]
        ),
        "{troubles:?}"
    );
}

/// What stands at the place and cannot be relied on is said, and everything that could have been fixed
/// is at its strictest: others may write it or its folder, it is too large, it is no file, nobody may
/// read it, or it leads nowhere. No file at all is no organisation.
#[test]
fn what_cannot_be_relied_on_is_the_strictest() {
    let machine = Machine::new("unreliable");
    let Place { path, owner } = machine.place();
    let none = machine.start().keeper();
    assert!(none.company == Company::default() && none.owed.is_empty());

    let refused = |why: &str| {
        let mut keeper = machine.start().keeper();
        assert!(at_its_strictest(&keeper), "{why}");
        let owed = keeper.owed();
        assert!(
            owed.len() == 1 && owed[0].contains("strictest"),
            "{why}: {owed:?}"
        );
        // The reader's own stay the reader's.
        keeper
            .keep(Value::Tools(Form::Large))
            .expect("nothing the organisation holds");
        let _ = std::fs::remove_file(machine.person());
    };
    machine.says("links = open\n");
    assert!(!at_its_strictest(&machine.start().keeper()), "relied on");
    open_to(&path, 0o664);
    refused("a group may write it");
    open_to(&path, 0o646);
    refused("everybody may write it");
    open_to(&path, 0o644);
    open_to(&machine.0.join("etc"), 0o775);
    refused("a group may put another in its place");
    open_to(&machine.0.join("etc"), 0o755);
    machine.says(&"#".repeat(5000));
    refused("too large");
    let other = Place {
        path: path.clone(),
        owner: owner.wrapping_add(1),
    };
    machine.says("links = open\n");
    let (company, said) = Company::read(Some(&other));
    assert!(
        said.is_some() && company.fixed(LINKS).is_some(),
        "another's file"
    );
    open_to(&path, 0o000);
    if std::fs::File::open(&path).is_err() {
        refused("nobody may read it");
    }
    std::fs::remove_file(&path).expect("gone");
    std::fs::create_dir(&path).expect("a folder");
    refused("a folder");
    std::fs::remove_dir(&path).expect("gone");
    let _listening = std::os::unix::net::UnixListener::bind(&path).expect("a socket");
    refused("a socket");
    std::fs::remove_file(&path).expect("gone");
    std::os::unix::fs::symlink(machine.0.join("nowhere"), &path).expect("a link");
    refused("a link that leads nowhere");
}

/// A link the administrator put there is followed, and what it leads to answers the same question.
#[test]
fn a_link_is_followed_to_a_file_that_can_be_relied_on() {
    let machine = Machine::new("link");
    let path = machine.place().path;
    let shared = machine.0.join("shared");
    std::fs::create_dir(&shared).expect("a folder");
    open_to(&shared, 0o755);
    let real = shared.join("ours.txt");
    std::fs::write(&real, "fixed links = ask\n").expect("written");
    open_to(&real, 0o644);
    std::os::unix::fs::symlink(&real, &path).expect("a link");
    assert_eq!(machine.start().keeper().value(LINKS), links(Links::Ask));
    open_to(&shared, 0o777);
    let (_, said) = Company::read(Some(&machine.place()));
    assert!(said.is_some_and(|said| said.contains("strictest")));
    let refused = Unread::NotTheAdministrators { path: shared };
    assert!(refused.to_string().contains("administrator"), "{refused}");
}

/// The list says of each value which file it is from.
#[test]
fn the_list_says_which_file_each_value_is_from() {
    let machine = Machine::new("list");
    machine.says("page-layout = continuous\nfixed links = ask\nannotation-author = \"Desk\"\n");
    std::fs::write(machine.person(), "tools = ribbon\n").expect("written");
    std::fs::write(super::later(&machine.person()), "save = beside\n").expect("written");
    let list = machine
        .start()
        .list(&["--settings".into(), "--scripts".into(), "ask".into()])
        .expect("good words")
        .expect("asked for");
    let ends = |name: &str, end: &str| {
        let row = list
            .lines()
            .find(|row| row.split_whitespace().next() == Some(name))
            .expect("a row");
        assert!(row.ends_with(end), "{row}");
    };
    ends("page-layout", "your organisation");
    ends("links", "ask                  your organisation, fixed");
    ends("annotation-author", "your organisation");
    ends("tools", "the file");
    ends("save", "the second file");
    ends("scripts", "the command line");
    ends("submissions", "as delivered");
    assert!(list.contains("Your organisation's file is"), "{list}");
}

/// The values of an organisation's key as Windows hands them over.
fn policy(values: &[(&str, Option<&str>)]) -> (Company, Option<String>) {
    let owned = |(name, says): &(&str, Option<&str>)| ((*name).to_owned(), says.map(str::to_owned));
    Company::of_a_policy(Ok(Some(values.iter().map(owned).collect())))
}

/// The key of the registry says what the file says, in the same names and with the same sentence beneath
/// the row, and the person's own file stands over its defaults as it does over the file's.
#[test]
fn a_policy_of_windows_says_what_the_file_says() {
    let machine = Machine::new("policy");
    let read = policy(&[
        ("reason links", Some("Ask the \"desk\" # 2.")),
        ("Fixed  Links", Some("Refuse")),
        ("page-layout", Some("continuous")),
        ("annotation-author", Some("The office")),
    ]);
    assert_eq!(read.1, None);
    std::fs::write(machine.person(), "links = open\n").expect("written");
    let start = AtLaunch::from(Some(Ok(machine.person())), read, DELIVERED);
    assert_eq!(
        start.words().reader().look.layout,
        Some(PageLayout::OneColumn)
    );
    let mut keeper = start.keeper();
    assert_eq!(keeper.value(LINKS), links(Links::Refuse));
    assert_eq!(
        keeper.fixed(LINKS).expect("fixed").sentence(),
        "Set by your organisation: Ask the \"desk\" # 2."
    );
    assert!(matches!(
        keeper.keep(links(Links::Open)),
        Err(NotKept::Fixed(_))
    ));
    let list = start.list(&["--settings".into()]).expect("good words");
    let list = list.expect("asked for");
    let place = r"Your organisation's settings are in HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Quorra";
    assert!(list.contains(place), "{list}");
}

/// A value that says nothing is named and passed over, one that fixes at nothing holds at the strictest,
/// and neither the reader's switch over a document's restrictions nor the locked process can be fixed.
#[test]
fn a_wrong_value_of_a_policy_is_said_and_costs_no_other() {
    let printing = Name::Restriction(Operation::Print);
    let (said, told) = policy(&[
        ("confined", Some("off")),
        ("fixed links", None),
        ("fixed restrictions.print", Some("on")),
        ("fixed submissions", Some("ask")),
        ("page-layout", None),
        ("save", Some("sideways")),
    ]);
    let strictest = LINKS.strictest();
    assert_eq!(said.fixed(LINKS).map(|it| it.value.clone()), strictest);
    assert!(said.fixed(Name::Act(Act::Submitting)).is_some());
    assert!(said.fixed(printing).is_none());
    assert_eq!(
        said.defaults,
        [Value::Restriction(Operation::Print, RestrictionLevel::On)]
    );
    let told = told.expect("five are wrong");
    for name in ["confined", "fixed links", "fixed restrictions.print"] {
        assert!(told.contains(name), "{told}");
    }
    assert!(
        !told.contains("line ") && !told.contains("submissions"),
        "{told}"
    );
}

/// No key is no organisation; one that cannot be read, or holds too much, is the strictest.
#[test]
fn a_policy_that_cannot_be_read_is_the_strictest() {
    assert_eq!(Company::of_a_policy(Ok(None)), (Company::default(), None));
    let path = PathBuf::from("the key");
    let source = std::io::Error::other("refused");
    for unread in [
        Unread::TooLarge { path: path.clone() },
        Unread::Unreadable { path, source },
    ] {
        let (company, said) = Company::of_a_policy(Err(unread));
        let start = AtLaunch::from(None, (company, said), DELIVERED);
        let mut keeper = start.keeper();
        assert!(at_its_strictest(&keeper));
        assert!(keeper.owed().join(" ").contains("strictest"));
    }
}
