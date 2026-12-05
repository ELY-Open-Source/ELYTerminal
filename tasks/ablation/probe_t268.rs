use super::Prompts;

const B: &[u8] = b"\x1b]133;B\x07";
const PAIR: &[u8] = b"\x1b[37m\x1b[40m";
const PLAIN: &[u8] = b"\x1b[37m\x1b[39m\x1b[49m";

fn passed(chunks: &[&[u8]]) -> Vec<u8> {
    let mut prompts = Prompts::default();
    let mut out = Vec::new();
    for chunk in chunks {
        out.extend_from_slice(prompts.pass(chunk));
    }
    out
}

fn rewritten_at_every_split(before: &[u8]) {
    let read = [before, PAIR].concat();
    let whole = passed(&[&read]);
    assert!(whole.ends_with(PLAIN), "{before:?}: {whole:?}");
    for at in 0..=read.len() {
        let (head, rest) = read.split_at(at);
        assert_eq!(passed(&[head, rest]), whole, "{before:?} split at {at}");
    }
}

#[test]
fn probe_the_pair_in_a_line_read_ends_in_default_colors() {
    rewritten_at_every_split(B);
}

#[test]
fn probe_the_pair_whose_escape_ends_the_mark_is_rewritten() {
    rewritten_at_every_split(b"\x1b]133;B");
}

#[test]
fn probe_the_pair_whose_escape_ends_another_sequence_is_rewritten() {
    rewritten_at_every_split(b"\x1b]133;B\x07\x1b]0;t");
}

#[test]
fn probe_the_first_sequence_passes_at_once_and_leaves_ground() {
    let mut prompts = Prompts::default();
    prompts.pass(B);
    let out = prompts.pass(b"[37m").to_vec();
    assert!(out.ends_with(b"[37m"), "{out:?}");
    assert!(prompts.ground(), "a whole SGR leaves ground");
    assert_eq!(prompts.held(), 0);
}

#[test]
fn probe_output_after_c_keeps_its_colors() {
    let out = passed(&[B, b"]133;C", PAIR]);
    assert!(out.ends_with(PAIR), "{out:?}");
}

#[test]
fn probe_output_after_a_keeps_its_colors() {
    let out = passed(&[B, b"]133;A", PAIR]);
    assert!(out.ends_with(PAIR), "{out:?}");
}

#[test]
fn probe_other_spellings_and_outside_a_line_read_pass_as_they_came() {
    for near in [b"\x1b[37;40m".as_slice(), b"\x1b[37m\x00\x1b[40m"] {
        let out = passed(&[B, near]);
        assert!(out.ends_with(near), "{near:?}: {out:?}");
    }
    assert_eq!(passed(&[PAIR]), PAIR);
}
