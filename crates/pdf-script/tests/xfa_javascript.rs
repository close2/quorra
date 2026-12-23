//! An XFA form's JavaScript run against a host that answers for a small form (ADR 2545).
//!
//! The form is a `Receipt` subform holding `Units`, `Price` and `Total`, and a `Detail` subform
//! holding two `Row`s; every expected value is one the script computes from the values this host
//! states, or a sentence the object model is documented to refuse with (XFA 3.3 pages 106–107 and
//! 412–415).

#![cfg(feature = "engine")]
#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use pdf_model::xfa::{Occurrence, Scalar, Step};
use pdf_script::Budget;
use pdf_script::xfa::{FormHost, FormRan, FormRealm, MAX_NODES_HELD, som};

/// Container numbers: 0 `Receipt`, 1 `Units`, 2 `Price`, 3 `Total`, 4 `Detail`, 5 and 6 its two
/// `Row`s.
const NAMES: [&str; 7] = ["Receipt", "Units", "Price", "Total", "Detail", "Row", "Row"];
/// Each container's parent.
const PARENTS: [Option<u32>; 7] = [None, Some(0), Some(0), Some(0), Some(0), Some(4), Some(4)];

/// A form held in this test, which counts what it was asked.
#[derive(Debug)]
struct Receipt {
    values: RefCell<Vec<Scalar>>,
    asked: RefCell<usize>,
    assigned: RefCell<Vec<(u32, Scalar)>>,
}

impl Receipt {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            values: RefCell::new(vec![
                Scalar::Null,
                Scalar::Number(5.0),
                Scalar::Number(3.0),
                Scalar::Null,
                Scalar::Null,
                Scalar::Text("a".to_owned()),
                Scalar::Text("b".to_owned()),
            ]),
            asked: RefCell::new(0),
            assigned: RefCell::new(Vec::new()),
        })
    }

    /// Counts a question.
    fn ask(&self) {
        let mut asked = self.asked.borrow_mut();
        *asked = asked.saturating_add(1);
    }

    /// The children of `parent` called `name`, in document order.
    fn children(parent: Option<u32>, name: &str) -> Vec<u32> {
        (0u32..7)
            .filter(|&node| PARENTS[node as usize] == parent && NAMES[node as usize] == name)
            .collect()
    }
}

impl FormHost for Receipt {
    fn resolve(&self, from: Option<u32>, path: &[Step]) -> Result<Vec<u32>, String> {
        self.ask();
        let Some((first, rest)) = path.split_first() else {
            return Ok(Vec::new());
        };
        if first.name.starts_with('$') && first.name != "$" {
            return Err(format!(
                "the qualified reference {} (page 114) other than $",
                first.name
            ));
        }
        // The script's container is `Total`; a search from it finds its siblings, then the root.
        if first.name == "Many" {
            return Ok(match first.occurrence {
                Occurrence::At(n) => vec![u32::try_from(n).unwrap_or(0).saturating_add(1000)],
                _ => Vec::new(),
            });
        }
        let mut current = match (from, first.name.as_str()) {
            (_, "$") => vec![from.unwrap_or(3)],
            (Some(base), name) => Self::children(Some(base), name),
            (None, name) => {
                let siblings = Self::children(Some(0), name);
                if siblings.is_empty() {
                    Self::children(None, name)
                } else {
                    siblings
                }
            }
        };
        if first.name != "$" {
            current = select(&current, first.occurrence);
        }
        for step in rest {
            let next: Vec<u32> = current
                .iter()
                .flat_map(|&node| Self::children(Some(node), &step.name))
                .collect();
            current = select(&next, step.occurrence);
        }
        Ok(current)
    }

    fn value(&self, node: u32) -> Result<Scalar, String> {
        self.ask();
        Ok(self
            .values
            .borrow()
            .get(node as usize)
            .cloned()
            .unwrap_or(Scalar::Null))
    }

    fn assign(&self, node: u32, value: Scalar) -> Result<(), String> {
        self.ask();
        if !(1..=3).contains(&node) {
            return Err("the container takes no value".to_owned());
        }
        self.assigned.borrow_mut().push((node, value.clone()));
        if let Some(slot) = self.values.borrow_mut().get_mut(node as usize) {
            *slot = value;
        }
        Ok(())
    }
}

/// The matches an occurrence selects; an omitted index takes the first.
fn select(matches: &[u32], occurrence: Occurrence) -> Vec<u32> {
    match occurrence {
        Occurrence::Every => matches.to_vec(),
        Occurrence::At(index) => usize::try_from(index)
            .ok()
            .and_then(|index| matches.get(index).copied())
            .into_iter()
            .collect(),
        Occurrence::Same | Occurrence::Relative(_) => {
            matches.first().copied().into_iter().collect()
        }
    }
}

/// Runs `script` as `Total`'s.
fn run(realm: &mut FormRealm, host: &Rc<Receipt>, script: &str) -> FormRan {
    let shared: Rc<dyn FormHost> = Rc::clone(host) as Rc<dyn FormHost>;
    realm.run(script, 3, shared, Budget::FIELD_EVENT.steps)
}

fn realm() -> FormRealm {
    FormRealm::new(Budget::FIELD_EVENT).expect("a realm is built")
}

/// Page 106's `rawValue`, page 413's naked references, and page 379's value of a calculation.
#[test]
fn a_calculation_multiplies_two_fields_by_their_naked_names() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(&mut realm, &host, "Units.rawValue * Price.rawValue");
    assert_eq!(ran.outcome, Ok(Scalar::Number(15.0)));
    let ran = run(
        &mut realm,
        &host,
        "this.rawValue = Receipt.Units.rawValue + 1;",
    );
    assert_eq!(ran.outcome, Ok(Scalar::Number(6.0)));
    assert_eq!(
        host.assigned.borrow().as_slice(),
        &[(3, Scalar::Number(6.0))]
    );
    let ran = run(
        &mut realm,
        &host,
        "if (Total.isNull) { 1 } else { Total.rawValue * 2 }",
    );
    assert_eq!(ran.outcome, Ok(Scalar::Number(12.0)));
}

/// Page 379's "evaluated as a function": a top level that returns is a function's body, and its
/// locals do not outlive it; a global of a script's own does (page 414).
#[test]
fn a_script_that_returns_is_a_function_and_a_global_persists() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(&mut realm, &host, "var n = Units.rawValue; return n + 2;");
    assert_eq!(ran.outcome, Ok(Scalar::Number(7.0)));
    run(&mut realm, &host, "kept = 41;")
        .outcome
        .expect("a global is set");
    assert_eq!(
        run(&mut realm, &host, "kept + 1").outcome,
        Ok(Scalar::Number(42.0))
    );
    assert_eq!(
        run(&mut realm, &host, "undefined").outcome,
        Ok(Scalar::Null)
    );
    assert_eq!(
        run(&mut realm, &host, "true").outcome,
        Ok(Scalar::Number(1.0))
    );
}

/// Page 107: `resolveNode` and `resolveNodes` take an expression in a string, on `xfa` and on a
/// container.
#[test]
fn resolve_node_and_resolve_nodes_take_a_som_expression() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(
        &mut realm,
        &host,
        "xfa.resolveNode(\"Detail.Row[1]\").rawValue",
    );
    assert_eq!(ran.outcome, Ok(Scalar::Text("b".to_owned())));
    let ran = run(
        &mut realm,
        &host,
        "var rows = Detail.resolveNodes(\"Row[*]\"); rows.length + ':' + rows.item(0).rawValue + rows.item(1).rawValue + (rows.item(2) === null)",
    );
    assert_eq!(ran.outcome, Ok(Scalar::Text("2:abtrue".to_owned())));
    let ran = run(&mut realm, &host, "$xfa.resolveNode(\"Nothing\") === null");
    assert_eq!(ran.outcome, Ok(Scalar::Number(1.0)));
    let ran = run(&mut realm, &host, "xfa.resolveNode(\"Detail.Row[*]\")");
    let refused = ran.outcome.expect_err("two containers are not one");
    assert!(refused.contains("resolveNodes"), "{refused}");
}

/// Everything outside the subset is refused by name, a refusal the script caught included, and a
/// container is never assigned by its name (page 106).
#[test]
fn what_the_object_model_does_not_offer_is_refused_by_name() {
    let (mut realm, host) = (realm(), Receipt::new());
    for (script, named) in [
        ("xfa.host.messageBox('hello')", "xfa.host"),
        ("this.presence = 'hidden'", "presence"),
        ("Units.formattedValue", "formattedValue"),
        ("$form.Receipt.Units.rawValue", "$form"),
        ("Units = 4", "Units names a container"),
        ("try { xfa.event.newText } catch (e) {} 5", "$event"),
        ("xfa.resolveNode('Receipt..Units')", "descendant"),
        ("Units + 1", "valueOf"),
    ] {
        let ran = run(&mut realm, &host, script);
        let refused = ran.outcome.expect_err(script);
        assert!(refused.contains(named), "{script}: {refused}");
    }
    assert!(
        host.assigned.borrow().is_empty(),
        "nothing refused was assigned"
    );
}

/// A script that never ends is stopped inside the realm, and reports itself past what it was
/// handed so that the activation it belongs to ends there (page 380); the realm runs the next one.
#[test]
fn a_script_that_never_ends_is_stopped_and_the_realm_goes_on() {
    let (mut realm, host) = (realm(), Receipt::new());
    for script in [
        "for (;;) {}",
        "while (true) { for (var i = 0; i < 90000; i++) {} }",
        "function f() { return f(); } f()",
        "'x'.repeat(1 << 30)",
    ] {
        let began = Instant::now();
        let ran = realm.run(script, 3, Rc::clone(&host) as Rc<dyn FormHost>, 1_000_000);
        assert!(ran.outcome.is_err(), "{script}");
        assert!(
            ran.steps > 1_000_000,
            "{script} reports itself over: {}",
            ran.steps
        );
        // The claim is the count above: the realm stopped the script at its step budget. The
        // clock is a hang guard only — a step count does not shrink with a loaded processor, and
        // eight tests to one processor stretch the million steps by the same factor (ADR 5070).
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "{script} took {:?}",
            began.elapsed()
        );
    }
    assert_eq!(
        run(&mut realm, &host, "Units.rawValue").outcome,
        Ok(Scalar::Number(5.0))
    );
}

/// A script handed every step and every loop iteration there is is stopped by the realm's wall
/// clock, and says so.
///
/// Both limits are lifted, not only the steps: Boa counts loop iterations per call frame
/// (`Budget::loop_iterations`), so the two nested loops below share one count, and under
/// `FIELD_EVENT`'s hundred thousand that count and the clock race — on a machine that runs a
/// hundred thousand iterations inside the 100 ms the loop limit ends the run first (ADR 4520).
#[test]
fn a_script_that_spends_no_limit_but_time_is_stopped_by_the_clock() {
    let host = Receipt::new();
    let mut realm = FormRealm::new(Budget {
        steps: u64::MAX,
        loop_iterations: u64::MAX,
        ..Budget::FIELD_EVENT
    })
    .expect("a realm is built");
    let began = Instant::now();
    let ran = realm.run(
        "for (var i = 0; i < 90000; i++) { for (var j = 0; j < 90000; j++) {} }",
        3,
        Rc::clone(&host) as Rc<dyn FormHost>,
        u64::MAX,
    );
    let stopped = ran.outcome.expect_err("the clock stops it");
    assert!(stopped.contains("wall-time budget of 100 ms"), "{stopped}");
    // Here time is the claim (ADR 5022's class): the budget is a wall clock, so the stop is due
    // a hundred milliseconds after the start however the processor is shared, and two seconds is
    // twenty times that — where the loop left to itself runs 8.1e9 iterations (ADR 5070).
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
}

/// The containers one run may hold an object for are bounded before the object is made, and the
/// questions a script puts are one a name a run.
#[test]
fn the_containers_and_the_questions_of_a_run_are_bounded() {
    // Both bounds here are counts, so the wall clock is held out of their way: a thousand questions
    // took longer than `FIELD_EVENT`'s 100 ms with eight tests to one processor (ADR 4998).
    let host = Receipt::new();
    let mut realm = FormRealm::new(Budget {
        wall: Duration::from_mins(1),
        ..Budget::FIELD_EVENT
    })
    .expect("a realm is built");
    run(
        &mut realm,
        &host,
        "var s = 0; for (var i = 0; i < 1000; i++) { s += Units.rawValue; } s",
    )
    .outcome
    .expect("a loop over a naked reference runs");
    let asked = *host.asked.borrow();
    assert!(
        asked < 1100,
        "a name is resolved once a run and its value read each time: {asked}"
    );
    // A host of more containers than a run holds objects for: `Many[n]` is container 1000 + n.
    // The script's own container is one of those a run holds.
    let mut wide = FormRealm::new(Budget {
        wall: Duration::from_mins(1),
        ..Budget::FIELD_EVENT
    })
    .expect("a realm is built");
    let script = format!(
        "for (var i = 0; i <= {MAX_NODES_HELD}; i++) {{ xfa.resolveNode('Many[' + i + ']'); }} 1"
    );
    let ran = wide.run(&script, 3, Rc::clone(&host) as Rc<dyn FormHost>, u64::MAX);
    let refused = ran.outcome.expect_err("one container past the bound");
    assert!(
        refused.contains(&format!("more than {MAX_NODES_HELD} containers")),
        "{refused}"
    );
    let script = format!(
        "for (var i = 1; i < {MAX_NODES_HELD}; i++) {{ xfa.resolveNode('Many[' + i + ']'); }} 1"
    );
    let ran = wide.run(&script, 3, Rc::clone(&host) as Rc<dyn FormHost>, u64::MAX);
    assert_eq!(
        ran.outcome,
        Ok(Scalar::Number(1.0)),
        "at the bound, `this` included"
    );
}

/// The expression parser's bounds and refusals (pages 94–105).
#[test]
fn a_som_expression_in_a_string_is_read_within_its_bounds() {
    let steps = som("$.Detail.Row[+1]").expect("an expression");
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[2].occurrence, Occurrence::Relative(1));
    assert_eq!(
        som("Row[-2]").expect("a step")[0].occurrence,
        Occurrence::Relative(-2)
    );
    assert!(som(&vec!["a"; 65].join(".")).is_err(), "65 names");
    assert!(som(&vec!["a"; 64].join(".")).is_ok(), "64 names");
    assert!(som(&"n".repeat(4097)).is_err(), "a name of 4097 bytes");
    // XFA 3.3 page 105: escapes "distinguish a period used in a name from a period used as an object
    // separator", so this is one step (ADR 9650).
    let escaped = som("a\\.b").expect("an escaped period");
    assert_eq!(escaped.len(), 1);
    assert_eq!(escaped[0].name, "a.b");
    for refused in [
        "a..b",
        "a.#field",
        "a.[x > 1]",
        "a\\b",
        "a\\",
        "a[",
        "a[x]",
        "a.",
        "",
    ] {
        assert!(som(refused).is_err(), "{refused}");
    }
}

/// ECMA-262 section 8.4: a promise's reaction and an `async` function's continuation are performed
/// once no execution context is running, which the realm makes the moment the script returns, so an assignment made after an `await` reaches the
/// host; the calculation's value is still the script's completion value (page 379), which a job
/// run afterwards does not change (ADR 4517).
#[test]
fn a_continuation_runs_before_the_run_ends_and_its_assignment_reaches_the_host() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(
        &mut realm,
        &host,
        "(async function () { await 0; Total.rawValue = Units.rawValue * 2; })(); 7",
    );
    assert_eq!(ran.outcome, Ok(Scalar::Number(7.0)));
    assert_eq!(
        host.assigned.borrow().as_slice(),
        &[(3, Scalar::Number(10.0))]
    );
}

/// A chain of reactions each of which enqueues the next is stopped by the wall budget the script
/// runs under, reports itself over, and the realm goes on.
#[test]
fn a_chain_of_reactions_that_never_ends_is_stopped_and_the_realm_goes_on() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(
        &mut realm,
        &host,
        "function again() { Promise.resolve().then(again); } again(); 1",
    );
    assert!(
        ran.outcome
            .as_ref()
            .is_err_and(|sentence| sentence.starts_with("the script was stopped")),
        "{ran:?}"
    );
    assert!(ran.steps > Budget::FIELD_EVENT.steps, "{ran:?}");
    assert_eq!(
        run(&mut realm, &host, "Units.rawValue").outcome,
        Ok(Scalar::Number(5.0))
    );
}

/// A rejection nothing handled is the run's refusal sentence, the one place an XFA run says what
/// its value rests on (ADR 4518).
#[test]
fn a_rejection_nothing_handled_is_the_runs_sentence() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(
        &mut realm,
        &host,
        "(async function () { await 0; throw new Error('lost'); })(); 1",
    );
    assert!(
        ran.outcome.as_ref().is_err_and(|sentence| sentence
            .starts_with("a promise was rejected and nothing handled it")
            && sentence.contains("lost")),
        "{ran:?}"
    );
}

/// The reason a rejection nothing handled carries is the script's own words, and it is cut as a
/// thrown value's text is before it becomes the run's sentence (ADR 4392's thousand and
/// twenty-four characters, ADR 4520): a script cannot make the sentence a host shows as long as a
/// string it can build.
#[test]
fn a_rejections_reason_is_cut_as_a_thrown_values_text_is() {
    let (mut realm, host) = (realm(), Receipt::new());
    let ran = run(
        &mut realm,
        &host,
        "(async function () { await 0; throw 'x'.repeat(100000); })(); 1",
    );
    let sentence = ran
        .outcome
        .expect_err("the rejection is the run's sentence");
    assert!(
        sentence.starts_with("a promise was rejected and nothing handled it"),
        "{sentence:.200}"
    );
    assert!(
        sentence.chars().count() <= 1024 + 100,
        "{} characters",
        sentence.chars().count()
    );
}

/// XFA 3.3 page 107: a relative reference is for "the methods of the $xfa object or the current
/// container (which is accessible as the this object)", and any other node's method takes page 90's
/// basic references, a path down from it. So `this.resolveNode` searches as `xfa.resolveNode` does,
/// and a container the script was handed reads within itself (ADR 9217).
#[test]
fn the_current_containers_resolve_node_searches_as_xfas_does() {
    let (mut realm, host) = (realm(), Receipt::new());
    for (script, expected, why) in [
        (
            "this.resolveNode('Units').rawValue",
            5.0,
            "Units is Total's sibling, which page 114's search finds from Total",
        ),
        (
            "this.resolveNodes('Units').length",
            1.0,
            "the list holds the one container the search finds, not an empty list of Total's \
             children",
        ),
        (
            "this.resolveNode('Units') === xfa.resolveNode('Units') ? 1 : 0",
            1.0,
            "the current container's method and xfa's name the same container",
        ),
        (
            "xfa.resolveNode('Detail').resolveNode('Units') === null ? 1 : 0",
            1.0,
            "Detail is not the current container: its method reads Detail's children, and it has \
             no Units",
        ),
        (
            "xfa.resolveNode('Detail').resolveNodes('Row[*]').length",
            2.0,
            "a basic reference from Detail names its two rows (page 91's [*])",
        ),
    ] {
        assert_eq!(
            run(&mut realm, &host, script).outcome,
            Ok(Scalar::Number(expected)),
            "{script}: {why}"
        );
    }
}

/// Page 413: "this.y can be referred to simply as y". The members the realm offers on `this` are
/// reached by their names alone, read and assigned as `this.<name>` is, ahead of a container
/// SOM's search would find by that name (ADR 8006).
#[test]
fn a_naked_member_of_the_current_container_is_its_own() {
    let (mut realm, host) = (realm(), Receipt::new());
    let units: Rc<dyn FormHost> = Rc::clone(&host) as Rc<dyn FormHost>;
    let ran = realm.run("rawValue * 2", 1, units, Budget::FIELD_EVENT.steps);
    assert_eq!(ran.outcome, Ok(Scalar::Number(10.0)));
    assert_eq!(
        run(&mut realm, &host, "isNull").outcome,
        Ok(Scalar::Number(1.0)),
        "Total holds nothing"
    );
    assert_eq!(
        run(
            &mut realm,
            &host,
            "resolveNodes('$').length + resolveNode('Units').rawValue"
        )
        .outcome,
        Ok(Scalar::Number(6.0)),
        "the naked resolveNode is this.resolveNode, which searches from Total and finds its \
         sibling Units (page 107)"
    );
    assert_eq!(
        run(&mut realm, &host, "rawValue = 7; rawValue").outcome,
        Ok(Scalar::Number(7.0))
    );
    assert_eq!(
        host.assigned.borrow().as_slice(),
        &[(3, Scalar::Number(7.0))]
    );
}

/// A container's number and a list's index are held by the realm against the object's identity,
/// so a script can neither find one on the object, nor rewrite it, nor hand a list to a
/// container's method as its `this` or the other way round (ADR 8007).
#[test]
fn no_script_reads_or_rewrites_a_containers_number() {
    let (mut realm, host) = (realm(), Receipt::new());
    for script in [
        "Reflect.ownKeys(Detail).length === 0",
        "Object.getOwnPropertySymbols(xfa.resolveNodes('Detail.Row[*]')).length === 0",
        "Object.defineProperty(Units, Reflect.ownKeys(Units)[0] || 'x', {value: 9}); \
         Units.rawValue === 5",
    ] {
        assert_eq!(
            run(&mut realm, &host, script).outcome,
            Ok(Scalar::Number(1.0)),
            "{script}"
        );
    }
    for (script, named) in [
        (
            "xfa.resolveNode.call(xfa.resolveNodes('Nothing'), '$')",
            "a container's method called on something that is not one",
        ),
        (
            "Detail.resolveNodes('Row[*]').item.call(Detail, 0)",
            "a list's item called on something that is not a list",
        ),
    ] {
        let refused = run(&mut realm, &host, script).outcome.expect_err(script);
        assert!(refused.contains(named), "{script}: {refused}");
    }
}

/// A run is charged every slice it polled, the last included, and a refusal its script caught
/// does not wipe the count: the activation's steps are drawn down by every run (page 380, ADR
/// 8008).
#[test]
fn every_run_reports_the_steps_it_spent() {
    // The steps are this test's subject, so the wall bound is out of a loaded machine's reach.
    let mut realm = FormRealm::new(Budget {
        wall: Duration::from_mins(1),
        ..Budget::FIELD_EVENT
    })
    .expect("a realm is built");
    let host = Receipt::new();
    let ran = run(&mut realm, &host, "1 + 1");
    assert_eq!(ran.outcome, Ok(Scalar::Number(2.0)));
    assert!(
        ran.steps > 0 && ran.steps <= Budget::FIELD_EVENT.steps,
        "{}",
        ran.steps
    );
    let ran = run(
        &mut realm,
        &host,
        "for (var i = 0; i < 5000; i++); try { Units.formattedValue } catch (e) {} 1",
    );
    let refused = ran.outcome.expect_err("the caught refusal is the run's");
    assert!(refused.contains("formattedValue"), "{refused}");
    assert!(ran.steps >= 4096, "{}", ran.steps);

    let short: Rc<dyn FormHost> = Rc::clone(&host) as Rc<dyn FormHost>;
    let ran = realm.run("1 + 1", 3, short, 10);
    assert_eq!(ran.outcome, Ok(Scalar::Number(2.0)));
    assert_eq!(
        ran.steps, 10,
        "a run that finished is charged what it was handed at most"
    );
}
