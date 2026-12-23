# 9826 — A no answers only the worker that asked

Status: accepted. Session 3234. Review 3242 finding C04. Extends ADR 9837.

## Context

A confined GTK window's questions stand in windows of their own and outlive the worker that asked. A new worker numbers its
questions from the beginning. The yes was checked against the file that asked; the no was sent whatever had become of it, and so
could settle the new worker's question of the same number.

## Decision

**Every answer that sends a command is checked, the no as the yes**: the scripts' question, a linked file, a fetched import, a
form-data file. An answer whose asker has gone is said and sent nowhere. A no that only says something sends nothing and is left
as it was. A restriction's question already compared the worker.
