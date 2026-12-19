use std::{cmp::Reverse, hint::assert_unchecked};

use aoc::Answer;

mod top;
use top::Top;

mod counter;
use counter::Counter;

pub fn part1(input: &str) -> Answer {
    let input = input.as_bytes();
    let id_length = {
        let mut i = 0;
        while input[i] != b'\n' {
            i += 1;
        }
        i
    };
    match id_length {
        2 => solve_part1::<2>(input),
        3 => solve_part1::<3>(input),
        _ => unreachable!(),
    }
}

pub fn part2(input: &str) -> Answer {
    let input = input.as_bytes();
    let id_length = {
        let mut i = 0;
        while input[i] != b'\n' {
            i += 1;
        }
        i
    };
    match id_length {
        2 => solve_part2::<2>(input),
        3 => solve_part2::<3>(input),
        _ => unreachable!(),
    }
}

aoc::tests!(part1, part2);

type Value = u16;
type Count = u16;

fn solve_part1<const N: usize>(input: &[u8]) -> Answer {
    let mut arr: [Count; 1000] = [0; 1000];

    let mut i = 0;
    while i < input.len() {
        // SAFETY: the input and examples are AoC files in the published
        // format, each id N ASCII digits with `\n` line ends; debug builds,
        // such as a plain `cargo test`, check every byte.
        let value = unsafe { parse_bytes(&input[i..i + N]) };
        arr[value as usize] += 1;
        i += N + 1;
    }

    let mut top = Top::<3, Counter<Value, Count>>::new();
    for (value, count) in arr.iter().copied().enumerate() {
        let value = value as Value;
        top.add(Counter::new(value, count));
    }
    // let [k0, k1, k2] = top.drain();
    // let answer = k0.item as u32 * k1.item as u32 * k2.item as u32;
    let answer: u32 = top
        .drain()
        .iter()
        .copied()
        .map(|Counter { item, .. }| item as u32)
        .product();
    Answer::from(answer)
}
fn solve_part2<const N: usize>(input: &[u8]) -> Answer {
    let mut arr: [Count; 1000] = [0; 1000];

    let mut i = 0;
    while i < input.len() {
        // SAFETY: the input and examples are AoC files in the published
        // format, each id N ASCII digits with `\n` line ends; debug builds,
        // such as a plain `cargo test`, check every byte.
        let value = unsafe { parse_bytes(&input[i..i + N]) };
        arr[value as usize] += 1;
        i += N + 1;
    }

    let mut top = Top::<3, Reverse<Counter<Value, Count>>>::new();
    for (value, count) in arr.iter().copied().enumerate().filter(|(_, b)| *b > 0) {
        let value = value as Value;
        top.add(Reverse(Counter::new(value, count)));
    }

    // let [k0, k1, k2] = top.drain();
    // let answer = k0.0.item as u32 * k1.0.item as u32 * k2.0.item as u32;
    let answer: u32 = top
        .drain()
        .iter()
        .copied()
        .map(|Reverse(Counter { item, .. })| item as u32)
        .product();
    Answer::from(answer)
}

/// Reads `bytes` as a decimal number.
///
/// # Safety
///
/// Every byte must be an ASCII digit. The compiler relies on it, for
/// example to drop the bounds check where the result indexes `arr`, so a
/// byte that is not a digit is undefined behaviour: the answer may be wrong
/// or the program may crash, either of them a failure to answer and nothing
/// worse for a puzzle. Debug builds check it.
unsafe fn parse_bytes(bytes: &[u8]) -> Value {
    let mut result = 0;
    for b in bytes {
        debug_assert!(b.is_ascii_digit());
        // SAFETY: the caller promises every byte is an ASCII digit.
        unsafe { assert_unchecked(b.is_ascii_digit()) };
        result = 10 * result + (*b - b'0') as Value;
    }
    result
}
