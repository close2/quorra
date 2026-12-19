//! The two checks a hand-written header owes beyond names and numbers: each prototype's types, and
//! each `#[repr(C)]` structure's layout (review 2342's H07, ADR 8760).
//!
//! Shared by `viewer-ffi` and `pdf-vfs-ffi` through `#[path]`, because the two headers are written
//! the same way and drift the same way. A width, a signedness, a pointer's depth or its constness
//! changed on one side only is a program that compiles and links against the header and reads the
//! wrong bytes. The name checks beside this one cannot see that, and the compiler cannot either,
//! because nothing generates one side from the other.
//!
//! **Prototypes** are compared as text, in Rust's spelling. A C parameter type is rewritten through
//! a fixed table: the `<stdint.h>` widths, `size_t`, `bool`, `float`, `char` and each `typedef` the
//! header declares, with every `*` becoming `*const` or `*mut` by the `const` that qualifies what
//! it points at. The result must equal the Rust parameter's type exactly. The one normalisation on
//! the Rust side is `c_int` to `i32`: the header states `int32_t` for every status, and `c_int` is
//! 32 bits on every target this program builds for, which the layout check's compiler confirms.
//!
//! **Layouts** are measured by the C compiler. A generated program prints `sizeof`, `_Alignof` and
//! every `offsetof` of each structure, and the Rust side prints `size_of`, `align_of` and
//! `offset_of!` for the same names, so a reordered, widened or forgotten field differs in a line.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

/// A function's return type and its parameter types, in Rust's spelling. A `void` return is the
/// empty string, as a Rust function with no `->` is.
pub(crate) type Signature = (String, Vec<String>);

/// Removes every `/* … */` and `// …` comment, so that prose naming a function is not read as
/// its declaration.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("/*") {
        out.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, tail)| tail);
    }
    out.push_str(rest);
    // Preprocessor lines go too: a `#define` before a prototype is no part of its return type.
    out.lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The words and the stars of a C declaration, in order.
fn c_tokens(text: &str) -> Vec<String> {
    text.replace('*', " * ")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// A C type, without its parameter name, in Rust's spelling; `None` for a type the table does not
/// name, which the caller reports.
fn rust_spelling(tokens: &[String], typedefs: &BTreeMap<&str, &str>) -> Option<String> {
    let mut base: Option<String> = None;
    let mut constant = false;
    let mut stars = Vec::new();
    for token in tokens {
        match token.as_str() {
            "const" if base.is_none() || stars.is_empty() => constant = true,
            // A `const` after a star qualifies that pointer, which is what the next star points at.
            "const" => {
                if let Some(last) = stars.last_mut() {
                    *last = true;
                }
            }
            "*" => stars.push(false),
            word => {
                let primitive = match word {
                    "size_t" => "usize",
                    "uint8_t" => "u8",
                    "uint16_t" => "u16",
                    "uint32_t" => "u32",
                    "uint64_t" => "u64",
                    "int16_t" => "i16",
                    "int32_t" => "i32",
                    "int64_t" => "i64",
                    "float" => "f32",
                    "double" => "f64",
                    "bool" => "bool",
                    "char" => "c_char",
                    "void" => "c_void",
                    other => typedefs.get(other).copied()?,
                };
                base = Some(primitive.to_owned());
            }
        }
    }
    let mut spelled = base?;
    // Inside out: the first star points at the base, qualified by the base's `const`; each later
    // star points at the pointer before it, qualified by the `const` after that star.
    let mut pointee_const = constant;
    for qualified in stars {
        spelled = format!(
            "{} {spelled}",
            if pointee_const { "*const" } else { "*mut" }
        );
        pointee_const = qualified;
    }
    Some(spelled)
}

/// Every `name(…);` prototype the header declares whose name starts with `prefix`, in Rust's
/// spelling.
///
/// # Panics
///
/// On a parameter or a return type the table does not name, which is a type this check has to
/// be taught before it can vouch for the function.
#[must_use]
pub(crate) fn prototypes(
    header: &str,
    prefix: &str,
    typedefs: &BTreeMap<&str, &str>,
) -> BTreeMap<String, Signature> {
    let text = without_comments(header);
    let mut found = BTreeMap::new();
    for statement in text.split(';') {
        let statement = statement.trim();
        let Some((head, rest)) = statement.split_once('(') else {
            continue;
        };
        // What follows the last brace: an `extern "C" {` or a structure's `}` is not the
        // declaration's.
        let head = head.rsplit(['{', '}']).next().unwrap_or(head);
        let Some(parameters) = rest.strip_suffix(')') else {
            continue;
        };
        let head_tokens = c_tokens(head);
        let Some((name, returned)) = head_tokens.split_last() else {
            continue;
        };
        if !name.starts_with(prefix) || head.contains("typedef") {
            continue;
        }
        let returned = match returned {
            [only] if only == "void" => String::new(),
            other => {
                let spelled = rust_spelling(other, typedefs);
                assert!(
                    spelled.is_some(),
                    "{name}: a return type the table does not name"
                );
                spelled.unwrap_or_default()
            }
        };
        let mut types = Vec::new();
        for parameter in parameters.split(',') {
            let tokens = c_tokens(parameter);
            if tokens.is_empty() || tokens == ["void"] {
                continue;
            }
            // The last word is the parameter's name where a type stands before it.
            let declared_type = match tokens.split_last() {
                Some((last, before)) if !before.is_empty() && last != "*" && last != "const" => {
                    before
                }
                _ => tokens.as_slice(),
            };
            let spelled = rust_spelling(declared_type, typedefs);
            assert!(
                spelled.is_some(),
                "{name}: a parameter type the table does not name: {parameter}"
            );
            types.push(spelled.unwrap_or_default());
        }
        found.insert(name.clone(), (returned, types));
    }
    found
}

/// A Rust type as the comparison spells it: one space between words, the `ffi` paths dropped and
/// `c_int` read as the `i32` it is on every target here.
fn rust_normal(text: &str) -> String {
    let spaced = text
        .replace("std::ffi::", "")
        .replace("core::ffi::", "")
        .replace("std::os::raw::", "");
    spaced
        .split_whitespace()
        .map(|word| if word == "c_int" { "i32" } else { word })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every `#[unsafe(no_mangle)]` function in the Rust source, in the same spelling.
///
/// # Panics
///
/// On an exported function whose declaration is not `fn name(…) [-> T] {`, which this reader
/// would have to be taught.
#[must_use]
pub(crate) fn exported_signatures(source: &str) -> BTreeMap<String, Signature> {
    let mut found = BTreeMap::new();
    for item in source.split("#[unsafe(no_mangle)]").skip(1) {
        let Some((_, after_fn)) = item.split_once("fn ") else {
            continue;
        };
        let Some((name, rest)) = after_fn.split_once('(') else {
            continue;
        };
        let mut depth = 0usize;
        let mut end = None;
        for (at, character) in rest.char_indices() {
            match character {
                '(' | '<' | '[' => depth = depth.saturating_add(1),
                ')' | '>' | ']' if depth > 0 => depth = depth.saturating_sub(1),
                ')' => {
                    end = Some(at);
                    break;
                }
                _ => {}
            }
        }
        assert!(end.is_some(), "{name}: an unclosed parameter list");
        let end = end.unwrap_or_default();
        let (parameters, tail) = rest.split_at(end);
        let tail = tail.strip_prefix(')').unwrap_or(tail);
        let returned = tail
            .split_once('{')
            .map_or("", |(before, _)| before)
            .trim()
            .strip_prefix("->")
            .map_or_else(String::new, rust_normal);
        let mut types = Vec::new();
        let mut depth = 0usize;
        let mut current = String::new();
        for character in parameters.chars().chain(std::iter::once(',')) {
            match character {
                '(' | '<' | '[' => depth = depth.saturating_add(1),
                ')' | '>' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if character == ',' && depth == 0 {
                if let Some((_, typed)) = current.split_once(':') {
                    types.push(rust_normal(typed));
                }
                current.clear();
            } else {
                current.push(character);
            }
        }
        found.insert(name.trim().to_owned(), (returned, types));
    }
    found
}

/// The functions whose two signatures differ, each as one line naming both.
#[must_use]
pub(crate) fn disagreements(
    header: &BTreeMap<String, Signature>,
    library: &BTreeMap<String, Signature>,
) -> Vec<String> {
    header
        .iter()
        .filter_map(|(name, declared)| {
            let defined = library.get(name)?;
            (declared != defined)
                .then(|| format!("{name}: the header states {declared:?}, the library {defined:?}"))
        })
        .collect()
}

/// One `#[repr(C)]` structure as Rust lays it out.
pub(crate) struct Layout {
    /// The header's name for it.
    pub c_name: &'static str,
    /// `size_of`.
    pub size: usize,
    /// `align_of`.
    pub align: usize,
    /// Each field's name, the same on both sides, and its `offset_of!`.
    pub fields: Vec<(&'static str, usize)>,
}

/// A [`Layout`] from a Rust type, its header name and its fields.
#[macro_export]
macro_rules! layout {
    ($c_name:literal, $type:ty, [$($field:ident),* $(,)?]) => {
        $crate::abi_agreement::Layout {
            c_name: $c_name,
            size: ::std::mem::size_of::<$type>(),
            align: ::std::mem::align_of::<$type>(),
            fields: vec![$((stringify!($field), ::std::mem::offset_of!($type, $field))),*],
        }
    };
}

/// The lines both sides print for `layouts`: `name size align`, then `name.field offset`.
fn rust_lines(layouts: &[Layout]) -> String {
    let mut out = String::new();
    for layout in layouts {
        let _ = writeln!(out, "{} {} {}", layout.c_name, layout.size, layout.align);
        for (field, offset) in &layout.fields {
            let _ = writeln!(out, "{}.{field} {offset}", layout.c_name);
        }
    }
    out
}

/// What the C compiler says the same structures' layouts are, in [`assert_layouts_agree`]'s lines.
/// A machine with no compiler is the caller's to skip, as every C-program test here does.
///
/// # Panics
///
/// Where the compiler refuses the program — a field the header does not declare is that — or the
/// program does not run.
#[must_use]
pub(crate) fn compiled_lines(
    cc: &str,
    include: &Path,
    header: &str,
    layouts: &[Layout],
    private: &Path,
) -> String {
    let mut program = format!(
        "#include <stdio.h>\n#include <stddef.h>\n#include \"{header}\"\nint main(void) {{\n"
    );
    for layout in layouts {
        let name = layout.c_name;
        let _ = writeln!(
            program,
            "    printf(\"{name} %zu %zu\\n\", sizeof({name}), _Alignof({name}));"
        );
        for (field, _) in &layout.fields {
            let _ = writeln!(
                program,
                "    printf(\"{name}.{field} %zu\\n\", offsetof({name}, {field}));"
            );
        }
    }
    // `int` is what `c_int` is, and the prototype check reads `c_int` as `int32_t`.
    program.push_str("    return sizeof(int) == 4 ? 0 : 1;\n}\n");
    let source = private.join("layouts.c");
    let binary = private.join("layouts");
    std::fs::write(&source, program).expect("the layout program is written");
    let compiled = Command::new(cc)
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Werror")
        .arg("-I")
        .arg(include)
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the compiler runs");
    assert!(
        compiled.status.success(),
        "{cc} refused the layout program:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&binary)
        .output()
        .expect("the layout program runs");
    assert!(ran.status.success(), "`int` is not 32 bits on this target");
    String::from_utf8(ran.stdout).expect("the layout program prints ASCII")
}

/// Asserts that the compiler and Rust lay every structure out alike.
///
/// # Panics
///
/// On the first line that differs, naming both.
pub(crate) fn assert_layouts_agree(compiled: &str, layouts: &[Layout]) {
    let rust = rust_lines(layouts);
    for (c_line, rust_line) in compiled.lines().zip(rust.lines()) {
        assert_eq!(c_line, rust_line, "the C compiler, then Rust");
    }
    assert_eq!(compiled.lines().count(), rust.lines().count());
}
