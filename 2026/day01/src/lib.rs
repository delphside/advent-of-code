use std::collections::HashMap;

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
    let _ = input;
    Answer::unsolved()
}

aoc::tests!(part1, part2);

fn solve_part1<const N: usize>(input: &[u8]) -> Answer
where
    [u8; N]: Default,
{
    let mut hm = HashMap::<[u8; N], u16>::with_capacity(100);
    let mut i = 0;
    while i < input.len() {
        let mut key: [u8; N] = [0; N];
        key.copy_from_slice(&input[i..i + N]);
        hm.entry(key).and_modify(|v| *v += 1).or_insert(1);
        i += N + 1;
    }

    let mut top = Top::<3, Counter<[u8; N], u16>>::new();
    for (k, v) in hm.into_iter() {
        top.add(Counter::new(k, v));
    }
    let k0 = parse_bytes(&top[0].item);
    let k1 = parse_bytes(&top[1].item);
    let k2 = parse_bytes(&top[2].item);
    let answer = k0 as u32 * k1 as u32 * k2 as u32;
    Answer::from(answer)
}

fn parse_bytes(bytes: &[u8]) -> u16 {
    let mut result = 0;
    for b in bytes {
        result = 10 * result + (*b - b'0') as u16;
    }
    result
}
