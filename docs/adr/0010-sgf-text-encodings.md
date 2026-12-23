# ADR 0010: Reading SGF files in their declared encoding

## Status

Accepted, 2026-12-23.

## Context

Kiai read every file that is not UTF-8 as ISO-8859-1 and saved it as UTF-8, but kept its `CA`. Text in GB2312, Shift_JIS or Big5 was garbled on opening, and saving made that permanent. In these encodings the second byte of a character can also be `]` or a backslash, which breaks the parser unless the text is decoded first.

## Decision

`go_core` uses `encoding_rs` to decode a file in the encoding its `CA` names. If the bytes do not fit it but are valid UTF-8, UTF-8 wins. Without a `CA`, it is UTF-8 if valid, otherwise ISO-8859-1 (the FF[4] default, read as its superset Windows-1252). Files are always written as UTF-8 with `CA[UTF-8]`.

## Consequences

- One new dependency: pure computation without I/O, so `go_core` stays pure.
- Files in an Asian encoding without a `CA` are still garbled. Guessing the encoding is part of the SGF editor (issue #26).
