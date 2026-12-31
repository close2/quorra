//! A question a window draws for itself, as an [`accesskit::TreeUpdate`].
//!
//! A window with a toolkit under it puts a question in the toolkit's dialogue, which publishes itself. A
//! window that draws its own card has to say it here, or the person who cannot see the card is not told
//! that the program waits for them, while every key they press is an answer (ADR 10705).
//!
//! # The shape
//!
//! ```text
//! Window              the window, named as its title bar is
//!  └ AlertDialog      the card: named by its title, described by its first words, modal
//!     ├ Label …       its words, in the order they are drawn, and the keys that answer
//!     ├ Status        what changes while the card is up
//!     ├ ListBoxOption one row of a list the arrow keys move through
//!     └ TextInput     what is being typed; a password as its bullets, never as its characters
//! ```
//!
//! **The page is not in the tree while a card is up.** No key and no press reaches it, so a page that could
//! still be walked would offer clicks that answer nothing. It is published again when the card is gone.
//!
//! **The focus is where the keys go**: the entry where there is one, the row the arrow keys are on, or the
//! card itself, whose keys the last line names. No button is published, because the card has none.

use accesskit::{Live, Node, NodeId, Role, Tree, TreeId, TreeUpdate};

/// The window, the root [`crate::tree`] gives a page's tree too.
const ROOT: NodeId = NodeId(0);

/// The first identifier a card's nodes may take: above every page's band, of which there is one for
/// each page on the screen, 2^32 identifiers wide.
const CARDS: u64 = 1 << 62;

/// How many identifiers one card has. The parts past them are not published; a card is a window's worth
/// of lines, and the longest list of a print's losses is a small part of this.
const A_CARD: u64 = 1 << 20;

/// One part of a card, in the order the card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// A line of what the card says.
    Words(String),
    /// A line that changes while the card is up, such as how far a print has come.
    Status(String),
    /// A row of a list the arrow keys move through.
    Row {
        /// What the row says.
        words: String,
        /// Whether the keys act on this one.
        chosen: bool,
    },
    /// Where typing goes.
    Entry {
        /// What is asked for.
        name: String,
        /// What the entry shows: a password's bullets, never its characters.
        shows: String,
        /// Whether it is a password's.
        password: bool,
    },
}

/// A card a window has put up and holds everything else for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// What the card is called.
    pub title: String,
    /// What it shows, in order.
    pub parts: Vec<Part>,
}

impl Asked {
    /// Its words, which are what makes it this question and not the next one.
    fn words(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().filter_map(|part| match part {
            Part::Words(words) => Some(words.as_str()),
            Part::Status(_) | Part::Row { .. } | Part::Entry { .. } => None,
        })
    }

    /// Whether `other` is this card further on — typed into, moved through — and not another question.
    fn is_still(&self, other: &Self) -> bool {
        self.title == other.title && self.words().eq(other.words())
    }
}

/// The card last published and its number.
///
/// **A question that follows another gets nodes of its own.** Under the same identifiers the focus
/// would not move, and an assistive technology announces a question because the focus came to it.
#[derive(Debug, Default)]
pub(crate) struct Cards {
    /// How many questions were published before this one.
    number: u64,
    /// The one published last.
    last: Option<Asked>,
}

impl Cards {
    /// The tree that says `asked` in the window called `window`.
    pub(crate) fn tree(&mut self, window: &str, asked: &Asked) -> TreeUpdate {
        if self.last.as_ref().is_some_and(|last| !last.is_still(asked)) {
            self.number = self.number.wrapping_add(1);
        }
        self.last = Some(asked.clone());
        build(window, asked, self.number)
    }

    /// The card is gone: the next is another one, whatever it says.
    pub(crate) fn gone(&mut self) {
        if self.last.take().is_some() {
            self.number = self.number.wrapping_add(1);
        }
    }
}

/// Adds a line that says `words` to a window's tree, for a reader of the screen to say when it comes.
///
/// `which` of the lines it is, from nought. Its identifier is one beneath every card's, which no page of a
/// document reaches.
pub(crate) fn add_a_line(update: &mut TreeUpdate, which: u64, words: &str) {
    let id = NodeId(CARDS.saturating_sub(which.saturating_add(1)));
    let mut line = Node::new(Role::Status);
    line.set_label(carried(words));
    line.set_live(Live::Polite);
    if let Some((_, root)) = update.nodes.iter_mut().find(|(at, _)| *at == ROOT) {
        root.push_child(id);
        update.nodes.push((id, line));
    }
}

/// The tree of the `number`th card.
#[must_use]
pub fn build(window: &str, asked: &Asked, number: u64) -> TreeUpdate {
    // Two cards a million apart may share a number: the first is long gone.
    let first = CARDS.saturating_add((number % A_CARD).saturating_mul(A_CARD));
    let card = NodeId(first);
    let mut focus = card;
    let mut children = Vec::new();
    let mut nodes = Vec::new();
    for (id, part) in (first.saturating_add(1)..first.saturating_add(A_CARD)).zip(&asked.parts) {
        let id = NodeId(id);
        let node = match part {
            Part::Words(words) => {
                let mut node = Node::new(Role::Label);
                node.set_value(carried(words));
                node
            }
            Part::Status(words) => {
                let mut node = Node::new(Role::Status);
                node.set_label(carried(words));
                node
            }
            Part::Row { words, chosen } => {
                let mut node = Node::new(Role::ListBoxOption);
                node.set_label(carried(words));
                node.set_selected(*chosen);
                if *chosen {
                    focus = id;
                }
                node
            }
            Part::Entry {
                name,
                shows,
                password,
            } => {
                let mut node = Node::new(if *password {
                    Role::PasswordInput
                } else {
                    Role::TextInput
                });
                node.set_label(carried(name));
                node.set_value(carried(shows));
                focus = id;
                node
            }
        };
        children.push(id);
        nodes.push((id, node));
    }

    let mut dialogue = Node::new(Role::AlertDialog);
    dialogue.set_label(carried(&asked.title));
    if let Some(first) = asked.words().next() {
        dialogue.set_description(carried(first));
    }
    dialogue.set_modal();
    dialogue.set_children(children);
    nodes.push((card, dialogue));

    let mut root = Node::new(Role::Window);
    root.set_label(carried(window));
    root.set_children(vec![card]);
    nodes.push((ROOT, root));

    TreeUpdate {
        nodes,
        tree: Some(Tree::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus,
    }
}

/// `words` as the bus can carry them: a D-Bus string holds no U+0000 (ADR 4353).
fn carried(words: &str) -> String {
    words.replace('\0', "\u{FFFD}")
}

#[cfg(test)]
mod tests {
    use accesskit::{Node, NodeId, Role, TreeUpdate};

    use super::{Asked, Cards, Part};

    /// A line above the page stands beside the document's node, and is said when it comes.
    #[test]
    fn a_line_is_a_live_child_of_the_window() {
        let mut tree = super::build(
            "window",
            &Asked {
                title: "in place of a page".to_owned(),
                parts: Vec::new(),
            },
            0,
        );
        super::add_a_line(&mut tree, 0, "This file is damaged.");
        let root = tree.tree.as_ref().expect("a whole tree").root;
        let children = node(&tree, root).children();
        assert_eq!(children.len(), 2);
        let line = node(&tree, children[1]);
        assert_eq!(line.label(), Some("This file is damaged."));
        assert_eq!(line.live(), Some(accesskit::Live::Polite));
    }

    /// The node of `id`.
    fn node(tree: &TreeUpdate, id: NodeId) -> &Node {
        tree.nodes
            .iter()
            .find(|(at, _)| *at == id)
            .map(|(_, node)| node)
            .expect("a node the tree holds")
    }

    /// The card under the window, and its children.
    fn card(tree: &TreeUpdate) -> (NodeId, Vec<&Node>) {
        let root = tree.tree.as_ref().expect("a whole tree").root;
        let [card] = node(tree, root).children() else {
            panic!("the window holds the card and nothing else");
        };
        let parts = node(tree, *card)
            .children()
            .iter()
            .map(|id| node(tree, *id))
            .collect();
        (*card, parts)
    }

    /// A question of two lines and its keys.
    fn question(first: &str) -> Asked {
        Asked {
            title: "A question".to_owned(),
            parts: [first, "What a yes does", "Enter — Go ahead"]
                .map(|words| Part::Words(words.to_owned()))
                .to_vec(),
        }
    }

    /// A question is a modal dialogue that says its words in the order the card shows them, with the
    /// focus on it, since the keys answer the card and nothing in it.
    #[test]
    fn a_question_is_a_dialogue_with_its_words_in_order() {
        let tree = Cards::default().tree("a.pdf", &question("Which host"));
        let (id, parts) = card(&tree);
        let dialogue = node(&tree, id);
        assert_eq!(dialogue.role(), Role::AlertDialog);
        assert_eq!(dialogue.label(), Some("A question"));
        assert_eq!(dialogue.description(), Some("Which host"));
        assert!(dialogue.is_modal());
        assert_eq!(
            parts.iter().map(|part| part.value()).collect::<Vec<_>>(),
            [
                Some("Which host"),
                Some("What a yes does"),
                Some("Enter — Go ahead")
            ]
        );
        assert_eq!(tree.focus, id);
    }

    /// The focus is where the keys go, and a password is published as the bullets the card draws.
    #[test]
    fn the_focus_is_where_the_keys_go() {
        let password = Asked {
            title: "Password".to_owned(),
            parts: vec![
                Part::Words("needs a password".to_owned()),
                Part::Entry {
                    name: "Password".to_owned(),
                    shows: "••".to_owned(),
                    password: true,
                },
            ],
        };
        let tree = Cards::default().tree("a.pdf", &password);
        let entry = node(&tree, tree.focus);
        assert_eq!(entry.role(), Role::PasswordInput);
        assert_eq!(entry.value(), Some("••"));

        let queues = Asked {
            title: "Print".to_owned(),
            parts: [("one", false), ("two", true)]
                .map(|(words, chosen)| Part::Row {
                    words: words.to_owned(),
                    chosen,
                })
                .to_vec(),
        };
        let tree = Cards::default().tree("a.pdf", &queues);
        assert_eq!(node(&tree, tree.focus).label(), Some("two"));
    }

    /// Another question moves the focus, and so does the same one asked again; typing into one, or
    /// a print that comes a page further, does not.
    #[test]
    fn a_question_that_follows_another_is_another_dialogue() {
        let mut cards = Cards::default();
        let first = cards.tree("a.pdf", &question("one")).focus;
        assert_eq!(cards.tree("a.pdf", &question("one")).focus, first);
        let second = cards.tree("a.pdf", &question("two")).focus;
        assert_ne!(second, first);
        cards.gone();
        assert_ne!(cards.tree("a.pdf", &question("two")).focus, second);

        let printing = |page: &str| Asked {
            title: "Print".to_owned(),
            parts: vec![Part::Status(page.to_owned())],
        };
        let at = cards.tree("a.pdf", &printing("page 1")).focus;
        assert_eq!(cards.tree("a.pdf", &printing("page 2")).focus, at);
    }
}
