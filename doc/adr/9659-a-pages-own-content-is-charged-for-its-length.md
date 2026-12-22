# 9659 — A page's own content is charged for its length

Status: accepted. Session 3196. Review 3194 finding O06. Clause: none: a bound of this reader.

ADR 9583 charges the survey's token allowance for a nested stream's length, because white space is read and hands over no
token. A page's own content was not charged. Seven hundred pages naming one megabyte of spaces were read seven hundred
times with no bound reached.

**Both are charged by one function**, `Walk::charge_length`, at the same thirty-two bytes a token. The allowance's
figure is unchanged, so a survey reads at most 640 MB of content however it is divided between pages and forms.

Test: `pdf-archive`'s `survey_starts_and_bounds::a_pages_long_content_of_few_tokens_is_charged_for_its_length`.
