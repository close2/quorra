# 9891 — The text one layout holds is bounded

Status: accepted, 2026-12-23; the built part is `crates/xfa-form/src/layout.rs` (`MAX_LAYOUT_TEXT`, `MAX_OBJECT_TEXT`, `MAX_LAID_DEPTH`), `layout/tabs.rs` (`MOST_REPEATED`), `layout/rich.rs`, `layout/table.rs`, `template.rs` (`by_id`) and `template/prototype.rs` (`MAX_WALKED`).
Context: principle 3; XFA 3.3 pages 63, 317 and 1222; `MAX_LAYOUT_NODES`.

## The question

A layout's nodes are bounded, and what each node holds was not. A `draw`'s megabyte of text is in the
template once and in the layout for each instance. A rich text may insert one field's value thousands of
times (page 1222). A line of many runs held itself once in each run. A tab's leader repeats for each tab.
A table keeps its columns for each instance. A leader may itself have a leader (page 317), and a chain of
them went down the call stack until it overflowed: that is a crash rather than a refusal.

## Decision

**One bound on the sum.** The layout counts the text it holds, each run and each remark at 64 bytes besides
its characters, the markup it read, and its tables' columns, and ends with `LayoutError::TooMuchText` past
256 bytes for each node of its budget: 256 MiB for a whole form. It is checked where the nodes are.

**One bound for one object**, because measuring an object's text takes some hundred times the text before
the sum is asked: 4 MiB, some thousand pages of print. Past it the object is declined by name and the rest of
the form is laid out.

**Three bounds of shape.** Containers lie in one another 256 deep at most, those that leaders lay down
included, as a packet's elements may; a deeper one is declined by name. A run keeps 64 characters of its line
each way, which is asked only for the nearest letter past any marks. One object's leaders repeat 16 MiB at
most, and past that they are declined by name.

**One bound on a name.** Every run carries its font to the host, so a `typeface` of a megabyte is held once
for each line it sets. One past 256 bytes is noted as an unusable attribute and page 743's Courier stands,
as rich text's own list of families was cut already. What is kept of it is counted with its run.

A target named by `id` is found in a map made once with the template, and so is the container a draw lies
in, to which each `parent` step of an expression may climb (page 103).

**One bound on making prototypes ready** (`template/prototype.rs`, `MAX_WALKED`). A prototype whose every
child names it is a loop for each of them (page 229), each found by a walk of the whole; and a prototype's
white space is gone through by each element that names it, to be found to override nothing. Both are the
product of two parts of the packet, and are counted together: sixty-four times the largest packet's
elements, after which a reference is reported as not followed, as past the other bounds on prototypes.

## Not chosen

A larger stack in place of the depth: the chain is as long as the template. Sharing one instance's text
with the next: a run holds what its own width made of it. Counting text as nodes: a form of long
paragraphs and few boxes would meet a bound meant for boxes.

## Consequences

An image's data, `href` and `contentType` are shared among its instances. The sampled forms hold some hundreds of kilobytes of text.
An object just inside its bound still takes some hundreds of megabytes while it is measured; the confined
process's own memory bound is what holds that.
