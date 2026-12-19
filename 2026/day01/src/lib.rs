use std::cmp::Reverse;

use aoc::Answer;

mod top;
use top::Top;

mod counter;
use counter::Counter;

mod count;
use count::count;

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
    let arr = count::<N>(input);

    let mut top = <dyn Top<3, Counter<Value, Count>>>::new();
    for (value, count) in arr.iter().copied().enumerate().filter(|(_, b)| *b > 0) {
        let value = value as Value;
        top.add(Counter::new(value, count));
    }
    let answer: u32 = top
        .drain()
        .iter()
        .map(|Counter { item, .. }| *item as u32)
        .product();
    Answer::from(answer)
}
fn solve_part2<const N: usize>(input: &[u8]) -> Answer {
    let arr = count::<N>(input);

    let mut top = <dyn Top<3, Reverse<Counter<Value, Count>>>>::new();
    for (value, count) in arr.iter().copied().enumerate().filter(|(_, b)| *b > 0) {
        let value = value as Value;
        top.add(Reverse(Counter::new(value, count)));
    }

    // let [k0, k1, k2] = top.drain();
    // let answer = k0.0.item as u32 * k1.0.item as u32 * k2.0.item as u32;
    let answer: u32 = top
        .drain()
        .iter()
        .map(|Reverse(Counter { item, .. })| *item as u32)
        .product();
    Answer::from(answer)
}
