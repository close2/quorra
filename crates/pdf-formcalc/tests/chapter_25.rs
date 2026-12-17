//! The examples of XFA 3.3 chapter 25 (pages 1060–1149), each run through the evaluator, with
//! the page its expected value is derived from beside it (ADR 2482). The chapter is cited and
//! paraphrased, and quoted in the prose where a reading turns on its words; the scripts below are
//! written out here, not copied as a listing.

#![expect(
    clippy::panic,
    reason = "a test asserts, and a failed assertion is its report"
)]

use std::collections::BTreeMap;

use pdf_formcalc::{Budget, Host, HostError, Segment, Stop, Value, run};

/// A form of named values: a path `A.B` is the key `A.B`, an occurrence `[n]` is part of the key,
/// and `[*]` is every key that begins with the name and `[`.
#[derive(Default)]
struct Form {
    fields: BTreeMap<String, Value>,
}

impl Form {
    fn with(fields: &[(&str, Value)]) -> Self {
        Self {
            fields: fields
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
        }
    }
}

impl Host for Form {
    type Node = String;

    fn resolve(&self, path: &[Segment]) -> Result<Vec<String>, HostError> {
        use pdf_formcalc::Occurrence;
        let name = path
            .iter()
            .map(|segment| segment.name.as_str())
            .collect::<Vec<_>>()
            .join(".");
        let last = path
            .last()
            .ok_or_else(|| HostError::Refused("an empty path".to_owned()))?;
        Ok(match last.occurrence {
            Occurrence::Every => self
                .fields
                .keys()
                .filter(|key| key.starts_with(&format!("{name}[")))
                .cloned()
                .collect(),
            Occurrence::At(at) => {
                let key = format!("{name}[{at}]");
                if self.fields.contains_key(&key) {
                    vec![key]
                } else {
                    vec![]
                }
            }
            _ => {
                if self.fields.contains_key(&name) {
                    vec![name]
                } else {
                    vec![]
                }
            }
        })
    }

    fn value(&self, node: &String) -> Value {
        self.fields.get(node).cloned().unwrap_or(Value::Null)
    }

    fn assign(&mut self, node: &String, value: Value) -> Result<(), HostError> {
        self.fields.insert(node.clone(), value);
        Ok(())
    }
}

fn eval(source: &str) -> Result<Value, Stop> {
    run(source, &mut Form::default(), Budget::CALCULATION)
}

fn number(source: &str) -> f64 {
    match eval(source) {
        Ok(Value::Number(n)) => n,
        other => panic!("{source:?} gave {other:?}, not a number"),
    }
}

fn text(source: &str) -> String {
    match eval(source) {
        Ok(Value::String(s)) => s,
        other => panic!("{source:?} gave {other:?}, not a string"),
    }
}

#[test]
fn an_expression_list_is_worth_its_last_expression() {
    // Page 1060 (Example 25.5): the list's value is the last expression's, here 10 * 3 + 5 * 4.
    assert!((number(r#"5 + 1 "Hello World" 10 * 3 + 5 * 4"#) - 50.0).abs() < 1e-9);
}

#[test]
fn a_function_the_subset_does_not_carry_is_refused_by_name_and_page() {
    // Example 25.5 calls Abs (page 1081), which is outside the census's subset.
    match eval(r#"5 + Abs(1) "Hello World" 10 * 3 + 5 * 4"#) {
        Err(Stop::Unsupported(what)) => {
            assert!(what.contains("Abs") && what.contains("1081"), "{what}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn operands_are_promoted_as_page_1061_says() {
    // Page 1061: a string that is no number becomes 0 in arithmetic, a null becomes 0, and a
    // string that is a number becomes that number.
    assert!((number(r#"(5 - "abc") * 3"#) - 15.0).abs() < 1e-9);
    assert!((number(r#""100" / 10"#) - 10.0).abs() < 1e-9);
    assert!((number("5 + null + 3") - 8.0).abs() < 1e-9);
    assert!((number(r#"if ("abc") then 10 else 20 endif"#) - 20.0).abs() < 1e-9);
}

#[test]
fn a_division_by_zero_ends_the_script_with_an_error() {
    // Page 1062: an intermediate infinity or NaN raises an error exception.
    assert!(matches!(eval("3 / 0 + 1"), Err(Stop::Exception(_))));
}

#[test]
fn a_function_is_declared_and_invoked() {
    // Page 1066 (Example 25.13).
    assert!(
        (number("func MyFunction(param1) do param1*param1 endfunc MyFunction(3)") - 9.0).abs()
            < 1e-9
    );
}

#[test]
fn a_for_loop_sums_a_series() {
    // Page 1073 (Example 25.28): the even numbers from 2 to 100 sum to 2550.
    let sum =
        number("var x var evensum=0 for x=2 upto 100 step 2 do evensum=evensum+x endfor evensum");
    assert!((sum - 2550.0).abs() < 1e-9);
}

#[test]
fn a_block_bounds_a_declaration() {
    // Page 1075: the redeclaration inside the block ends with it, so xxx is 3 again.
    assert!((number("var xxx=3 do var xxx=1 end xxx") - 3.0).abs() < 1e-9);
}

/// Example 25.31's script (page 1075), with its comments replaced by this test's own.
const SPANS: &str = "
D = 0
var A = 1
var B = 2
var C = 3
func MyFunction(param1) do param1*param1 endfunc
if (D < A) then
  var A = -1
  func MyFunction(param1) do param1/2 endfunc
  MyFunction(A)
  if (A < B) then
    var A = B + 2
    D = D + A
  endif
  var B = -2
  C = A - B
  if (A > B) then
    var B = A + 2
    D = D + B
  endif
  var C = A + B
  D = D + C
endif
";

#[test]
fn code_blocks_determine_the_span_of_declarations() {
    // Page 1075 (Example 25.31): D ends at 2, the outer C was set to 1 inside, and the sum of
    // the outer A, B, C and the object D is 6. The page's closing call of MyFunction(A) reaches
    // the original function, whose value for A = 1 is 1.
    let mut form = Form::with(&[("D", Value::Number(9.0))]);
    let sum = run(
        &format!("{SPANS} A + B + C + D"),
        &mut form,
        Budget::CALCULATION,
    )
    .unwrap();
    assert_eq!(sum, Value::Number(6.0));
    assert_eq!(form.fields["D"], Value::Number(2.0));
    let mut form = Form::with(&[("D", Value::Number(9.0))]);
    let called = run(
        &format!("{SPANS} MyFunction(A)"),
        &mut form,
        Budget::CALCULATION,
    )
    .unwrap();
    assert_eq!(called, Value::Number(1.0));
}

#[test]
fn sum_adds_its_arguments_and_the_occurrences_of_an_object() {
    // Page 1090 (Example 25.44).
    assert!((number("Sum(1, 2, 3, 4)") - 10.0).abs() < 1e-9);
    let amounts = [
        ("Amount[0]", Value::Number(1.0)),
        ("Amount[1]", Value::Number(2.0)),
        ("Amount[2]", Value::Number(4.0)),
        ("Amount[3]", Value::Number(8.0)),
    ];
    let mut form = Form::with(&amounts);
    assert_eq!(
        run("Sum(Amount[*])", &mut form, Budget::CALCULATION).unwrap(),
        Value::Number(15.0)
    );
    assert_eq!(
        run("Sum(Amount[2], Amount[3])", &mut form, Budget::CALCULATION).unwrap(),
        Value::Number(12.0)
    );
}

#[test]
fn has_value_is_false_for_a_blank_and_true_for_zero() {
    // Page 1117 (Example 25.70).
    assert!((number(r#"HasValue(" ")"#)).abs() < 1e-9);
    assert!((number("HasValue(0)") - 1.0).abs() < 1e-9);
    let mut form = Form::with(&[("Item", Value::String("x".to_owned()))]);
    assert_eq!(
        run("HasValue(Item)", &mut form, Budget::CALCULATION).unwrap(),
        Value::Number(1.0)
    );
    assert_eq!(
        run("HasValue(Missing)", &mut form, Budget::CALCULATION).unwrap(),
        Value::Number(0.0)
    );
}

#[test]
fn concat_joins_and_treats_null_as_empty() {
    // Pages 1122 and 1135 (Examples 25.74 and 25.86).
    assert_eq!(text(r#"Concat("ABC", "CDE")"#), "ABCCDE");
    assert_eq!(text(r#"Concat("Hello ", null, "world.")"#), "Hello world.");
    let mut form = Form::with(&[("Item", Value::String("ABC".to_owned()))]);
    assert_eq!(
        run(
            r#"Concat("XX", Item, "-01")"#,
            &mut form,
            Budget::CALCULATION
        )
        .unwrap(),
        Value::String("XXABC-01".to_owned())
    );
}

#[test]
fn replace_substitutes_or_deletes() {
    // Page 1132 (Example 25.83).
    assert_eq!(
        text(r#"Replace("it's a dog's life", "dog", "cat")"#),
        "it's a cat's life"
    );
    assert_eq!(
        text(r#"Replace("it's a dog's life", "dog's ")"#),
        "it's a life"
    );
}

#[test]
fn an_assignment_sets_the_object_and_is_worth_its_value() {
    // Page 1066: the value of an assignment is the value assigned.
    let mut form = Form::with(&[("Total", Value::Null), ("A", Value::Number(2.0))]);
    let value = run("Total = A * 21", &mut form, Budget::CALCULATION).unwrap();
    assert_eq!(value, Value::Number(42.0));
    assert_eq!(form.fields["Total"], Value::Number(42.0));
}

#[test]
fn a_runaway_loop_meets_the_step_budget() {
    // Page 380 recommends a means of ending a loop that seems never to end.
    let budget = Budget {
        steps: 1000,
        ..Budget::CALCULATION
    };
    let outcome = run(
        "var i = 0 while (1) do i = i + 1 endwhile",
        &mut Form::default(),
        budget,
    );
    assert_eq!(outcome, Err(Stop::Exceeded("step")));
}

#[test]
fn a_string_grown_past_the_budget_stops() {
    let budget = Budget {
        string_bytes: 16,
        ..Budget::CALCULATION
    };
    let outcome = run(
        r#"Concat("0123456789", "0123456789")"#,
        &mut Form::default(),
        budget,
    );
    assert_eq!(outcome, Err(Stop::Exceeded("string length")));
}

#[test]
fn recursion_meets_the_call_budget() {
    let outcome = eval("func f(n) do f(n) endfunc f(1)");
    assert_eq!(outcome, Err(Stop::Exceeded("function call depth")));
}

#[test]
fn nesting_deeper_than_the_parser_allows_is_refused() {
    let source = format!("{}1{}", "(".repeat(5000), ")".repeat(5000));
    assert!(matches!(eval(&source), Err(Stop::Parse(_))));
}

#[test]
fn a_method_call_and_the_undocumented_functions_are_refused_by_name() {
    assert!(matches!(eval("Item.foo()"), Err(Stop::Unsupported(_))));
    assert!(matches!(eval("Sqrt(4)"), Err(Stop::Unsupported(_))));
}

#[test]
fn a_user_function_may_take_a_name_no_built_in_has() {
    // Page 1076: "Built-in functions take precedence over user-defined functions", and chapter
    // 25 has no heading for `Eval()` or `MessageBox()` (the latter is `$host`'s method in
    // Example 25.32), so a function of either name is the script's own.
    assert_eq!(
        eval("func Eval(x) do x endfunc Eval(3)"),
        Ok(Value::Number(3.0))
    );
    assert_eq!(
        eval("func MessageBox(x) do x endfunc MessageBox(4)"),
        Ok(Value::Number(4.0))
    );
    // A name the chapter does document is still the built-in's.
    assert!(matches!(
        eval("func Abs(x) do x endfunc Abs(3)"),
        Err(Stop::Unsupported(_))
    ));
}

#[test]
fn a_long_chain_of_operators_is_refused_and_never_overflows_the_stack() {
    // The parser bounds how deep binary operators stand in the tree it builds, because a chain is
    // a tree one level deeper per operator and the evaluator and the drop walk it recursively. The run is on
    // a thread with the smallest stack a worker is likely to have, where an unbounded walk would
    // abort the process.
    let outcome = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            let chain = vec!["1"; 100_000].join(" + ");
            let mixed = vec!["1"; 100_000].join(" * 1 + ");
            (
                eval(&chain),
                eval(&mixed),
                eval(&vec!["1"; 150].join(" + ")),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(matches!(outcome.0, Err(Stop::Parse(_))), "{:?}", outcome.0);
    assert!(matches!(outcome.1, Err(Stop::Parse(_))), "{:?}", outcome.1);
    assert_eq!(
        outcome.2,
        Ok(Value::Number(150.0)),
        "a chain inside the bound still runs"
    );
}

/// `n` parenthesised levels, each the level inside it followed by the chains `ops` names, `k`
/// operators each: the shape whose depth is the sum of every level's chains.
fn nested(n: usize, ops: &[&str], k: usize) -> String {
    let mut script = "1".to_owned();
    for _ in 0..n {
        let mut level = script;
        for op in ops {
            level.push_str(&format!(" {op} 1").repeat(k));
        }
        script = format!("({level})");
    }
    script
}

#[test]
fn nested_chains_are_refused_by_the_depth_of_their_operators_and_never_overflow_the_stack() {
    // A chain whose first operand is a parenthesised chain is as deep as the two summed, though
    // neither chain is long: the bound is on the tree's depth (`MAX_OPERATOR_DEPTH`, ADR 2482),
    // so thirty levels of two hundred `+` and twenty levels of six chains of 199 are refused on a
    // small stack where an unbounded walk would abort the process.
    let outcome = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            let six = ["*", "+", "<", "==", "&", "|"];
            (
                eval(&nested(30, &["+"], 200)),
                eval(&nested(20, &six, 199)),
                eval(&nested(25, &["+"], 8)),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(matches!(outcome.0, Err(Stop::Parse(_))), "{:?}", outcome.0);
    assert!(matches!(outcome.1, Err(Stop::Parse(_))), "{:?}", outcome.1);
    assert_eq!(
        outcome.2,
        Ok(Value::Number(201.0)),
        "twenty-five levels of eight, two hundred deep, still run"
    );
}

#[test]
fn a_foreach_with_no_arguments_does_not_parse() {
    // Page 1073, production 96: `'foreach' Identifier 'in' '(' ArgumentList ')'`, whose
    // `ArgumentList` (production 102) is at least one simple expression, and "The argument list
    // cannot be empty". A function call's list is optional (production 100), and stays so.
    assert!(matches!(
        pdf_formcalc::parse::parse("foreach x in () do 1 endfor"),
        Err(pdf_formcalc::parse::ParseError::Unexpected(_, _))
    ));
    assert!((number("foreach x in (1) do x endfor") - 1.0).abs() < 1e-9);
}

#[test]
fn an_eight_digit_escape_is_one_character() {
    // Page 1055, production 7: `'\' 'U'` and eight hexadecimal digits is an escaped character,
    // and page 1054 takes "the longest possible sequence of characters as the next input
    // element", so all eight are read: U+1F600 is one character.
    assert_eq!(text(r#""\U0001F600""#), "\u{1F600}");
    // Four digits followed by anything but four more are production 7's first alternative.
    assert_eq!(text(r#""\U0041X""#), "AX");
    assert_eq!(text(r#""\U004142""#), "A42");
    // `\u` is the six characters page 1055's prose describes, whatever follows.
    assert_eq!(text(r#""\u0001F600""#), "\u{1}F600");
    // Eight digits past U+10FFFF name no character.
    assert_eq!(
        eval(r#""\U00110000""#),
        Err(Stop::Parse(pdf_formcalc::parse::ParseError::Lex(
            pdf_formcalc::lex::LexError::NoCharacter(1)
        )))
    );
}

#[test]
fn break_and_continue_have_the_value_zero() {
    // Pages 1071 and 1072: "The value of the break expression is always the value zero (0)", and
    // the same of `continue`; page 1073 gives a loop "The value of the last expression list that
    // was evaluated". The list that ended in one of them is worth 0.
    let ends_in_continue = "foreach x in (1, 2) do if (x == 2) then continue endif x endfor";
    assert_eq!(eval(ends_in_continue), Ok(Value::Number(0.0)));
    let ends_in_break = "foreach x in (1, 2) do x if (x == 2) then break endif endfor";
    assert_eq!(eval(ends_in_break), Ok(Value::Number(0.0)));
    // A later iteration that completes gives the loop its own value again.
    let continues_then_ends = "foreach x in (1, 2) do if (x == 1) then continue endif x endfor";
    assert_eq!(eval(continues_then_ends), Ok(Value::Number(2.0)));
    let in_a_while = "var i = 0 while (i < 3) do i = i + 1 if (i == 3) then break endif i endwhile";
    assert_eq!(eval(in_a_while), Ok(Value::Number(0.0)));
    let in_a_for = "for i = 1 upto 3 do if (i == 3) then continue endif i endfor";
    assert_eq!(eval(in_a_for), Ok(Value::Number(0.0)));
}

#[test]
fn has_value_reads_white_space_as_production_3() {
    // Page 1117: "A non-blank value will contain characters other than white spaces", and page
    // 1055's production 3 defines white space as tab, vertical tab, form feed and space.
    assert!((number("HasValue(\"\t \u{b}\u{c}\")")).abs() < 1e-9);
    // A NO-BREAK SPACE and an ideographic space are characters other than those.
    assert!((number("HasValue(\"\u{a0}\")") - 1.0).abs() < 1e-9);
    assert!((number("HasValue(\"\u{3000}\")") - 1.0).abs() < 1e-9);
    // Production 4 defines line terminators apart from white space.
    assert!((number("HasValue(\"\n\")") - 1.0).abs() < 1e-9);
}

/// A host whose every answer is one error, to see the stop each kind becomes.
struct Failing(HostError);

impl Host for Failing {
    type Node = ();

    fn resolve(&self, _: &[Segment]) -> Result<Vec<()>, HostError> {
        match &self.0 {
            HostError::Refused(_) => Ok(vec![()]),
            other => Err(other.clone()),
        }
    }

    fn value(&self, (): &()) -> Value {
        Value::Null
    }

    fn assign(&mut self, (): &(), _: Value) -> Result<(), HostError> {
        Err(self.0.clone())
    }
}

#[test]
fn a_host_s_error_stops_the_script_as_its_kind() {
    let stop = |error: HostError| run("Item = 1", &mut Failing(error), Budget::CALCULATION);
    assert_eq!(
        stop(HostError::Refused("a subform holds no value".to_owned())),
        Err(Stop::Refused("a subform holds no value".to_owned()))
    );
    assert_eq!(
        stop(HostError::Exceeded(
            "a run of more than 3 questions".to_owned()
        )),
        Err(Stop::HostLimit("a run of more than 3 questions".to_owned()))
    );
    assert_eq!(
        stop(HostError::Unsupported(
            "the class separator `.#`".to_owned()
        )),
        Err(Stop::Unsupported("the class separator `.#`".to_owned()))
    );
    let said = Stop::HostLimit("a run of more than 3 questions".to_owned()).to_string();
    assert!(!said.contains("not evaluated"), "{said}");
}
