//! What the file of settings holds, and what it does not.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pdf_model::restriction::Operation;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::RestrictionLevel;

#[cfg(unix)]
use super::file::change;
use super::file::{place_in, read, with};
use super::{
    AS_DELIVERED, AtLaunch, BOUND, Delivered, Keeper, Look, Name, NotKept, SETTINGS, Trouble,
    Unread, Value, at_launch, later,
};
use crate::restriction::{Act, ActLevel, Restrictions};
use crate::saving::SaveTo;
use crate::tools::Form;

/// A directory of this test's own, taken away when the test ends.
struct Room(PathBuf);

impl Room {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("quorra-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a directory");
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("settings.txt")
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const DELIVERED: Delivered = Delivered {
    window_size: (1000, 1100),
    tools: Some(Form::Small),
};

fn at(path: &Path) -> AtLaunch {
    AtLaunch::of(path.to_path_buf(), DELIVERED)
}

/// What the first file says where it holds `bytes`.
fn values(bytes: &[u8]) -> (Vec<Value>, Vec<Trouble>) {
    super::file::values(bytes, Name::read)
}

fn typed(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// Every value every setting takes, so that a test over them is over all there are.
fn every_value() -> Vec<Value> {
    let mut all = Vec::new();
    for name in Name::all() {
        match name {
            Name::WindowSize => all.push(Value::WindowSize(1234, 987)),
            Name::Author => all.extend([
                Value::Author(None),
                Value::Author(Some(r#"An "O'Neill" \ # and = so on"#.to_owned())),
            ]),
            Name::Typing => all.extend(
                ["ask", "", "de-AT"]
                    .map(|text| name.value(text).expect("a language, none, or the question")),
            ),
            Name::Language => all.extend([
                Value::Language(None),
                Value::Language(Some("en-GB".to_owned())),
            ]),
            Name::Anchors => all.extend([
                Value::Anchors(None),
                Value::Anchors(Some("/a folder/of #1".into())),
            ]),
            Name::Lists => all.push(Value::Lists(Some("/lists".into()))),
            Name::Memory => all.push(Value::Memory(256)),
            _ => all.extend(
                name.takes()
                    .split(", ")
                    .map(|word| name.value(word).expect("a word the setting says it takes")),
            ),
        }
    }
    all
}

/// Each setting and each of its values is written as one line and read as the same one.
#[test]
fn every_value_is_read_back_as_it_was_written() {
    assert!(every_value().len() > 80, "three looks and 23 levels");
    for value in every_value() {
        let written = with(b"", value.name(), Some(&value));
        let read = super::file::values(&written, |word| {
            Name::read(word).or_else(|| Name::read_later(word))
        });
        assert_eq!(read, (vec![value.clone()], Vec::new()), "{value:?}");
    }
}

/// **Nothing about a document goes into the file** (ADR 10754): whatever is changed, each line is
/// a name of the closed list and a word of that setting's own, two numbers, or what the person wrote
/// or chose in the dialogue. No text a document or its path could be in has a way there.
#[test]
fn the_file_holds_settings_and_nothing_of_a_document() {
    let room = Room::new("no-document");
    let mut keeper = at(&room.file()).keeper();
    for value in every_value() {
        keeper.keep(value).expect("kept");
    }
    let second = later(&room.file());
    let text = [room.file(), second]
        .map(|file| std::fs::read_to_string(file).expect("the file"))
        .concat();
    let names: Vec<String> = Name::all().map(|name| name.to_string()).collect();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let (name, value) = line.split_once(" = ").expect("a name and a value");
        let of = names.iter().position(|known| known == name);
        let setting = Name::all()
            .nth(of.expect("a name of the list"))
            .expect("it");
        let taken = setting.takes();
        let theirs = every_value()
            .into_iter()
            .filter(|given| given.name() == setting && given.name().is_a_text())
            .any(|given| given.to_string() == value);
        assert!(
            (setting == Name::WindowSize && value == "1234x987")
                || (setting == Name::Memory && value == "256")
                || theirs
                || taken.split(", ").any(|word| word == value),
            "{line}"
        );
    }
    let mut beside: Vec<_> = std::fs::read_dir(&room.0)
        .expect("the directory")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    beside.sort();
    assert_eq!(
        beside,
        [
            "settings-more.lock",
            "settings-more.txt",
            "settings.lock",
            "settings.txt"
        ],
        "and nothing else"
    );
}

/// All settings at once are well inside what is read of the file.
#[test]
fn every_setting_written_down_is_a_quarter_of_the_bound() {
    let mut file = Vec::new();
    for value in every_value() {
        file = with(&file, value.name(), Some(&value));
    }
    assert!((file.len() as u64) < BOUND / 4, "{} bytes", file.len());
}

/// A change is one line: remarks, an unknown name, a bad value and the ends of the lines stay.
#[test]
fn a_change_leaves_every_other_byte_as_it_was() {
    let old = b"\xef\xbb\xbf# mine\r\nlinks = ask # for now\r\ncolour=blue\r\ntools = big\r\n\xff\r\nlinks = refuse";
    let links = |level| Value::Act(ActLevel::Links(level));
    let new = with(
        old,
        Name::Act(Act::OpeningLinks),
        Some(&links(crate::Links::Open)),
    );
    assert_eq!(
        new.as_slice(),
        b"\xef\xbb\xbf# mine\r\nlinks = open # for now\r\ncolour=blue\r\ntools = big\r\n\xff\r\n"
    );
    let added = with(
        b"tools = row",
        Name::PageLayout,
        Some(&Value::PageLayout(PageLayout::OneColumn)),
    );
    assert_eq!(added, b"tools = row\npage-layout = continuous\n");
    assert_eq!(with(&added, Name::PageLayout, None), b"tools = row\n");
}

/// What is wrong is told line by line and the rest counts; of two lines for one setting the later
/// counts, and that is told too.
#[test]
fn a_bad_line_costs_itself_and_nothing_else() {
    let (read, troubles) = values(
        b"Tools = Ribbon\nfont = big\nwindow-size = 10x10\nnothing\n\xff\nlinks = open\nlinks = ask\n",
    );
    assert_eq!(
        read,
        [
            Value::Tools(Form::Large),
            Value::Act(ActLevel::Links(crate::Links::Ask)),
        ]
    );
    assert!(
        matches!(
            troubles.as_slice(),
            [
                Trouble::NoSuchName { line: 2, .. },
                Trouble::NoSuchValue {
                    line: 3,
                    name: Name::WindowSize,
                    ..
                },
                Trouble::NoValue { line: 4 },
                Trouble::NotText { line: 5 },
                Trouble::Again {
                    line: 7,
                    name: Name::Act(Act::OpeningLinks)
                },
            ]
        ),
        "{troubles:?}"
    );
    let room = Room::new("bad-line");
    std::fs::write(room.file(), b"font = big\ntools = ribbon\n").expect("written");
    let start = at(&room.file());
    assert_eq!(start.words().reader().look.tools, Some(Form::Large));
    let mut keeper = start.keeper();
    let owed = keeper.owed();
    assert!(
        matches!(owed.as_slice(), [said] if said.contains("line 1") && said.contains("font")),
        "{owed:?}"
    );
    assert!(keeper.owed().is_empty(), "told once");
}

/// A name counts in any letters and with any blanks between its words, as a person types one.
#[test]
fn a_name_is_read_however_it_is_typed() {
    for line in [
        "links = ask",
        "  LINKS=ask",
        "Links\t = ask  ",
        "links = Ask # why",
    ] {
        assert_eq!(
            values(line.as_bytes()),
            (
                vec![Value::Act(ActLevel::Links(crate::Links::Ask))],
                Vec::new()
            ),
            "{line:?}"
        );
    }
}

/// A setting back at what was delivered has no line, and a file nobody has begun is not begun for
/// that.
#[test]
fn what_is_as_delivered_is_not_in_the_file() {
    let room = Room::new("delivered");
    let mut keeper = at(&room.file()).keeper();
    let row = Value::Tools(Form::Small);
    keeper.keep(row.clone()).expect("nothing to do");
    assert!(!room.file().exists());
    keeper.keep(Value::Tools(Form::Large)).expect("kept");
    assert_eq!(
        at(&room.file()).words().reader().look.tools,
        Some(Form::Large)
    );
    keeper.keep(row).expect("taken out");
    assert_eq!(at(&room.file()).words().reader().look.tools, None);
}

/// Two windows that started from the same file and changed two things keep both, and so do many
/// that write at the same moment.
#[test]
fn two_windows_keep_what_each_changed() {
    let room = Room::new("two-windows");
    let (mut one, mut other) = (at(&room.file()).keeper(), at(&room.file()).keeper());
    one.keep(Value::Tools(Form::Large)).expect("kept");
    other.keep(Value::WindowSize(900, 700)).expect("kept");
    let look = at(&room.file()).words().reader().look;
    assert_eq!(
        (look.tools, look.window_size),
        (Some(Form::Large), Some((900, 700)))
    );
    std::thread::scope(|scope| {
        for operation in Operation::ALL {
            let mut keeper = at(&room.file()).keeper();
            scope.spawn(move || {
                keeper
                    .keep(Value::Restriction(operation, RestrictionLevel::Ask))
                    .expect("kept beside twelve others");
            });
        }
    });
    let restrictions = at(&room.file()).words().settings().restrictions;
    for operation in Operation::ALL {
        assert_eq!(
            restrictions.level(operation),
            RestrictionLevel::Ask,
            "{operation:?}"
        );
    }
}

/// A window killed between its two steps leaves the old file whole, and what it left beside is in
/// nobody's way.
#[test]
fn a_write_cut_short_leaves_the_old_file() {
    let room = Room::new("cut-short");
    std::fs::write(room.file(), b"tools = ribbon\n").expect("written");
    std::fs::write(room.file().with_extension("new"), b"tool").expect("half a file");
    assert_eq!(
        at(&room.file()).words().reader().look.tools,
        Some(Form::Large)
    );
    at(&room.file())
        .keeper()
        .keep(Value::WindowSize(900, 700))
        .expect("kept");
    assert!(!room.file().with_extension("new").exists());
    assert_eq!(
        std::fs::read(room.file()).expect("the file"),
        b"tools = ribbon\nwindow-size = 900x700\n"
    );
}

/// A lock that is not let go of is waited for and then said.
#[test]
fn a_held_file_is_said_and_not_waited_for_without_end() {
    let room = Room::new("held");
    let lock = std::fs::File::create(room.file().with_extension("lock")).expect("the lock");
    lock.lock().expect("held");
    let refused = at(&room.file()).keeper().keep(Value::Tools(Form::Large));
    assert!(matches!(refused, Err(NotKept::Held { .. })), "{refused:?}");
}

/// A file that is too large, a directory and a name that leads nowhere each have their own answer;
/// the window is as delivered, says so, and writes over none of them.
#[test]
fn what_is_not_read_is_said_and_not_written_over() {
    let room = Room::new("unread");
    let large = room.0.join("large");
    std::fs::write(&large, "#".repeat(4097)).expect("written");
    let directory = room.0.join("directory");
    std::fs::create_dir(&directory).expect("a directory");
    let below_a_file = large.join("settings.txt");
    assert!(matches!(read(&large), Err(Unread::TooLarge { .. })));
    assert!(matches!(read(&directory), Err(Unread::Directory { .. })));
    #[cfg(unix)]
    assert!(matches!(
        read(&below_a_file),
        Err(Unread::Unreadable { .. })
    ));
    assert!(matches!(read(&room.file()), Ok(None)));
    std::fs::write(room.file(), "#".repeat(4096)).expect("written");
    assert!(matches!(read(&room.file()), Ok(Some(_))), "at the bound");
    let mut unread = vec![large.clone(), directory];
    if cfg!(unix) {
        unread.push(below_a_file);
    }
    for path in unread {
        let start = at(&path);
        assert_eq!(start.words(), crate::policy::Words::default());
        let mut keeper = start.keeper();
        assert_eq!(keeper.owed().len(), 1, "{}", path.display());
        let said = keeper.keep_or_say(Value::Tools(Form::Large));
        assert!(said.is_some_and(|said| said.contains("forgotten")));
    }
    assert_eq!(std::fs::read(&large).expect("it").len() as u64, BOUND + 1);
}

/// A link, a pipe and a file nobody may read, which only this family of systems lets a test make.
#[cfg(unix)]
#[test]
fn a_link_a_pipe_and_a_closed_file_have_their_own_answers() {
    use std::os::unix::fs::PermissionsExt as _;
    let room = Room::new("links");
    let real = room.0.join("real");
    std::fs::write(&real, b"tools = ribbon\n").expect("written");
    let link = room.0.join("link");
    std::os::unix::fs::symlink(&real, &link).expect("a link");
    assert!(matches!(read(&link), Err(Unread::Link { .. })));
    let refused = change(&link, Name::Tools, None);
    assert!(
        matches!(refused, Err(NotKept::NotRead(Unread::Link { .. }))),
        "{refused:?}"
    );
    let socket = room.0.join("socket");
    let _listening = std::os::unix::net::UnixListener::bind(&socket).expect("a socket");
    assert!(matches!(read(&socket), Err(Unread::NotAFile { .. })));
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o000)).expect("closed");
    // Whoever runs the tests as the system's own user may read every file.
    if std::fs::File::open(&real).is_err() {
        assert!(matches!(read(&real), Err(Unread::Unreadable { .. })));
    }
}

/// A file only its owner may read stays so.
#[cfg(unix)]
#[test]
fn a_changed_file_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt as _;
    let room = Room::new("permissions");
    std::fs::write(room.file(), b"").expect("written");
    std::fs::set_permissions(room.file(), std::fs::Permissions::from_mode(0o600)).expect("set");
    at(&room.file())
        .keeper()
        .keep(Value::Tools(Form::Large))
        .expect("kept");
    let mode = std::fs::metadata(room.file())
        .expect("it")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// Where each system keeps settings; a relative or missing directory is no place.
#[test]
fn each_system_has_its_place() {
    let root = if cfg!(windows) { r"C:\here" } else { "/here" };
    let set = |known: &'static [&'static str]| {
        move |name: &'static str| known.contains(&name).then(|| Path::new(root).join(name))
    };
    let below = |parts: &[&str]| {
        parts
            .iter()
            .fold(PathBuf::from(root), |path, part| path.join(part))
    };
    let last = ["quorra", "settings.txt"];
    let all = set(&["XDG_CONFIG_HOME", "HOME", "LOCALAPPDATA"]);
    let found = place_in(all).expect("a place");
    if cfg!(windows) {
        assert_eq!(found, below(&["LOCALAPPDATA", last[0], last[1]]));
    } else if cfg!(target_os = "macos") {
        assert_eq!(
            found,
            below(&["HOME", "Library", "Application Support", last[0], last[1]])
        );
    } else {
        assert_eq!(found, below(&["XDG_CONFIG_HOME", last[0], last[1]]));
        let home = place_in(set(&["HOME"])).expect("a place");
        assert_eq!(home, below(&["HOME", ".config", last[0], last[1]]));
        let relative = place_in(|name| (name == "XDG_CONFIG_HOME").then(|| PathBuf::from("near")));
        assert!(
            matches!(relative, Err(Unread::NoPlace("HOME"))),
            "{relative:?}"
        );
    }
    assert!(matches!(place_in(|_| None), Err(Unread::NoPlace(_))));
}

/// The command line is nearer than the file, and the file than what is delivered; the list says
/// which it was, for each.
#[test]
fn the_command_line_is_nearer_than_the_file() {
    let room = Room::new("nearer");
    std::fs::write(
        room.file(),
        b"tools = ribbon\nlinks = open\nscripts = warn\nrestrictions.copy = ask\nrestrictions.print = ask\n",
    )
    .expect("written");
    let start = at(&room.file());
    let line = typed(&[
        "--links=refuse",
        "a.pdf",
        "--restrictions=copy:on",
        SETTINGS,
        "--cpu",
    ]);
    let list = start
        .list(&line)
        .expect("each word is good")
        .expect("asked for");
    let row = |name: &str| {
        list.lines()
            .find(|row| row.split_whitespace().next() == Some(name))
            .map_or_default(|row| row.split_whitespace().skip(1).collect::<Vec<_>>().join(" "))
    };
    assert_eq!(row("window-size"), "1000x1100 as delivered");
    assert_eq!(row("tools"), "ribbon the file");
    assert_eq!(row("links"), "refuse the command line");
    assert_eq!(row("scripts"), "warn the file");
    assert_eq!(row("restrictions.copy"), "on the command line");
    assert_eq!(row("restrictions.print"), "ask the file");
    assert_eq!(row("submissions"), "ask as delivered");
    assert!(list.contains(&room.file().display().to_string()));
    assert_eq!(start.list(&typed(&["a.pdf"])).expect("nothing wrong"), None);
    assert!(start.list(&typed(&[SETTINGS, "--tools=big"])).is_err());
    let mut words = start.words();
    let none = &mut std::iter::empty::<OsString>();
    words
        .take("--restrictions=copy:on".as_ref(), none)
        .expect("good");
    words
        .take("--window-size=640x480".as_ref(), none)
        .expect("good");
    let settings = words.settings();
    assert_eq!(words.reader().look.window_size, Some((640, 480)));
    assert_eq!(
        settings.restrictions.level(Operation::Extract),
        RestrictionLevel::On
    );
    assert_eq!(
        settings.restrictions.level(Operation::Print),
        RestrictionLevel::Ask
    );
    assert_eq!(
        words.reader().scripts,
        crate::Scripts::Warn,
        "in both halves"
    );
}

/// A private start has no file: nothing is read, and a change goes nowhere without a word.
#[test]
fn a_private_start_reads_and_writes_nothing() {
    let start = at_launch(&typed(&["a.pdf", AS_DELIVERED]), DELIVERED);
    assert_eq!(start.words(), crate::policy::Words::default());
    let mut keeper = start.keeper();
    assert!(keeper.path.is_none() && keeper.owed().is_empty());
    assert_eq!(keeper.keep_or_say(Value::Tools(Form::Large)), None);
    let list = start
        .list(&typed(&[AS_DELIVERED, SETTINGS]))
        .expect("good")
        .expect("asked");
    assert!(list.contains("No file"), "{list}");
}

/// A window's size is kept where the person made it, and not where this program or a document did.
#[test]
fn only_the_person_s_own_size_is_kept() {
    let room = Room::new("size");
    let size = || at(&room.file()).words().reader().look.window_size;
    let mut keeper: Keeper = at(&room.file()).keeper();
    assert_eq!(keeper.closes_at((640, 480)), None, "never shown");
    assert_eq!(size(), None);
    keeper.sized((1000, 1100));
    assert_eq!(keeper.closes_at((1000, 1099)), None);
    assert_eq!(size(), None, "a rounding is no change");
    keeper.sized((612, 792));
    assert_eq!(keeper.closes_at((612, 792)), None);
    assert_eq!(size(), None, "the document's size is the document's");
    assert_eq!(keeper.closes_at((900, 700)), None);
    assert_eq!(size(), Some((900, 700)));
    assert_eq!(keeper.closes_at((90, 70)), None);
    assert_eq!(
        size(),
        Some((900, 700)),
        "a sliver is not a size to open at"
    );
}

/// The levels of the menu are the levels the file writes, act for act.
#[test]
fn a_level_put_from_the_file_is_the_menu_s() {
    for value in every_value() {
        let Value::Act(level) = value else { continue };
        let mut settings = crate::Settings::default();
        value.put(&mut settings, &mut crate::ReaderWords::default());
        let standing: Restrictions = crate::native_window::standing(settings);
        assert_eq!(standing.level_of(level.act()), level);
    }
}

/// What `keeper` reads once page one is up, on a window as delivered.
fn rest_of(keeper: &mut Keeper) -> Vec<Value> {
    let (news, said) = keeper.the_rest();
    assert_eq!(said, Vec::<String>::new());
    news
}

/// Page one needs no word about saving, so a start does not read one: the second file is read when
/// the window asks for the rest, once, and a word typed at this start stands before it.
#[test]
fn what_page_one_does_not_need_is_read_after_it() {
    let room = Room::new("the-rest");
    let mut first = at(&room.file()).keeper();
    first.keep(Value::Save(SaveTo::Beside)).expect("kept");
    first.keep(Value::EarlierText(false)).expect("kept");
    let author = |name: &str| Value::Author(Some(name.to_owned()));
    first.keep(author("Ada")).expect("kept");
    assert!(!room.file().exists(), "the first file has nothing of it");

    let start = at(&room.file());
    let look = start.words().reader().look;
    assert_eq!(look, Look::default(), "a start knows nothing of it");
    let mut keeper = start.keeper();
    assert_eq!(
        rest_of(&mut keeper),
        [
            Value::Save(SaveTo::Beside),
            Value::EarlierText(false),
            author("Ada")
        ]
    );
    assert_eq!(rest_of(&mut keeper), Vec::<Value>::new(), "read once");

    let mut typing = at(&room.file());
    typing.hear(&typed(&["--annotation-author", "Grace"]));
    let mut keeper = typing.keeper();
    assert!(!rest_of(&mut keeper).contains(&author("Ada")));
    assert_eq!(keeper.value(Name::Author), author("Grace"));

    let list = at(&room.file()).list(&typed(&["--settings"]));
    let list = list.expect("read").expect("asked for");
    let line = list.lines().find(|line| line.starts_with("save "));
    let line = line.expect("a line for it");
    assert!(
        line.contains("beside") && line.ends_with("the second file"),
        "{line}"
    );
}

/// A second file that is wrong is told of where it is read, and costs nothing else.
#[test]
fn a_wrong_word_about_saving_is_told() {
    let room = Room::new("the-rest-is-wrong");
    let file = later(&room.file());
    std::fs::write(
        &file,
        "save = somewhere\ntools = row\nearlier-text-note = off\n",
    )
    .expect("written");
    let mut keeper = at(&room.file()).keeper();
    let (news, said) = keeper.the_rest();
    assert_eq!(news, [Value::EarlierText(false)]);
    assert_eq!(keeper.value(Name::Tools), Value::Tools(Form::Small));
    assert_eq!(said.len(), 1);
    assert!(
        said[0].contains("line 1") && said[0].contains("line 2"),
        "{said:?}"
    );
}

/// What another window keeps is this one's too, except where this start was told otherwise and the
/// other said nothing about it.
#[test]
fn a_change_in_one_window_is_heard_in_another() {
    let room = Room::new("another-window");
    let (mut one, mut other) = (at(&room.file()).keeper(), at(&room.file()).keeper());
    let _ = other.the_rest();
    let restriction = Value::Restriction(Operation::Print, RestrictionLevel::Ask);
    one.keep(restriction.clone()).expect("kept");
    one.keep(Value::Memory(32)).expect("kept");
    one.keep(Value::WindowSize(900, 700)).expect("kept");
    assert_eq!(
        other.read_again(),
        [Value::Memory(32), restriction.clone()],
        "and the size of a window is its own"
    );
    assert_eq!(other.read_again(), Vec::<Value>::new());
    one.keep(one.given(Name::Memory)).expect("taken back");
    assert_eq!(other.read_again(), [one.given(Name::Memory)]);

    let mut told = at(&room.file());
    told.hear(&typed(&["--links=refuse"]));
    let mut told = told.keeper();
    one.keep(Value::Tools(Form::Large)).expect("kept");
    assert_eq!(told.read_again(), [Value::Tools(Form::Large)]);
    let links = |level| Value::Act(ActLevel::Links(level));
    assert_eq!(
        told.value(Name::Act(Act::OpeningLinks)),
        links(crate::Links::Refuse)
    );
    one.keep(links(crate::Links::Open)).expect("kept");
    assert_eq!(told.read_again(), [links(crate::Links::Open)]);
}

/// The word comes when a file is put in place, also where the folder was not there yet, and not from
/// a clock.
#[cfg(target_os = "linux")]
#[test]
fn the_folder_says_when_it_was_written_to() {
    let room = Room::new("watched");
    let file = room.0.join("not-yet").join("settings.txt");
    let (sender, heard) = std::sync::mpsc::channel();
    super::watch::watch(file.parent().expect("a folder").to_path_buf(), move || {
        sender.send(()).is_ok()
    })
    .expect("a thread");
    let mut keeper = at(&file).keeper();
    // The thread may have begun to listen after the first of these, and not after all of them.
    let mut form = Form::Large;
    let arrived = (0..200).any(|_| {
        keeper.keep(Value::Tools(form)).expect("kept");
        form = if form == Form::Large {
            Form::Small
        } else {
            Form::Large
        };
        heard
            .recv_timeout(std::time::Duration::from_millis(100))
            .is_ok()
    });
    assert!(arrived, "a file was put in place and nothing was heard");
}
